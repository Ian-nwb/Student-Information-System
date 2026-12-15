use std::collections::HashMap;

use chrono::{Datelike, Days, NaiveDate};

use crate::{
    App,
    dto::leave as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{User, hr::Employee, leave::LeaveRequest},
    repositories::{audit, hr as hr_repo, leave as repo, notifications, users},
    services::{
        billing::today,
        email,
        hr::{employee, guard_self},
        storage,
    },
};

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

fn dates(from: NaiveDate, to: NaiveDate) -> String {
    let text = |d: NaiveDate| d.format("%B %-d, %Y").to_string();
    if from == to {
        text(from)
    } else {
        format!("{} to {}", text(from), text(to))
    }
}

/// The days a leave takes: scheduled working days that are not holidays, or
/// every day for leave counted that way.
fn leave_days(
    e: &Employee,
    from: NaiveDate,
    to: NaiveDate,
    every_day: bool,
    holidays: &[NaiveDate],
) -> Vec<NaiveDate> {
    from.iter_days()
        .take_while(|d| *d <= to)
        .filter(|d| {
            let weekday = d.weekday().number_from_monday() as i16;
            every_day || (e.shifts_on(*d).iter().any(|s| s.day == weekday) && !holidays.contains(d))
        })
        .collect()
}

/// How much of each day is paid: the first days, while that year's credits last.
fn paid_days(days: &[(NaiveDate, f64)], mut left: HashMap<i32, f64>) -> Vec<(NaiveDate, f64)> {
    days.iter()
        .map(|&(day, length)| {
            let left = left.entry(day.year()).or_default();
            let paid = left.min(length);
            *left -= paid;
            (day, paid)
        })
        .collect()
}

fn check_halves(days: &[f64]) -> Result<()> {
    if days.iter().all(|d| (d * 2.0).fract() == 0.0) {
        Ok(())
    } else {
        Err(bad(
            "Enter days in whole or half days, for example 5 or 2.5",
        ))
    }
}

/// Files leave for the signed-in employee and returns the request's id.
pub async fn file(app: &App, user: &User, n: dto::NewLeave) -> Result<i64> {
    let id = hr_repo::employee_id_of(&app.db, user.id)
        .await?
        .ok_or_else(|| bad("HR has not added your employee record yet"))?;
    let e = employee(app, id).await?;
    let kind = repo::types(&app.db)
        .await?
        .into_iter()
        .find(|t| t.key == n.leave_type)
        .ok_or_else(|| bad("Choose the kind of leave"))?;
    let (from, to) = (n.starts_on, n.ends_on);
    if to < from {
        return Err(bad("The last day must be on or after the first day"));
    }
    if let Some(half) = &n.half {
        if !["morning", "afternoon"].contains(&half.as_str()) {
            return Err(bad("Choose morning or afternoon"));
        }
        if from != to {
            return Err(bad("A half day is for one date only"));
        }
        if kind.every_day {
            return Err(bad(format!("{} leave is for whole days", kind.name)));
        }
    }
    if from < today() - Days::new(60) || to > today() + Days::new(365) {
        return Err(bad(
            "File leave from 60 days ago up to a year ahead. Contact HR for other dates.",
        ));
    }
    if (to - from).num_days() >= 180 {
        return Err(bad("File at most 180 days at a time"));
    }
    if from < e.hired_on || e.separated_on.is_some_and(|s| to > s) {
        return Err(bad("These dates are outside your employment"));
    }
    let holidays: Vec<_> = hr_repo::holidays(&app.db, from, to)
        .await?
        .iter()
        .map(|h| h.day)
        .collect();
    let days = leave_days(&e, from, to, kind.every_day, &holidays);
    if days.is_empty() {
        return Err(bad("You have no working days on these dates"));
    }
    let mut tx = app.db.begin().await?;
    hr_repo::lock_employee(&mut tx, id).await?;
    if repo::overlaps(&mut tx, id, from, to).await? {
        return Err(bad("You already filed leave on some of these dates"));
    }
    // On a half day the employee works the other half.
    if n.half.is_none()
        && let Some(day) = repo::first_worked(&mut tx, id, &days).await?
    {
        return Err(bad(format!(
            "You have a time record on {}. Leave is for days not worked.",
            dates(day, day)
        )));
    }
    let request_id = repo::insert(&mut tx, id, &n, &days).await?;
    tx.commit().await?;
    let approvers = if user.roles.iter().any(|r| r == "hr") {
        "owner"
    } else {
        "hr"
    };
    for to in repo::approver_ids(&app.db, approvers, user.id).await? {
        notifications::insert(
            &app.db,
            to,
            "Leave request to review",
            &format!(
                "{} filed leave for {}.",
                e.full_name,
                dates(from, n.ends_on)
            ),
        )
        .await?;
    }
    Ok(request_id)
}

async fn request(app: &App, id: i64) -> Result<LeaveRequest> {
    repo::request(&app.db, id).await?.ok_or(AppError::NotFound)
}

const CHANGED: AppError = AppError::Conflict("This request has changed. Reload the page.");

/// The employee takes back a request: any time before a decision, or approved
/// leave that has not started.
pub async fn cancel_own(app: &App, user: &User, id: i64) -> Result<()> {
    let r = request(app, id).await?;
    if r.user_id != user.id {
        return Err(AppError::NotFound);
    }
    if r.status != "pending" && !(r.status == "approved" && r.starts_on > today()) {
        return Err(bad(
            "Only pending leave, or approved leave that has not started, can be cancelled. Contact HR.",
        ));
    }
    let mut tx = app.db.begin().await?;
    hr_repo::lock_employee(&mut tx, r.employee_id).await?;
    if !repo::decide(&mut tx, id, &r.status, "cancelled", user.id, "").await? {
        return Err(CHANGED);
    }
    tx.commit().await?;
    audit::insert(
        &app.db,
        user.id,
        "hr.leave.cancelled",
        &format!(
            "{}, {}, by the employee",
            user.full_name,
            dates(r.starts_on, r.ends_on)
        ),
    )
    .await?;
    Ok(())
}

pub async fn decide(app: &App, actor: &User, id: i64, d: dto::Decision) -> Result<()> {
    let r = request(app, id).await?;
    guard_self(actor, r.user_id)?;
    if r.for_owner && !actor.roles.iter().any(|role| role == "owner") {
        return Err(AppError::Forbidden("The Owner decides leave filed by HR"));
    }
    let from = match d.status.as_str() {
        "approved" | "rejected" => "pending",
        "cancelled" => "approved",
        _ => return Err(bad("Choose approve, reject or cancel")),
    };
    let note = d.note.trim();
    if d.status != "approved" && note.is_empty() {
        return Err(bad("Give the employee a reason"));
    }
    let mut tx = app.db.begin().await?;
    // Credits are counted under this lock, so two approvals cannot use the same ones.
    hr_repo::lock_employee(&mut tx, r.employee_id).await?;
    if !repo::decide(&mut tx, id, from, &d.status, actor.id, note).await? {
        return Err(CHANGED);
    }
    let mut unpaid = 0.0;
    if d.status == "approved" {
        let days = repo::days(&mut tx, id).await?;
        let dates_only: Vec<_> = days.iter().map(|d| d.0).collect();
        if r.half.is_none()
            && let Some(day) = repo::first_worked(&mut tx, r.employee_id, &dates_only).await?
        {
            return Err(bad(format!(
                "There is a time record on {}. Correct it, or reject the request.",
                dates(day, day)
            )));
        }
        let mut left = HashMap::new();
        for year in r.starts_on.year()..=r.ends_on.year() {
            let credits = repo::credits(&mut *tx, r.employee_id, year).await?;
            let credit = credits.iter().find(|c| c.key == r.leave_type);
            left.insert(
                year,
                credit.map_or(0.0, |c| (c.days + c.carried - c.used).max(0.0)),
            );
        }
        let paid = paid_days(&days, left);
        unpaid = days.iter().map(|d| d.1).sum::<f64>() - paid.iter().map(|d| d.1).sum::<f64>();
        repo::mark_paid(&mut tx, id, &paid).await?;
    }
    tx.commit().await?;

    let when = dates(r.starts_on, r.ends_on);
    // The kind of leave can say something about health or family, so it stays out of the audit log.
    audit::insert(
        &app.db,
        actor.id,
        &format!("hr.leave.{}", d.status),
        &format!("{} {}: {when}", r.employee_number, r.full_name),
    )
    .await?;
    let mut text = format!("Your leave for {when} was {}.", d.status);
    if unpaid > 0.0 {
        text += &format!(
            " Without pay: {unpaid} of {} days, because your leave credits ran out.",
            r.days
        );
    }
    if !note.is_empty() {
        text += &format!(" Note: {note}");
    }
    let title = format!("Leave {}", d.status);
    notifications::insert(&app.db, r.user_id, &title, &text).await?;
    if let Some(to) = users::by_id(&app.db, r.user_id)
        .await?
        .and_then(|u| u.email)
    {
        email::send(
            app,
            &to,
            &title,
            format!("Hello {},\n\n{text}\n", r.full_name),
        )
        .await;
    }
    Ok(())
}

pub async fn set_type_days(app: &App, actor: &User, key: &str, t: dto::TypeDays) -> Result<()> {
    check_halves(&[t.days, t.carry_over])?;
    if repo::set_type_days(&app.db, key, t.days, t.carry_over).await? == 0 {
        return Err(AppError::NotFound);
    }
    let detail = format!(
        "{key}: {} days a year, {} carried over",
        t.days, t.carry_over
    );
    audit::insert(&app.db, actor.id, "hr.leave.days", &detail).await?;
    Ok(())
}

pub async fn set_credit(
    app: &App,
    actor: &User,
    employee_id: i64,
    key: &str,
    c: dto::CreditDays,
) -> Result<()> {
    let e = employee(app, employee_id).await?;
    guard_self(actor, e.user_id)?;
    check_halves(&[c.days.unwrap_or(0.0), c.carried])?;
    repo::set_credit(&app.db, employee_id, key, &c).await?;
    audit::insert(
        &app.db,
        actor.id,
        "hr.leave.credits",
        &format!(
            "{} {}: {} leave credits changed",
            e.employee_number, e.full_name, c.year
        ),
    )
    .await?;
    Ok(())
}

/// Moves unused days from last year into this one. Safe to repeat: employees
/// who already have days carried over keep them.
pub async fn carry_over(app: &App, actor: &User) -> Result<()> {
    let year = today().year();
    let rows = repo::apply_carry_over(&app.db, year).await?;
    let detail = format!("{} to {year}: {rows} credits", year - 1);
    audit::insert(&app.db, actor.id, "hr.leave.carry_over", &detail).await?;
    Ok(())
}

/// Attaches a medical certificate or other proof, in place of any earlier one.
pub async fn add_proof(app: &App, user: &User, id: i64, bytes: Vec<u8>) -> Result<()> {
    let r = request(app, id).await?;
    if r.user_id != user.id {
        return Err(AppError::NotFound);
    }
    if !["pending", "approved"].contains(&r.status.as_str()) {
        return Err(bad("This request is closed"));
    }
    let file = storage::put(app, bytes, &["application/pdf", "image/jpeg", "image/png"]).await?;
    let saved = async {
        let mut tx = app.db.begin().await?;
        let old = repo::set_proof(&mut tx, id, file).await?;
        tx.commit().await?;
        Ok::<_, AppError>(old)
    }
    .await;
    let unused = match &saved {
        Ok(old) => *old,
        Err(_) => Some(file),
    };
    if let Some(unused) = unused
        && let Err(e) = storage::delete(app, unused).await
    {
        log::error!("could not remove a replaced leave document: {e:?}");
    }
    saved.map(|_| ())
}

/// HR, or the employee who attached it.
pub async fn proof(app: &App, auth: &Auth, id: i64) -> Result<storage::File> {
    let (_, file) = repo::proof(&app.db, id)
        .await?
        .filter(|(user_id, _)| auth.can("hr.manage") || *user_id == auth.user.id)
        .ok_or(AppError::NotFound)?;
    storage::get(app, file.ok_or(AppError::NotFound)?).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pays_the_first_days_of_each_year() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let days = [
            (day(2026, 12, 29), 1.0),
            (day(2026, 12, 30), 1.0),
            (day(2027, 1, 4), 0.5),
            (day(2027, 1, 5), 1.0),
        ];
        let paid = |a, b| -> Vec<f64> {
            let left = HashMap::from([(2026, a), (2027, b)]);
            paid_days(&days, left).iter().map(|d| d.1).collect()
        };
        assert_eq!(paid(5.0, 5.0), [1.0, 1.0, 0.5, 1.0]);
        assert_eq!(paid(1.0, 1.0), [1.0, 0.0, 0.5, 0.5]);
        assert_eq!(paid(1.5, 0.0), [1.0, 0.5, 0.0, 0.0]);
        assert_eq!(paid_days(&days[..1], HashMap::new())[0].1, 0.0);
    }
}
