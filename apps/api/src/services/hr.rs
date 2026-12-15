use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};
use futures_util::try_join;

use crate::{
    App,
    dto::hr as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{
        User,
        hr::{Day, DayLeave, Employee, TimeEntry, TimeRecord, Totals},
    },
    repositories::{audit, hr as repo, leave, notifications, payroll},
    services::{billing::today, setup::parse_time, storage},
};

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

/// The server's clock in Philippine time. The device's clock is never used.
fn now() -> NaiveDateTime {
    (Utc::now() + Duration::hours(8)).naive_utc()
}

// Employee records

pub async fn employee(app: &App, id: i64) -> Result<Employee> {
    repo::employees(&app.db, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound)
}

/// Nobody sets their own pay or corrects their own hours.
pub fn guard_self(actor: &User, employee_user_id: i64) -> Result<()> {
    if actor.id == employee_user_id {
        return Err(AppError::Forbidden(
            "Another HR user or the Owner has to change your own record",
        ));
    }
    Ok(())
}

type Checked = (Option<(NaiveTime, NaiveTime)>, Vec<repo::Hours>);

fn check_details(d: &dto::EmployeeDetails) -> Result<Checked> {
    if !["full_time", "part_time"].contains(&d.employment_type.as_str()) {
        return Err(bad("Choose full-time or part-time"));
    }
    if !["monthly", "hourly"].contains(&d.pay_basis.as_str()) {
        return Err(bad("Choose monthly or hourly pay"));
    }
    if d.separated_on.is_some_and(|s| s < d.hired_on) {
        return Err(bad(
            "The separation date must be on or after the hiring date",
        ));
    }
    let meal = match (&d.break_starts_at, &d.break_ends_at) {
        (Some(a), Some(b)) => Some((parse_time(a)?, parse_time(b)?)),
        (None, None) => None,
        _ => return Err(bad("Set both the start and end of the break, or neither")),
    };
    if meal.is_some_and(|(a, b)| b <= a) {
        return Err(bad("The break must end after it starts"));
    }
    let mut hours: Vec<repo::Hours> = Vec::new();
    for s in &d.shifts {
        let h = repo::Hours {
            day: s.day,
            starts_at: parse_time(&s.starts_at)?,
            ends_at: parse_time(&s.ends_at)?,
        };
        if !(1..=7).contains(&h.day) || hours.iter().any(|other| other.day == h.day) {
            return Err(bad("Give each working day one start and end time"));
        }
        // An end before the start is the next morning, as for a night guard.
        if h.ends_at == h.starts_at {
            return Err(bad("The end of the working day must differ from its start"));
        }
        hours.push(h);
    }
    Ok((meal, hours))
}

pub async fn create_employee(app: &App, actor: &User, e: dto::NewEmployee) -> Result<i64> {
    guard_self(actor, e.user_id)?;
    let (meal, hours) = check_details(&e.details)?;
    if !repo::candidates(&app.db)
        .await?
        .iter()
        .any(|c| c.user_id == e.user_id)
    {
        return Err(bad("Choose a staff account without an employee record"));
    }
    let mut tx = app.db.begin().await?;
    let id = repo::insert_employee(&mut tx, e.user_id, &e.details, meal).await?;
    repo::replace_shifts(&mut tx, id, e.details.hired_on, &hours).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "hr.employee.create",
        &e.details.employee_number,
    )
    .await?;
    Ok(id)
}

pub async fn update_employee(
    app: &App,
    actor: &User,
    id: i64,
    d: dto::EmployeeDetails,
) -> Result<()> {
    let before = employee(app, id).await?;
    guard_self(actor, before.user_id)?;
    let (meal, hours) = check_details(&d)?;
    // A changed schedule starts on the day chosen; the days before keep the old one.
    let key = |list: Vec<(i16, NaiveTime, NaiveTime)>| {
        let mut list = list;
        list.sort();
        list
    };
    let changed = key(hours
        .iter()
        .map(|h| (h.day, h.starts_at, h.ends_at))
        .collect())
        != key(before
            .shifts
            .iter()
            .map(|s| (s.day, s.starts_at, s.ends_at))
            .collect());
    let mut tx = app.db.begin().await?;
    repo::update_employee(&mut tx, id, &d, meal).await?;
    if changed {
        let from = d.schedule_from.unwrap_or_else(super::billing::today);
        repo::replace_shifts(&mut tx, id, from, &hours).await?;
    }
    tx.commit().await?;
    // The audit log is open to the Superadmin, who may not see pay, so amounts stay out of it.
    let pay_changed = before.rate_centavos != d.rate_centavos
        || before.allowance_centavos != d.allowance_centavos
        || before.rice_centavos != d.rice_centavos
        || before.clothing_centavos != d.clothing_centavos
        || before.laundry_centavos != d.laundry_centavos
        || before.medical_centavos != d.medical_centavos
        || before.pay_basis != d.pay_basis;
    let note = if pay_changed { ", pay changed" } else { "" };
    audit::insert(
        &app.db,
        actor.id,
        "hr.employee.update",
        &format!("{} {}{note}", d.employee_number, before.full_name),
    )
    .await?;
    Ok(())
}

// Computing the time record

/// Minutes since midnight, as a start and an end.
pub(super) type Span = (i32, i32);

pub(super) fn minute(t: NaiveTime) -> i32 {
    (t.hour() * 60 + t.minute()) as i32
}

/// A start and an end time as minutes from the midnight before the start. An end at or before
/// the start is on the next day, as in a shift from 10 PM to 6 AM.
pub(super) fn span(start: NaiveTime, end: NaiveTime) -> Span {
    let (a, b) = (minute(start), minute(end));
    if b <= a { (a, b + 24 * 60) } else { (a, b) }
}

/// The break, on the day and on the next, so it counts within a shift that crosses midnight.
pub(super) fn meals(e: &Employee) -> Vec<Span> {
    e.break_starts_at
        .zip(e.break_ends_at)
        .map(|(a, b)| {
            let m = (minute(a), minute(b));
            vec![m, (m.0 + 24 * 60, m.1 + 24 * 60)]
        })
        .unwrap_or_default()
}

/// How long after the time in an entry can still be closed with a time out.
pub const LONGEST_ENTRY_HOURS: i64 = 16;

pub(super) fn overlap(a: Span, b: Span) -> i32 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0)
}

/// Late, undertime and overtime minutes for a finished day. `worked` spans do
/// not overlap. Time `off` (the break, a half day of leave) is not owed. On a
/// rest day or holiday everything worked outside the break is overtime.
fn minutes(shift: Option<Span>, off: &[Span], worked: &[Span]) -> (i32, i32, i32) {
    let off_in = |span: Span| off.iter().map(|o| overlap(span, *o)).sum::<i32>();
    let Some((start, end)) = shift else {
        let total = worked.iter().map(|w| w.1 - w.0 - off_in(*w)).sum();
        return (0, 0, total);
    };
    // Working time owed within a span of the shift.
    let owed = |span: Span| {
        let span = (span.0.max(start), span.1.min(end));
        (span.1 - span.0 - off_in(span)).max(0)
    };
    let first_in = worked.iter().map(|w| w.0).min().unwrap_or(end);
    let late = owed((start, first_in));
    let done: i32 = worked.iter().map(|w| owed(*w)).sum();
    let undertime = owed((start, end)) - done - late;
    let overtime = worked.iter().map(|w| overlap(*w, (end, 3 * 24 * 60))).sum();
    (late, undertime, overtime)
}

/// The half of a working day that leave covers, split at the break or else in the middle.
fn half_off((start, end): Span, meal: Option<Span>, morning: bool) -> Span {
    let middle = (start + end) / 2;
    let (noon, resume) = meal
        .filter(|m| m.0 > start && m.1 < end)
        .unwrap_or((middle, middle));
    if morning {
        (start, noon)
    } else {
        (resume, end)
    }
}

fn day_record(
    e: &Employee,
    day: NaiveDate,
    today: NaiveDate,
    holiday: Option<String>,
    leave: Option<DayLeave>,
    entries: Vec<TimeEntry>,
) -> Day {
    let employed = day >= e.hired_on && e.separated_on.is_none_or(|s| day <= s);
    let shift = e
        .shifts_on(day)
        .iter()
        .find(|s| s.day == day.weekday().number_from_monday() as i16)
        .filter(|_| employed && holiday.is_none());
    let leave = leave.filter(|_| shift.is_some());
    let counted: Vec<&TimeEntry> = entries.iter().filter(|t| !t.void).collect();
    let open = counted.iter().any(|t| t.time_out.is_none());
    let (mut late, mut undertime, mut overtime) = (0, 0, 0);
    if !counted.is_empty() {
        let worked: Vec<Span> = counted
            .iter()
            .map(|t| {
                t.time_out
                    .map_or((minute(t.time_in), minute(t.time_in)), |out| {
                        span(t.time_in, out)
                    })
            })
            .collect();
        let hours = shift.map(|s| span(s.starts_at, s.ends_at));
        let mut off = meals(e);
        let meal = hours.and_then(|h| off.iter().copied().find(|m| m.0 > h.0 && m.1 < h.1));
        if let Some((hours, half)) = hours.zip(leave.as_ref().and_then(|l| l.half.as_deref())) {
            off.push(half_off(hours, meal, half == "morning"));
        }
        (late, undertime, overtime) = minutes(hours, &off, &worked);
        // Without a time out, or while the day is still going, only the time in says anything.
        if open {
            overtime = 0;
        }
        if open || day == today {
            undertime = 0;
        }
    }
    Day {
        day,
        starts_at: shift.map(|s| s.starts_at),
        ends_at: shift.map(|s| s.ends_at),
        holiday,
        absent: if shift.is_some() && day < today && counted.is_empty() {
            1.0 - leave.as_ref().map_or(0.0, |l| l.length)
        } else {
            0.0
        },
        leave,
        incomplete: open && day < today,
        late,
        undertime,
        overtime,
        overtime_approved: None,
        entries,
    }
}

/// Time records of everyone employed in the range, or of one employee.
pub async fn time_records(
    app: &App,
    range: &dto::Range,
    employee_id: Option<i64>,
) -> Result<Vec<TimeRecord>> {
    let (from, to) = (range.from, range.to);
    if to < from || (to - from).num_days() > 62 {
        return Err(bad("Choose a range of up to two months"));
    }
    let (holidays, approved, recorded, leaves, employees) = try_join!(
        repo::holidays(&app.db, from, to),
        payroll::overtime(&app.db, employee_id, from, to),
        repo::entries(&app.db, employee_id, from, to),
        leave::approved(&app.db, employee_id, from, to),
        repo::employees(&app.db, employee_id),
    )?;
    let mut entries = std::collections::HashMap::<(i64, NaiveDate), Vec<TimeEntry>>::new();
    for t in recorded {
        entries.entry((t.employee_id, t.day)).or_default().push(t);
    }
    let mut leaves: std::collections::HashMap<_, _> = leaves
        .into_iter()
        .map(|l| {
            (
                (l.employee_id, l.day),
                DayLeave {
                    name: l.name,
                    half: l.half,
                    length: l.length,
                    paid: l.paid,
                },
            )
        })
        .collect();
    let today = today();
    let mut out = Vec::new();
    for e in employees {
        if employee_id.is_none() && (e.hired_on > to || e.separated_on.is_some_and(|s| s < from)) {
            continue;
        }
        let days: Vec<Day> = from
            .iter_days()
            .take_while(|d| *d <= to)
            .map(|d| {
                let holiday = holidays.iter().find(|h| h.day == d).map(|h| h.name.clone());
                let mut record = day_record(
                    &e,
                    d,
                    today,
                    holiday,
                    leaves.remove(&(e.id, d)),
                    entries.remove(&(e.id, d)).unwrap_or_default(),
                );
                record.overtime_approved = approved.get(&(e.id, d)).copied();
                record
            })
            .collect();
        let mut totals = Totals::default();
        for d in &days {
            let present = d.entries.iter().any(|t| !t.void);
            totals.present += present as i32;
            if let Some(leave) = d.leave.as_ref().filter(|l| !present || l.half.is_some()) {
                totals.leave += leave.paid;
                totals.unpaid_leave += leave.length - leave.paid;
            }
            totals.absent += d.absent;
            totals.incomplete += d.incomplete as i32;
            totals.late += d.late;
            totals.undertime += d.undertime;
            totals.overtime += d.overtime;
            totals.overtime_approved += d.overtime_approved.unwrap_or(0).min(d.overtime);
        }
        out.push(TimeRecord {
            employee_id: e.id,
            full_name: e.full_name,
            employee_number: e.employee_number,
            position: e.position,
            department: e.department,
            has_schedule: !e.shifts.is_empty(),
            totals,
            days,
        });
    }
    Ok(out)
}

/// The signed-in employee's own record. None until HR adds them.
pub async fn my_record(app: &App, user: &User, range: &dto::Range) -> Result<Option<TimeRecord>> {
    Ok(match repo::employee_id_of(&app.db, user.id).await? {
        Some(id) => time_records(app, range, Some(id)).await?.pop(),
        None => None,
    })
}

// Clocking in and out

/// Records a time in or time out with the photo taken at that moment. The time
/// is when the request arrived, not when the photo finished uploading.
/// A time out closes the open entry of today, or of yesterday for a shift past midnight, as
/// long as it is within LONGEST_ENTRY_HOURS of the time in.
pub async fn clock(app: &App, user: &User, time_in: bool, photo: Vec<u8>) -> Result<()> {
    let at = now();
    let (day, time) = (at.date(), at.time().with_nanosecond(0).unwrap_or(at.time()));
    let id = repo::employee_id_of(&app.db, user.id)
        .await?
        .ok_or_else(|| bad("HR has not added your employee record yet"))?;
    let e = employee(app, id).await?;
    if day < e.hired_on || e.separated_on.is_some_and(|s| day > s) {
        return Err(bad("Your employee record is not active today. Contact HR."));
    }
    let check = |open: Option<i64>| match (time_in, open) {
        (true, Some(_)) => Err(bad("You are already timed in")),
        (false, None) => Err(bad("You have not timed in today")),
        _ => Ok(()),
    };
    let since = at.with_nanosecond(0).unwrap_or(at) - Duration::hours(LONGEST_ENTRY_HOURS);
    // Check before uploading so a double tap does not store a photo.
    check(repo::open_since(&app.db, id, since).await?)?;
    if time_in && repo::open_entry(&app.db, id, day).await?.is_some() {
        return Err(bad("An earlier time in today has no time out. Contact HR."));
    }
    let photo = storage::put(app, photo, &["image/jpeg", "image/png"]).await?;
    let saved = async {
        let mut tx = app.db.begin().await?;
        repo::lock_employee(&mut tx, id).await?;
        let open = repo::open_since(&mut *tx, id, since).await?;
        check(open)?;
        match open {
            Some(entry) => repo::clock_out(&mut tx, entry, time, photo).await?,
            None if repo::overlaps(&mut tx, id, day, time, None, None).await? => {
                return Err(bad("HR already recorded this time. Contact HR."));
            }
            None => repo::clock_in(&mut tx, id, day, time, photo).await?,
        }
        tx.commit().await?;
        Ok(())
    }
    .await;
    if saved.is_err()
        && let Err(e) = storage::delete(app, photo).await
    {
        log::error!("could not remove an unused time record photo: {e:?}");
    }
    saved
}

/// HR, or the employee in the photo.
pub async fn photo(app: &App, auth: &Auth, entry_id: i64, time_in: bool) -> Result<storage::File> {
    let (_, file_id) = repo::photo(&app.db, entry_id, time_in)
        .await?
        .filter(|(user_id, _)| auth.can("hr.manage") || *user_id == auth.user.id)
        .ok_or(AppError::NotFound)?;
    storage::get(app, file_id.ok_or(AppError::NotFound)?).await
}

/// Deletes photos older than the retention period. Entries stay.
pub async fn purge_photos(app: &App) -> Result<usize> {
    let keep = Duration::days(repo::photo_days(&app.db).await?.into());
    let mut deleted = 0;
    for id in repo::photos_before(&app.db, today() - keep).await? {
        match storage::delete(app, id).await {
            Ok(()) => deleted += 1,
            Err(e) => log::error!("could not delete an expired time record photo: {e:?}"),
        }
    }
    Ok(deleted)
}

// HR corrections

fn describe(day: NaiveDate, time_in: NaiveTime, time_out: Option<NaiveTime>) -> String {
    let out = time_out.map_or("no time out".into(), |t| t.format("%H:%M").to_string());
    format!("{day} {} to {out}", time_in.format("%H:%M"))
}

/// Adds an entry (`entry` is None) or corrects one, with a reason the employee sees.
async fn save_entry(
    app: &App,
    actor: &User,
    employee_id: i64,
    day: NaiveDate,
    entry: Option<TimeEntry>,
    t: dto::EntryTimes,
) -> Result<()> {
    let e = employee(app, employee_id).await?;
    guard_self(actor, e.user_id)?;
    super::payroll::guard_locked(app, day).await?;
    // Removing an entry keeps the times it was recorded with.
    let (time_in, time_out) = match entry.as_ref().filter(|_| t.void) {
        Some(e) => (e.time_in, e.time_out),
        None => (
            parse_time(&t.time_in)?,
            t.time_out.as_deref().map(parse_time).transpose()?,
        ),
    };
    let manual = repo::Manual {
        time_in,
        time_out,
        void: t.void,
        reason: t.reason.trim(),
        by: actor.id,
    };
    if manual.time_out.is_some_and(|out| out == manual.time_in) {
        return Err(bad("The time out must differ from the time in"));
    }
    // A time out before the time in is the next morning.
    let ends = match manual.time_out {
        Some(out) if out < manual.time_in => (day + Duration::days(1)).and_time(out),
        Some(out) => day.and_time(out),
        None => day.and_time(manual.time_in),
    };
    if ends - day.and_time(manual.time_in) > Duration::hours(LONGEST_ENTRY_HOURS) {
        return Err(bad(format!(
            "A time entry can be at most {LONGEST_ENTRY_HOURS} hours. Check the time in and time out."
        )));
    }
    if ends > now() {
        return Err(bad("The time record cannot be in the future"));
    }
    if day < e.hired_on || e.separated_on.is_some_and(|s| day > s) {
        return Err(bad("The employee was not employed on this day"));
    }
    let mut tx = app.db.begin().await?;
    repo::lock_employee(&mut tx, employee_id).await?;
    let id = entry.as_ref().map(|t| t.id);
    if !manual.void
        && repo::overlaps(
            &mut tx,
            employee_id,
            day,
            manual.time_in,
            manual.time_out,
            id,
        )
        .await?
    {
        return Err(bad("This overlaps another time entry on the same day"));
    }
    match id {
        Some(id) => repo::correct(&mut tx, id, &manual).await?,
        None => {
            repo::insert_manual(&mut tx, employee_id, day, &manual).await?;
        }
    }
    tx.commit().await?;

    let after = describe(day, manual.time_in, manual.time_out);
    let (action, change) = match &entry {
        None => ("hr.time.add", format!("added {after}")),
        Some(_) if manual.void => ("hr.time.void", format!("removed {after}")),
        Some(b) => (
            "hr.time.correct",
            format!(
                "changed {} to {after}",
                describe(day, b.time_in, b.time_out)
            ),
        ),
    };
    let reason = manual.reason;
    audit::insert(
        &app.db,
        actor.id,
        action,
        &format!("{} {}: {change}. {reason}", e.employee_number, e.full_name),
    )
    .await?;
    notifications::insert(
        &app.db,
        e.user_id,
        "Your time record was updated",
        &format!("HR {change}. Reason: {reason}"),
    )
    .await?;
    Ok(())
}

pub async fn add_entry(app: &App, actor: &User, employee_id: i64, n: dto::NewEntry) -> Result<()> {
    let times = dto::EntryTimes {
        void: false,
        ..n.times
    };
    save_entry(app, actor, employee_id, n.day, None, times).await
}

pub async fn correct_entry(app: &App, actor: &User, id: i64, t: dto::EntryTimes) -> Result<()> {
    let entry = repo::entry(&app.db, id).await?.ok_or(AppError::NotFound)?;
    save_entry(app, actor, entry.employee_id, entry.day, Some(entry), t).await
}

// Holidays and settings

pub async fn set_holiday(app: &App, actor: &User, h: dto::Holiday) -> Result<()> {
    repo::set_holiday(&app.db, h.day, h.name.trim(), h.regular).await?;
    let detail = format!("{} {}", h.day, h.name.trim());
    audit::insert(&app.db, actor.id, "hr.holiday.set", &detail).await?;
    Ok(())
}

pub async fn remove_holiday(app: &App, actor: &User, day: NaiveDate) -> Result<()> {
    if repo::delete_holiday(&app.db, day).await? == 0 {
        return Err(AppError::NotFound);
    }
    audit::insert(&app.db, actor.id, "hr.holiday.remove", &day.to_string()).await?;
    Ok(())
}

pub async fn set_photo_days(app: &App, actor: &User, days: i32) -> Result<()> {
    repo::set_photo_days(&app.db, days).await?;
    audit::insert(
        &app.db,
        actor.id,
        "hr.photo_retention",
        &format!("{days} days"),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: Option<Span> = Some((480, 1020)); // 08:00 to 17:00
    const NOON: &[Span] = &[(720, 780)];

    #[test]
    fn counts_minutes_against_the_schedule() {
        let of = |worked: &[Span]| minutes(SHIFT, NOON, worked);
        assert_eq!(of(&[(470, 1025)]), (0, 0, 5), "full day, five minutes over");
        assert_eq!(of(&[(495, 1020)]), (15, 0, 0), "late");
        assert_eq!(of(&[(480, 960)]), (0, 60, 0), "left an hour early");
        assert_eq!(
            of(&[(480, 720), (780, 1020)]),
            (0, 0, 0),
            "timed out for lunch"
        );
        assert_eq!(of(&[(480, 700), (800, 1020)]), (0, 40, 0), "long lunch");
        assert_eq!(
            of(&[(780, 1020)]),
            (240, 0, 0),
            "afternoon only: lunch is not owed"
        );
        assert_eq!(of(&[(750, 1020)]), (240, 0, 0), "came in during lunch");
        assert_eq!(of(&[(480, 720)]), (0, 240, 0), "morning only");
        assert_eq!(of(&[(1030, 1090)]), (480, 0, 60), "only after hours");
        assert_eq!(of(&[(400, 470)]), (0, 480, 0), "only before hours");
    }

    #[test]
    fn half_day_leave_is_not_owed() {
        let of = |morning, worked: &[Span]| {
            let off = [NOON[0], half_off((480, 1020), Some(NOON[0]), morning)];
            minutes(SHIFT, &off, worked)
        };
        assert_eq!(of(true, &[(780, 1020)]), (0, 0, 0), "morning off");
        assert_eq!(
            of(true, &[(790, 1030)]),
            (10, 0, 10),
            "late for the afternoon"
        );
        assert_eq!(of(false, &[(480, 720)]), (0, 0, 0), "afternoon off");
        assert_eq!(of(false, &[(480, 700)]), (0, 20, 0), "left before noon");
        assert_eq!(half_off((480, 720), None, true), (480, 600));
    }

    #[test]
    fn night_shifts_run_into_the_next_morning() {
        let at = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        assert_eq!(span(at(22), at(6)), (1320, 1800));
        assert_eq!(span(at(8), at(17)), (480, 1020));
        let of = |worked: &[Span]| minutes(Some((1320, 1800)), &[(1560, 1620)], worked);
        assert_eq!(
            of(&[(1320, 1800)]),
            (0, 0, 0),
            "10 PM to 6 AM, break at 2 AM"
        );
        assert_eq!(of(&[(1335, 1800)]), (15, 0, 0), "late");
        assert_eq!(of(&[(1320, 1740)]), (0, 60, 0), "left at 5 AM");
        assert_eq!(of(&[(1320, 1830)]), (0, 0, 30), "stayed until 6:30 AM");
    }

    #[test]
    fn rest_days_are_all_overtime() {
        assert_eq!(minutes(None, NOON, &[(480, 1020)]), (0, 0, 480));
        assert_eq!(minutes(None, &[], &[(480, 600)]), (0, 0, 120));
        assert_eq!(minutes(Some((480, 720)), &[], &[(485, 720)]), (5, 0, 0));
    }
}
