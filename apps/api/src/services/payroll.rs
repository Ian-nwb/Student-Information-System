use std::collections::HashMap;

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::{
    App,
    dto::{hr::Range, payroll as dto},
    error::{AppError, Result},
    models::{
        User,
        hr::{Day, Employee},
        payroll::{Bracket, Line, Loan, Payslip, Rates, Run},
    },
    repositories::{
        audit, hr as hr_repo, leave as leave_repo, notifications, payroll as repo, users,
    },
    services::{
        billing::today,
        csv, email,
        hr::{self, Span, meals, overlap, span},
    },
};

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

// The computation

/// What one cutoff's time record means for pay. Days are scheduled working days.
#[derive(Default)]
struct Work {
    scheduled: f64,
    /// Scheduled days before hiring or after separation.
    not_employed: f64,
    absent: f64,
    unpaid_leave: f64,
    late: i32,
    undertime: i32,
    /// Scheduled minutes worked or on paid leave, for pay by the hour.
    paid_minutes: f64,
    /// Approved overtime: what it is, percent for the first eight hours, percent after, minutes.
    overtime: Vec<(&'static str, f64, f64, i32)>,
    unapproved: i32,
    incomplete: i32,
    /// Paid minutes from 10 PM to 6 AM, and the same weighted by the percent each is paid at.
    night: i32,
    night_weighted: f64,
}

/// Percent of the hourly rate for approved minutes, for the first eight hours
/// and after, from the Labor Code. A monthly salary already pays holidays that
/// fall on a working day, so only the extra is added.
fn overtime_rate(monthly: bool, workday: bool, holiday: Option<bool>) -> (&'static str, f64, f64) {
    match (holiday, workday) {
        (None, true) => ("Overtime", 125.0, 125.0),
        (None, false) => ("Rest day work", 130.0, 169.0),
        (Some(false), true) if monthly => ("Special holiday work", 30.0, 169.0),
        (Some(false), true) => ("Special holiday work", 130.0, 169.0),
        (Some(false), false) => ("Special holiday on a rest day", 150.0, 195.0),
        (Some(true), true) if monthly => ("Regular holiday work", 100.0, 260.0),
        (Some(true), true) => ("Regular holiday work", 200.0, 260.0),
        (Some(true), false) => ("Regular holiday on a rest day", 260.0, 338.0),
    }
}

/// Minutes of a full day of the schedule in effect today, without the break.
fn shift_minutes(e: &Employee, weekday: i16) -> Option<i32> {
    minutes_of(e, &e.shifts, weekday)
}

/// Minutes of a full scheduled working day on `day`, by the schedule in effect then.
fn shift_minutes_on(e: &Employee, day: NaiveDate) -> Option<i32> {
    minutes_of(
        e,
        e.shifts_on(day),
        day.weekday().number_from_monday() as i16,
    )
}

fn minutes_of(e: &Employee, shifts: &[crate::models::hr::Shift], weekday: i16) -> Option<i32> {
    let shift = shifts.iter().find(|s| s.day == weekday)?;
    let hours = span(shift.starts_at, shift.ends_at);
    let meal: i32 = meals(e).iter().map(|m| overlap(hours, *m)).sum();
    Some(hours.1 - hours.0 - meal)
}

/// Minutes from 10 PM to 6 AM worked within a part of the day, without the break. Minutes
/// count from the midnight before the time in, so a night shift runs on to the next morning.
fn night_minutes(e: &Employee, d: &Day, within: Span) -> i32 {
    let meals = meals(e);
    let both = |a: Span, b: Span| (a.0.max(b.0), a.1.min(b.1));
    d.entries
        .iter()
        .filter(|t| !t.void)
        .filter_map(|t| Some(span(t.time_in, t.time_out?)))
        .flat_map(|worked| {
            [(0, 360), (1320, 1800), (2760, 2880)].map(|night| both(both(worked, within), night))
        })
        .filter(|s| s.1 > s.0)
        .map(|s| s.1 - s.0 - meals.iter().map(|m| overlap(s, *m)).sum::<i32>())
        .sum()
}

fn work(e: &Employee, days: &[Day], regular: &HashMap<NaiveDate, bool>) -> Work {
    let mut w = Work::default();
    for d in days {
        let minutes = shift_minutes_on(e, d.day);
        let employed = d.day >= e.hired_on && e.separated_on.is_none_or(|s| d.day <= s);
        if minutes.is_some() {
            w.scheduled += 1.0;
            w.not_employed += !employed as i32 as f64;
        }
        let present = d.entries.iter().any(|t| !t.void);
        let leave = d.leave.as_ref().filter(|l| !present || l.half.is_some());
        let (length, paid) = leave.map_or((0.0, 0.0), |l| (l.length, l.paid));
        w.absent += d.absent;
        w.unpaid_leave += length - paid;
        w.late += d.late;
        w.undertime += d.undertime;
        w.incomplete += d.incomplete as i32;
        if d.starts_at.is_some() {
            let full = minutes.unwrap_or(0) as f64;
            if present {
                w.paid_minutes += full * (1.0 - length) - (d.late + d.undertime) as f64;
            }
            w.paid_minutes += full * paid;
        }
        let approved = d.overtime_approved.unwrap_or(0).min(d.overtime);
        if approved > 0 {
            let (label, first, after) = overtime_rate(
                e.pay_basis == "monthly",
                minutes.is_some(),
                regular.get(&d.day).copied(),
            );
            w.overtime.push((label, first, after, approved));
            // The night rate goes on top of the full rate of the day, with what the salary already pays.
            let (_, first, after) =
                overtime_rate(false, minutes.is_some(), regular.get(&d.day).copied());
            let from = d.starts_at.zip(d.ends_at).map_or(0, |(a, b)| span(a, b).1);
            let night = night_minutes(e, d, (from, 2880)).min(approved);
            let ninth_hour_on = (approved - 480).clamp(0, night);
            w.night += night;
            w.night_weighted +=
                (night - ninth_hour_on) as f64 * first + ninth_hour_on as f64 * after;
        }
        if let Some((start, end)) = d.starts_at.zip(d.ends_at) {
            let night = night_minutes(e, d, span(start, end));
            w.night += night;
            w.night_weighted += night as f64 * 100.0;
        }
        if d.overtime_approved.is_none() {
            w.unapproved += d.overtime;
        }
    }
    w
}

/// A month's contributions on a month's pay.
fn contributions(r: &Rates, pay: i64) -> Vec<(&'static str, &'static str, &'static str, i64)> {
    if pay <= 0 {
        return Vec::new();
    }
    let percent = |of: i64, rate: f64| (of as f64 * rate / 100.0).round() as i64;
    // Salary credits go by 500 pesos, each covering 250 below to 250 above.
    let credit = ((pay + 25_000) / 50_000 * 50_000).clamp(r.sss_min_credit, r.sss_max_credit);
    let ec = if credit >= r.sss_ec_from {
        r.sss_ec_high
    } else {
        r.sss_ec_low
    };
    let premium = percent(
        pay.clamp(r.philhealth_min_salary, r.philhealth_max_salary),
        r.philhealth,
    );
    let fund = pay.min(r.pagibig_max_salary);
    vec![
        ("deduction", "sss", "SSS", percent(credit, r.sss_employee)),
        ("deduction", "philhealth", "PhilHealth", premium / 2),
        (
            "deduction",
            "pagibig",
            "Pag-IBIG",
            percent(fund, r.pagibig_employee),
        ),
        (
            "employer",
            "sss_employer",
            "SSS, employer share",
            percent(credit, r.sss_employer),
        ),
        ("employer", "sss_ec", "SSS employees' compensation", ec),
        (
            "employer",
            "philhealth_employer",
            "PhilHealth, employer share",
            premium - premium / 2,
        ),
        (
            "employer",
            "pagibig_employer",
            "Pag-IBIG, employer share",
            percent(fund, r.pagibig_employer),
        ),
    ]
}

fn tax(brackets: &[Bracket], taxable: i64) -> i64 {
    brackets
        .iter()
        .rfind(|b| taxable > b.over_centavos)
        .map_or(0, |b| {
            b.base_centavos + ((taxable - b.over_centavos) as f64 * b.rate / 100.0).round() as i64
        })
}

struct Rules<'a> {
    rates: &'a Rates,
    brackets: &'a [Bracket],
    /// The 16th to the end of the month, when contributions are settled on the whole month.
    second: bool,
    run: &'a Run,
}

/// What earlier payrolls already counted: in the month for contributions, in the year for 13th month pay.
#[derive(Default)]
struct Earlier {
    base: i64,
    contributed: HashMap<String, i64>,
    year: repo::Year,
}

struct Computed {
    lines: Vec<Line>,
    base: i64,
    gross: i64,
    deductions: i64,
    net: i64,
}

fn sum<'a>(lines: impl IntoIterator<Item = &'a Line>) -> i64 {
    lines.into_iter().map(|l| l.amount_centavos).sum()
}

fn duration(minutes: i32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} hr"),
        (h, m) => format!("{h} hr {m} min"),
    }
}

fn compute(
    e: &Employee,
    w: &Work,
    rules: &Rules,
    earlier: &Earlier,
    manual: &[Line],
    loans: &[Loan],
) -> Computed {
    let line = |kind: &str, code: &str, label: &str, detail: String, amount: i64| Line {
        kind: kind.into(),
        code: code.into(),
        label: label.into(),
        detail,
        amount_centavos: amount,
        taxable: true,
        ..Line::default()
    };
    let days = |n: f64| format!("{n} {}", if n == 1.0 { "day" } else { "days" });
    let mut lines = Vec::new();
    let rate = e.rate_centavos as f64;
    let week: Vec<i32> = (1..=7).filter_map(|d| shift_minutes(e, d)).collect();
    let (base, minute_rate) = if e.pay_basis == "monthly" {
        // Working days in a year: 261 for five days a week, 313 for six.
        let per_week = if week.is_empty() {
            5.0
        } else {
            week.len() as f64
        };
        let daily = rate * 12.0 / (per_week * 52.18).round();
        let minutes = if week.is_empty() {
            480.0
        } else {
            week.iter().sum::<i32>() as f64 / per_week
        };
        let minute_rate = daily / minutes;
        let basic = e.rate_centavos / 2;
        lines.push(line("earning", "basic", "Basic pay", String::new(), basic));
        let mut left = basic;
        // A cutoff can have more or fewer working days than the yearly average, so
        // someone out for all of it gets nothing, and nobody loses more than the basic pay.
        let nothing_worked =
            w.scheduled > 0.0 && w.not_employed + w.absent + w.unpaid_leave >= w.scheduled;
        let mut less = |code: &str, label: &str, detail: String, amount: f64| {
            let amount = (amount.round() as i64).min(left);
            left -= amount;
            if amount > 0 {
                lines.push(line("time", code, label, detail, amount));
            }
            amount
        };
        let not_employed = less(
            "not_employed",
            "Days not employed",
            days(w.not_employed),
            w.not_employed * daily,
        );
        less("absent", "Absences", days(w.absent), w.absent * daily);
        less(
            "unpaid_leave",
            "Leave without pay",
            days(w.unpaid_leave),
            w.unpaid_leave * daily,
        );
        less(
            "late",
            "Late",
            duration(w.late),
            w.late as f64 * minute_rate,
        );
        less(
            "undertime",
            "Undertime",
            duration(w.undertime),
            w.undertime as f64 * minute_rate,
        );
        if nothing_worked {
            less(
                "absent",
                "Rest of the cutoff not worked",
                String::new(),
                basic as f64,
            );
        }
        (basic - not_employed, minute_rate)
    } else {
        let minute_rate = rate / 60.0;
        let pay = (w.paid_minutes * minute_rate).round() as i64;
        lines.push(line(
            "earning",
            "basic",
            "Hours worked and paid leave",
            duration(w.paid_minutes as i32),
            pay,
        ));
        (pay, minute_rate)
    };
    for (label, first, after, minutes) in &w.overtime {
        let regular = (*minutes).min(480);
        let percent = regular as f64 * first + (minutes - regular) as f64 * after;
        let amount = (minute_rate * percent / 100.0).round() as i64;
        match lines
            .iter_mut()
            .find(|l| l.code == "overtime" && l.label == *label)
        {
            Some(l) => l.amount_centavos += amount,
            None => lines.push(line("earning", "overtime", label, String::new(), amount)),
        }
    }
    for l in lines.iter_mut().filter(|l| l.code == "overtime") {
        let minutes = w
            .overtime
            .iter()
            .filter(|o| o.0 == l.label)
            .map(|o| o.3)
            .sum();
        l.detail = duration(minutes);
    }
    if w.night > 0 {
        let amount = minute_rate * rules.rates.night_rate / 100.0 * w.night_weighted / 100.0;
        lines.push(line(
            "earning",
            "night",
            "Night differential",
            duration(w.night),
            amount.round() as i64,
        ));
    }
    let idle = w.scheduled > 0.0 && w.not_employed >= w.scheduled;
    if e.allowance_centavos > 0 && !idle {
        lines.push(line(
            "earning",
            "allowance",
            "Allowances",
            String::new(),
            e.allowance_centavos / 2,
        ));
    }
    let r = rules.rates;
    for (label, month, limit) in [
        ("Rice allowance", e.rice_centavos, r.rice_limit),
        ("Clothing allowance", e.clothing_centavos, r.clothing_limit),
        ("Laundry allowance", e.laundry_centavos, r.laundry_limit),
        ("Medical allowance", e.medical_centavos, r.medical_limit),
    ] {
        if idle {
            continue;
        }
        let free = month.min(limit) / 2;
        // What is over the limit counts with 13th month pay and other benefits.
        for (code, label, amount) in [
            ("allowance", label.to_string(), free),
            (
                "bonus",
                format!("{label}, over the tax-free limit"),
                month / 2 - free,
            ),
        ] {
            if amount > 0 {
                let l = line("earning", code, &label, String::new(), amount);
                lines.push(Line {
                    taxable: false,
                    ..l
                });
            }
        }
    }

    // Half of an estimate in the first cutoff, then the rest of the month's real amount.
    let month = if rules.second {
        earlier.base + base
    } else {
        base * 2
    };
    let run = rules.run;
    let leaving = e
        .separated_on
        .is_some_and(|d| (run.starts_on..=run.ends_on).contains(&d));
    // Whoever leaves gets their share of the 13th month with the last pay.
    if run.thirteenth || leaving {
        let of = |kind: &str, code: &str| {
            sum(lines
                .iter()
                .filter(|l| l.kind == kind && (code.is_empty() || l.code == code)))
        };
        let mut basic = earlier.year.basic + of("earning", "basic") - of("time", "");
        // It is due by December 24, before the last cutoff of the year has ended.
        if run.starts_on.month() == 12
            && !rules.second
            && e.pay_basis == "monthly"
            && e.separated_on.is_none()
        {
            basic += e.rate_centavos / 2;
        }
        let due = (basic + 6) / 12 - earlier.year.thirteenth;
        if due > 0 {
            let detail = format!("basic pay of {} this year / 12", csv::amount(basic));
            let l = line("earning", "thirteenth", "13th month pay", detail, due);
            lines.push(Line {
                taxable: false,
                ..l
            });
        }
    }
    let month_pay = if e.pay_basis == "monthly" {
        e.rate_centavos
    } else {
        month
    };
    let bonus = run.bonus_centavos + (month_pay as f64 * run.bonus_percent / 100.0).round() as i64;
    if bonus > 0 && !idle {
        let l = line("earning", "bonus", &run.bonus_label, String::new(), bonus);
        lines.push(Line {
            taxable: false,
            ..l
        });
    }
    lines.extend(manual.iter().cloned());

    for (kind, code, label, amount) in contributions(rules.rates, month) {
        let amount = if rules.second {
            (amount - earlier.contributed.get(code).copied().unwrap_or(0)).max(0)
        } else {
            amount / 2
        };
        if amount > 0 {
            lines.push(line(kind, code, label, String::new(), amount));
        }
    }
    let total = |lines: &[Line], kind: &str, taxable_only: bool| {
        sum(lines
            .iter()
            .filter(|l| l.kind == kind && (l.taxable || !taxable_only)))
    };
    let contributed = sum(lines
        .iter()
        .filter(|l| ["sss", "philhealth", "pagibig"].contains(&l.code.as_str())));
    // 13th month pay and bonuses are taxed only for what goes over the year's limit.
    let benefits = sum(lines
        .iter()
        .filter(|l| ["thirteenth", "bonus"].contains(&l.code.as_str())));
    let over = (benefits - (r.benefits_limit - earlier.year.benefits).max(0)).max(0);
    // shortcut: the excess is taxed with this cutoff's pay, spread it over the year if large bonuses are common.
    let taxable =
        total(&lines, "earning", true) + over - total(&lines, "time", false) - contributed;
    let withheld = tax(rules.brackets, taxable);
    if withheld > 0 {
        lines.push(line(
            "deduction",
            "tax",
            "Withholding tax",
            if over > 0 {
                format!("with {} over the tax-free limit", csv::amount(over))
            } else {
                String::new()
            },
            withheld,
        ));
    }
    let gross = total(&lines, "earning", false) - total(&lines, "time", false);
    for loan in loans.iter().filter(|l| l.employee_id == e.id && !l.stopped) {
        let due = (loan.total_centavos - loan.paid_centavos).min(loan.per_cutoff_centavos);
        // A loan never takes more than what is left of the pay.
        let due = due.min(gross - total(&lines, "deduction", false));
        if due > 0 {
            let mut l = line("deduction", "loan", &loan.name, String::new(), due);
            l.loan_id = Some(loan.id);
            lines.push(l);
        }
    }
    let deductions = total(&lines, "deduction", false);
    Computed {
        lines,
        base,
        gross,
        deductions,
        net: gross - deductions,
    }
}

// Runs

fn cutoff(from: NaiveDate) -> Result<(NaiveDate, NaiveDate)> {
    match from.day() {
        1 => Ok((from, from + Days::new(14))),
        16 => Ok((
            from,
            from.with_day(1).unwrap_or(from) + Months::new(1) - Days::new(1),
        )),
        _ => Err(bad("A payroll starts on the 1st or the 16th")),
    }
}

pub async fn create(app: &App, actor: &User, from: NaiveDate) -> Result<i64> {
    let (from, to) = cutoff(from)?;
    if to >= today() {
        return Err(bad(
            "This cutoff has not ended. Prepare the payroll the day after.",
        ));
    }
    // Contributions and loans build on earlier payrolls, so they go in order.
    if let Some((a, b)) = repo::unfinished_before(&app.db, from).await? {
        return Err(bad(format!(
            "The payroll for {a} to {b} has to be approved first"
        )));
    }
    if repo::later_run_exists(&app.db, from).await? {
        return Err(bad("There is already a payroll for a later cutoff"));
    }
    let id = repo::insert_run(&app.db, from, to, actor.id).await?;
    recompute(app, id).await?;
    audit::insert(
        &app.db,
        actor.id,
        "payroll.create",
        &format!("{from} to {to}"),
    )
    .await?;
    Ok(id)
}

/// Computes every payslip of a draft again from the current records.
pub async fn recompute(app: &App, id: i64) -> Result<()> {
    let run = repo::run(&app.db, id).await?.ok_or(AppError::NotFound)?;
    let range = Range {
        from: run.starts_on,
        to: run.ends_on,
    };
    let records = hr::time_records(app, &range, None).await?;
    let employees = hr_repo::employees(&app.db, None).await?;
    let regular: HashMap<_, _> = hr_repo::holidays(&app.db, range.from, range.to)
        .await?
        .into_iter()
        .map(|h| (h.day, h.regular))
        .collect();

    let mut tx = app.db.begin().await?;
    if repo::lock_run(&mut tx, id).await?.as_deref() != Some("draft") {
        return Err(bad("Only a draft can be computed again"));
    }
    let rates = repo::rates(&mut *tx).await?;
    let brackets = repo::brackets(&mut *tx).await?;
    let loans = repo::loans(&mut *tx, Some(id)).await?;
    let manual = repo::manual_lines(&mut tx, id).await?;
    let month = range.from.with_day(1).unwrap_or(range.from);
    let (bases, contributed) = repo::earlier_in_month(&mut tx, month, range.from).await?;
    let mut earlier = HashMap::<i64, Earlier>::new();
    for (e, base) in bases {
        earlier.entry(e).or_default().base = base;
    }
    for ((e, code), amount) in contributed {
        let entry = earlier.entry(e).or_default();
        entry.contributed.insert(code, amount);
    }
    for year in repo::earlier_in_year(&mut tx, range.from).await? {
        let entry = earlier.entry(year.employee_id).or_default();
        entry.year = year;
    }
    let rules = Rules {
        rates: &rates,
        brackets: &brackets,
        second: range.from.day() == 16,
        run: &run,
    };
    let mut included = Vec::new();
    for e in &employees {
        let Some(record) = records.iter().find(|r| r.employee_id == e.id) else {
            continue;
        };
        let w = work(e, &record.days, &regular);
        let c = compute(
            e,
            &w,
            &rules,
            earlier.entry(e.id).or_default(),
            manual.get(&e.id).map_or(&[], |m| m),
            &loans,
        );
        let mut problems = Vec::new();
        if e.shifts.is_empty() {
            problems.push("No work schedule".to_string());
        }
        if w.incomplete > 0 {
            problems.push(format!("{} without a time out", w.incomplete));
        }
        if c.net < 0 {
            problems.push("Net pay is below zero".into());
        }
        let note = if w.unapproved > 0 {
            format!("{} of overtime not approved", duration(w.unapproved))
        } else {
            String::new()
        };
        let amounts = repo::Amounts {
            base: c.base,
            gross: c.gross,
            deductions: c.deductions,
            net: c.net,
            problem: &problems.join(", "),
            note: &note,
        };
        repo::save_payslip(&mut tx, id, e, &amounts, &c.lines).await?;
        included.push(e.id);
    }
    repo::keep_only(&mut tx, id, &included).await?;
    tx.commit().await?;
    Ok(())
}

/// Includes 13th month pay or a bonus for everyone in a draft.
pub async fn set_extras(app: &App, actor: &User, id: i64, x: dto::Extras) -> Result<()> {
    if (x.bonus_percent > 0.0 || x.bonus_centavos > 0) && x.bonus_label.trim().len() < 3 {
        return Err(bad("Enter the name of the bonus"));
    }
    if repo::set_extras(&app.db, id, &x).await? == 0 {
        return Err(bad("Only a draft can be changed"));
    }
    recompute(app, id).await?;
    let detail = format!(
        "run {id}: 13th month pay {}, bonus {}",
        if x.thirteenth {
            "included"
        } else {
            "not included"
        },
        if x.bonus_label.trim().is_empty() {
            "none"
        } else {
            x.bonus_label.trim()
        },
    );
    audit::insert(&app.db, actor.id, "payroll.extras", &detail).await?;
    Ok(())
}

pub async fn delete(app: &App, actor: &User, id: i64) -> Result<()> {
    let run = repo::run(&app.db, id).await?.ok_or(AppError::NotFound)?;
    if repo::delete_draft(&app.db, id).await? == 0 {
        return Err(bad("Only a draft can be deleted"));
    }
    let detail = format!("{} to {}", run.starts_on, run.ends_on);
    audit::insert(&app.db, actor.id, "payroll.delete", &detail).await?;
    Ok(())
}

/// Moves a run along: draft, for approval, approved, released. The Owner approves or sends it back.
pub async fn step(app: &App, actor: &User, can_approve: bool, id: i64, s: dto::Step) -> Result<()> {
    let from = match s.status.as_str() {
        "for_approval" => "draft",
        "approved" | "draft" => "for_approval",
        "released" => "approved",
        _ => return Err(bad("Choose the next step")),
    };
    if from == "for_approval" && !can_approve {
        return Err(AppError::Forbidden("The Owner approves payroll"));
    }
    let note = s.note.trim();
    if s.status == "draft" && note.is_empty() {
        return Err(bad("Say what has to be changed"));
    }
    if s.status == "for_approval" {
        // What the Owner sees has to match the records at this moment.
        recompute(app, id).await?;
    }
    let run = repo::run(&app.db, id).await?.ok_or(AppError::NotFound)?;
    if s.status == "for_approval" && run.problems > 0 {
        return Err(bad("Fix the payslips marked with a problem first"));
    }
    if s.status == "for_approval" && run.employees == 0 {
        return Err(bad("This payroll has no employees"));
    }
    let mut tx = app.db.begin().await?;
    if repo::lock_run(&mut tx, id).await?.as_deref() != Some(from) {
        return Err(AppError::Conflict(
            "This payroll has changed. Reload the page.",
        ));
    }
    repo::set_status(&mut tx, id, &s.status, actor.id, note).await?;
    tx.commit().await?;

    let period = format!(
        "{} to {}",
        run.starts_on.format("%B %-d"),
        run.ends_on.format("%B %-d, %Y")
    );
    audit::insert(&app.db, actor.id, &format!("payroll.{}", s.status), &period).await?;
    let (role, title, text) = match s.status.as_str() {
        "for_approval" => (
            "owner",
            "Payroll to approve",
            format!("The payroll for {period} is ready for your approval."),
        ),
        "draft" => (
            "hr",
            "Payroll sent back",
            format!("The payroll for {period} was sent back: {note}"),
        ),
        "approved" => (
            "hr",
            "Payroll approved",
            format!("The payroll for {period} was approved and can be released."),
        ),
        _ => ("", "", String::new()),
    };
    if !role.is_empty() {
        for to in leave_repo::approver_ids(&app.db, role, actor.id).await? {
            notifications::insert(&app.db, to, title, &text).await?;
        }
        return Ok(());
    }
    // No amounts in the message: email is not private enough for pay.
    let text =
        format!("Your payslip for {period} is ready. Sign in and open My payslips to see it.");
    for slip in repo::payslips(&app.db, id).await? {
        notifications::insert(&app.db, slip.user_id, "Payslip released", &text).await?;
        if let Some(to) = users::by_id(&app.db, slip.user_id)
            .await?
            .and_then(|u| u.email)
        {
            let body = format!("Hello {},\n\n{text}\n", slip.full_name);
            email::send(app, &to, "Payslip released", body).await;
        }
    }
    Ok(())
}

// Payslips

pub async fn payslip(app: &App, id: i64) -> Result<Payslip> {
    repo::payslip(&app.db, id).await?.ok_or(AppError::NotFound)
}

async fn editable(app: &App, actor: &User, payslip_id: i64) -> Result<Payslip> {
    let slip = payslip(app, payslip_id).await?;
    hr::guard_self(actor, slip.user_id)?;
    if slip.status != "draft" {
        return Err(bad(
            "This payroll was already submitted. Add the adjustment to the next one.",
        ));
    }
    Ok(slip)
}

pub async fn adjust(app: &App, actor: &User, id: i64, a: dto::Adjustment) -> Result<()> {
    let slip = editable(app, actor, id).await?;
    let line = Line {
        kind: if a.earning { "earning" } else { "deduction" }.into(),
        code: if a.earning && a.bonus {
            "bonus"
        } else {
            "adjustment"
        }
        .into(),
        label: a.label.trim().into(),
        amount_centavos: a.amount_centavos,
        taxable: a.earning && a.taxable && !a.bonus,
        ..Line::default()
    };
    repo::add_line(&app.db, id, &line).await?;
    let detail = format!(
        "{} {}: added {}",
        slip.employee_number, slip.full_name, line.label
    );
    audit::insert(&app.db, actor.id, "payroll.adjust", &detail).await?;
    recompute(app, slip.run_id).await
}

pub async fn remove_adjustment(app: &App, actor: &User, line_id: i64) -> Result<()> {
    let id = repo::payslip_of_manual_line(&app.db, line_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let slip = editable(app, actor, id).await?;
    repo::delete_line(&app.db, line_id).await?;
    let detail = format!(
        "{} {}: removed an adjustment",
        slip.employee_number, slip.full_name
    );
    audit::insert(&app.db, actor.id, "payroll.adjust", &detail).await?;
    recompute(app, slip.run_id).await
}

// Loans, overtime and rates

pub async fn add_loan(app: &App, actor: &User, l: dto::NewLoan) -> Result<()> {
    let e = hr::employee(app, l.employee_id).await?;
    hr::guard_self(actor, e.user_id)?;
    repo::insert_loan(&app.db, &l).await?;
    let detail = format!("{} {}: {}", e.employee_number, e.full_name, l.name.trim());
    audit::insert(&app.db, actor.id, "payroll.loan.add", &detail).await?;
    Ok(())
}

pub async fn stop_loan(app: &App, actor: &User, id: i64, stopped: bool) -> Result<()> {
    let loan = repo::loans(&app.db, None)
        .await?
        .into_iter()
        .find(|l| l.id == id)
        .ok_or(AppError::NotFound)?;
    let e = hr::employee(app, loan.employee_id).await?;
    hr::guard_self(actor, e.user_id)?;
    repo::set_loan_stopped(&app.db, id, stopped).await?;
    let action = if stopped {
        "payroll.loan.stop"
    } else {
        "payroll.loan.resume"
    };
    let detail = format!("{} {}: {}", e.employee_number, e.full_name, loan.name);
    audit::insert(&app.db, actor.id, action, &detail).await?;
    Ok(())
}

pub async fn approve_overtime(
    app: &App,
    actor: &User,
    employee_id: i64,
    o: dto::Overtime,
) -> Result<()> {
    let e = hr::employee(app, employee_id).await?;
    hr::guard_self(actor, e.user_id)?;
    guard_locked(app, o.day).await?;
    let range = Range {
        from: o.day,
        to: o.day,
    };
    let worked = hr::time_records(app, &range, Some(employee_id))
        .await?
        .pop()
        .map_or(0, |r| r.totals.overtime);
    if !(0..=worked).contains(&o.minutes) {
        return Err(bad(format!(
            "Enter 0 to {worked} minutes, the overtime on this day"
        )));
    }
    repo::set_overtime(&app.db, employee_id, o.day, o.minutes, actor.id).await?;
    let detail = format!(
        "{} {}: {} minutes on {}",
        e.employee_number, e.full_name, o.minutes, o.day
    );
    audit::insert(&app.db, actor.id, "hr.overtime", &detail).await?;
    Ok(())
}

/// Time records stop changing once their payroll was sent for approval.
pub async fn guard_locked(app: &App, day: NaiveDate) -> Result<()> {
    if repo::locked(&app.db, day).await? {
        return Err(bad(
            "The payroll for this day was already submitted. Add an adjustment to the next payroll instead.",
        ));
    }
    Ok(())
}

pub async fn set_rates(app: &App, actor: &User, r: dto::AllRates) -> Result<()> {
    if r.brackets.is_empty()
        || r.brackets.len() > 20
        || r.brackets.windows(2).any(|b| {
            b[0].over_centavos >= b[1].over_centavos || b[0].base_centavos > b[1].base_centavos
        })
    {
        return Err(bad(
            "List the tax brackets from the lowest pay to the highest",
        ));
    }
    let mut tx = app.db.begin().await?;
    repo::set_rates(&mut tx, &r.rates, &r.brackets).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "payroll.rates",
        "contribution and tax tables changed",
    )
    .await?;
    Ok(())
}

// Exports

async fn exportable(app: &App, id: i64) -> Result<(String, Vec<Payslip>)> {
    let run = repo::run(&app.db, id).await?.ok_or(AppError::NotFound)?;
    Ok((
        run.starts_on.to_string(),
        repo::payslips(&app.db, id).await?,
    ))
}

pub async fn register_csv(app: &App, id: i64) -> Result<(String, String)> {
    let (date, slips) = exportable(app, id).await?;
    let rows = slips.iter().map(|s| {
        let of = |kind: &str, code: &str| {
            csv::amount(sum(s
                .lines
                .iter()
                .filter(|l| l.kind == kind && (code.is_empty() || l.code == code))))
        };
        vec![
            s.employee_number.clone(),
            s.full_name.clone(),
            s.position.clone(),
            s.department.clone(),
            of("earning", "basic"),
            of("time", ""),
            of("earning", "overtime"),
            of("earning", "night"),
            of("earning", "allowance"),
            of("earning", "thirteenth"),
            of("earning", "bonus"),
            of("earning", "adjustment"),
            csv::amount(s.gross_centavos),
            of("deduction", "sss"),
            of("deduction", "philhealth"),
            of("deduction", "pagibig"),
            of("deduction", "tax"),
            of("deduction", "loan"),
            of("deduction", "adjustment"),
            csv::amount(s.net_centavos),
        ]
    });
    let header = [
        "Employee no.",
        "Name",
        "Position",
        "Department",
        "Basic pay",
        "Absences and lates",
        "Overtime",
        "Night differential",
        "Allowances",
        "13th month pay",
        "Bonuses",
        "Other earnings",
        "Gross pay",
        "SSS",
        "PhilHealth",
        "Pag-IBIG",
        "Withholding tax",
        "Loans",
        "Other deductions",
        "Net pay",
    ];
    Ok((
        format!("payroll-register-{date}.csv"),
        csv::file(&header, rows),
    ))
}

pub async fn bank_csv(app: &App, id: i64) -> Result<(String, String)> {
    let run = repo::run(&app.db, id).await?.ok_or(AppError::NotFound)?;
    if !["approved", "released"].contains(&run.status.as_str()) {
        return Err(bad(
            "The bank list is available once the payroll is approved",
        ));
    }
    let (date, slips) = exportable(app, id).await?;
    let rows = slips.iter().filter(|s| s.net_centavos > 0).map(|s| {
        vec![
            s.bank_account.clone(),
            s.full_name.clone(),
            csv::amount(s.net_centavos),
        ]
    });
    Ok((
        format!("bank-payroll-{date}.csv"),
        csv::file(&["Account number", "Name", "Amount"], rows),
    ))
}

/// One agency's contributions for a month, from approved payrolls.
pub async fn remittance_csv(app: &App, q: dto::Remittance) -> Result<(String, String)> {
    let (number, label) = match q.agency.as_str() {
        "sss" => (("sss_number", "sss"), "SSS number"),
        "philhealth" => (("philhealth_number", "philhealth"), "PhilHealth number"),
        "pagibig" => (("pagibig_number", "pagibig"), "Pag-IBIG number"),
        _ => return Err(bad("Choose SSS, PhilHealth or Pag-IBIG")),
    };
    let from = q.month.with_day(1).unwrap_or(q.month);
    let to = from + Months::new(1) - Days::new(1);
    let sss = number.1 == "sss";
    let rows = repo::remittance(&app.db, number.0, number.1, from, to).await?;
    let mut header = vec![label, "Name", "Employee share", "Employer share"];
    if sss {
        header.push("EC");
    }
    header.push("Total");
    let rows = rows.into_iter().map(|r| {
        let mut row = vec![
            r.number,
            r.full_name,
            csv::amount(r.employee),
            csv::amount(r.employer),
        ];
        if sss {
            row.push(csv::amount(r.ec));
        }
        row.push(csv::amount(r.employee + r.employer + r.ec));
        row
    });
    Ok((
        format!("{}-{}.csv", q.agency, from.format("%Y-%m")),
        csv::file(&header, rows),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::hr::Shift;
    use chrono::NaiveTime;

    fn employee(basis: &str, rate: i64, days: i16) -> Employee {
        let at = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        Employee {
            id: 1,
            user_id: 1,
            full_name: String::new(),
            email: None,
            employee_number: String::new(),
            position: String::new(),
            department: String::new(),
            employment_type: "full_time".into(),
            pay_basis: basis.into(),
            rate_centavos: rate,
            allowance_centavos: 0,
            rice_centavos: 0,
            clothing_centavos: 0,
            laundry_centavos: 0,
            medical_centavos: 0,
            sss_number: String::new(),
            philhealth_number: String::new(),
            pagibig_number: String::new(),
            tin: String::new(),
            bank_account: String::new(),
            hired_on: NaiveDate::MIN,
            separated_on: None,
            break_starts_at: Some(at(12)),
            break_ends_at: Some(at(13)),
            shifts: (1..=days)
                .map(|day| Shift {
                    day,
                    starts_at: at(8),
                    ends_at: at(17),
                })
                .collect(),
            schedules: Vec::new(),
        }
    }

    fn rates() -> Rates {
        Rates {
            sss_employee: 5.0,
            sss_employer: 10.0,
            sss_min_credit: 500_000,
            sss_max_credit: 3_500_000,
            sss_ec_low: 1_000,
            sss_ec_high: 3_000,
            sss_ec_from: 1_500_000,
            philhealth: 5.0,
            philhealth_min_salary: 1_000_000,
            philhealth_max_salary: 10_000_000,
            pagibig_employee: 2.0,
            pagibig_employer: 2.0,
            pagibig_max_salary: 1_000_000,
            night_rate: 10.0,
            rice_limit: 250_000,
            clothing_limit: 66_666,
            laundry_limit: 40_000,
            medical_limit: 33_300,
            benefits_limit: 9_000_000,
        }
    }

    fn draft(from: &str, to: &str) -> Run {
        Run {
            id: 1,
            starts_on: from.parse().unwrap(),
            ends_on: to.parse().unwrap(),
            status: "draft".into(),
            prepared_by: String::new(),
            approved_by: None,
            approved_at: None,
            released_at: None,
            note: String::new(),
            thirteenth: false,
            bonus_label: String::new(),
            bonus_percent: 0.0,
            bonus_centavos: 0,
            employees: 0,
            gross_centavos: 0,
            deductions_centavos: 0,
            net_centavos: 0,
            problems: 0,
        }
    }

    fn brackets() -> Vec<Bracket> {
        [
            (1_041_700, 0, 15.0),
            (1_666_700, 93_750, 20.0),
            (3_333_300, 427_070, 25.0),
        ]
        .map(|(over_centavos, base_centavos, rate)| Bracket {
            over_centavos,
            base_centavos,
            rate,
        })
        .to_vec()
    }

    fn run(e: &Employee, w: Work, manual: &[Line], loans: &[Loan]) -> Computed {
        let (rates, brackets) = (rates(), brackets());
        let run = draft("2026-11-01", "2026-11-15");
        let rules = Rules {
            rates: &rates,
            brackets: &brackets,
            second: false,
            run: &run,
        };
        compute(e, &w, &rules, &Earlier::default(), manual, loans)
    }

    fn of(c: &Computed, code: &str) -> i64 {
        sum(c.lines.iter().filter(|l| l.code == code))
    }

    #[test]
    fn contributions_follow_the_tables() {
        let of = |pay: i64| {
            contributions(&rates(), pay)
                .iter()
                .map(|c| c.3)
                .collect::<Vec<_>>()
        };
        // SSS, PhilHealth, Pag-IBIG, then the employer's SSS, EC, PhilHealth and Pag-IBIG.
        assert_eq!(
            of(3_000_000),
            [150_000, 75_000, 20_000, 300_000, 3_000, 75_000, 20_000]
        );
        assert_eq!(
            of(400_000),
            [25_000, 25_000, 8_000, 50_000, 1_000, 25_000, 8_000]
        );
        assert_eq!(
            of(20_000_000),
            [175_000, 250_000, 20_000, 350_000, 3_000, 250_000, 20_000]
        );
        let sss = |pay| of(pay)[0];
        assert_eq!(
            (sss(524_999), sss(525_000), sss(574_999)),
            (25_000, 27_500, 27_500)
        );
        let ec = |pay| of(pay)[4];
        assert_eq!((ec(1_474_999), ec(1_475_000)), (1_000, 3_000));
        assert!(contributions(&rates(), 0).is_empty());
    }

    #[test]
    fn tax_follows_the_brackets() {
        let of = |pay| tax(&brackets(), pay);
        assert_eq!(of(1_041_700), 0);
        assert_eq!(of(1_500_000), 68_745);
        assert_eq!(of(2_000_000), 160_410);
        assert_eq!(of(4_000_000), 593_745);
    }

    #[test]
    fn monthly_pay() {
        let e = employee("monthly", 2_610_000, 5); // 1,200.00 a day, 2.50 a minute
        let full = run(
            &e,
            Work {
                scheduled: 11.0,
                ..Work::default()
            },
            &[],
            &[],
        );
        assert_eq!((of(&full, "basic"), full.gross), (1_305_000, 1_305_000));
        // Half of 1,300.00 SSS, 652.50 PhilHealth and 200.00 Pag-IBIG.
        assert_eq!(
            (
                of(&full, "sss"),
                of(&full, "philhealth"),
                of(&full, "pagibig")
            ),
            (65_000, 32_625, 10_000)
        );
        assert_eq!(
            of(&full, "tax"),
            ((1_305_000 - 107_625 - 1_041_700) as f64 * 0.15).round() as i64
        );
        assert_eq!(full.net, full.gross - 107_625 - of(&full, "tax"));

        let w = Work {
            scheduled: 11.0,
            absent: 1.5,
            late: 10,
            undertime: 20,
            ..Work::default()
        };
        let c = run(&e, w, &[], &[]);
        assert_eq!(
            (of(&c, "absent"), of(&c, "late"), of(&c, "undertime")),
            (180_000, 2_500, 5_000)
        );
        assert_eq!(of(&c, "sss"), 65_000, "contributions stay on the basic pay");

        // Out for all ten days of a short cutoff: no pay, though ten days is less than half a month.
        let gone = run(
            &e,
            Work {
                scheduled: 10.0,
                absent: 10.0,
                ..Work::default()
            },
            &[],
            &[],
        );
        assert_eq!(gone.gross, 0);
        let gone = run(
            &e,
            Work {
                scheduled: 12.0,
                absent: 12.0,
                ..Work::default()
            },
            &[],
            &[],
        );
        assert_eq!(gone.gross, 0);
        assert!(
            gone.net < 0,
            "contributions are still due, which HR has to settle"
        );
    }

    #[test]
    fn overtime_by_kind_of_day() {
        let e = employee("monthly", 2_610_000, 5); // 150.00 an hour
        let pay = |workday, holiday, minutes| {
            let (label, first, after) = overtime_rate(true, workday, holiday);
            let w = Work {
                scheduled: 11.0,
                overtime: vec![(label, first, after, minutes)],
                ..Work::default()
            };
            of(&run(&e, w, &[], &[]), "overtime")
        };
        assert_eq!(pay(true, None, 60), 18_750);
        assert_eq!(
            pay(false, None, 540),
            156_000 + 25_350,
            "rest day: 8 hours at 130%, 1 at 169%"
        );
        assert_eq!(
            pay(true, Some(true), 480),
            120_000,
            "the salary already pays the day once"
        );
        assert_eq!(pay(false, Some(true), 60), 39_000);
        assert_eq!(
            overtime_rate(false, true, Some(true)).1,
            200.0,
            "by the hour, the day is not paid yet"
        );
    }

    #[test]
    fn hourly_pay_and_month_end() {
        let e = employee("hourly", 35_000, 3);
        let (rates, brackets) = (rates(), brackets());
        let rules = Rules {
            rates: &rates,
            brackets: &brackets,
            second: true,
            run: &draft("2026-11-16", "2026-11-30"),
        };
        let w = Work {
            paid_minutes: 1_200.0,
            ..Work::default()
        };
        // 7,000.00 now and 5,000.00 earlier: contributions on 12,000.00, less what was taken.
        let c = compute(
            &e,
            &w,
            &rules,
            &Earlier {
                base: 500_000,
                contributed: [("sss".to_string(), 25_000)].into(),
                ..Earlier::default()
            },
            &[],
            &[],
        );
        assert_eq!((c.gross, c.base), (700_000, 700_000));
        assert_eq!((of(&c, "sss"), of(&c, "philhealth")), (35_000, 30_000));
        let none = compute(&e, &Work::default(), &rules, &Earlier::default(), &[], &[]);
        assert_eq!(
            (none.gross, none.net),
            (0, 0),
            "no classes, no contributions"
        );
    }

    #[test]
    fn night_differential() {
        let mut e = employee("monthly", 2_610_000, 5); // 2.50 a minute
        let at = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        let mut day = |from: NaiveTime, to: NaiveTime, overtime: i32, workday: bool| {
            e.shifts
                .iter_mut()
                .for_each(|s| (s.starts_at, s.ends_at) = (at(14, 0), at(23, 0)));
            e.break_starts_at = Some(at(18, 0));
            e.break_ends_at = Some(at(19, 0));
            let d = Day {
                day: if workday { "2026-11-04" } else { "2026-11-07" }
                    .parse()
                    .unwrap(),
                starts_at: workday.then(|| at(14, 0)),
                ends_at: workday.then(|| at(23, 0)),
                holiday: None,
                leave: None,
                entries: vec![crate::models::hr::TimeEntry {
                    id: 1,
                    employee_id: 1,
                    day: NaiveDate::MIN,
                    time_in: from,
                    time_out: Some(to),
                    has_in_photo: false,
                    has_out_photo: false,
                    void: false,
                    edited_by: None,
                    edited_at: None,
                    edit_reason: String::new(),
                }],
                absent: 0.0,
                incomplete: false,
                late: 0,
                undertime: 0,
                overtime,
                overtime_approved: Some(overtime),
            };
            let w = work(&e, &[d], &HashMap::new());
            (w.night, of(&run(&e, w, &[], &[]), "night"))
        };
        assert_eq!(day(at(14, 0), at(22, 0), 0, true), (0, 0));
        assert_eq!(day(at(14, 0), at(23, 0), 0, true), (60, 1_500));
        // 30 minutes of overtime more, at 10% of 125%.
        assert_eq!(day(at(14, 0), at(23, 30), 30, true), (90, 1_500 + 938));
        // Rest day, 10% of 130%. Nothing before 10 PM counts.
        assert_eq!(day(at(21, 0), at(23, 0), 120, false), (60, 1_950));
        assert_eq!(day(at(4, 0), at(7, 0), 180, false), (120, 3_900));
    }

    #[test]
    fn night_shift_past_midnight() {
        // A seven-hour day, so a minute is worth 2.50 x 8 / 7.
        let mut e = employee("monthly", 2_610_000, 5);
        let at = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        e.shifts
            .iter_mut()
            .for_each(|s| (s.starts_at, s.ends_at) = (at(22), at(6)));
        e.break_starts_at = Some(at(2));
        e.break_ends_at = Some(at(3));
        assert_eq!(shift_minutes(&e, e.shifts[0].day), Some(420));
        let d = Day {
            day: "2026-11-04".parse().unwrap(),
            starts_at: Some(at(22)),
            ends_at: Some(at(6)),
            holiday: None,
            leave: None,
            entries: vec![crate::models::hr::TimeEntry {
                id: 1,
                employee_id: 1,
                day: NaiveDate::MIN,
                time_in: at(22),
                time_out: Some(at(7)),
                has_in_photo: false,
                has_out_photo: false,
                void: false,
                edited_by: None,
                edited_at: None,
                edit_reason: String::new(),
            }],
            absent: 0.0,
            incomplete: false,
            late: 0,
            undertime: 0,
            overtime: 60,
            overtime_approved: Some(60),
        };
        let w = work(&e, &[d], &HashMap::new());
        // Seven hours of night work in the shift; the hour after 6 AM is overtime, not night.
        assert_eq!(w.night, 420);
        assert_eq!(of(&run(&e, w, &[], &[]), "night"), 12_000);
    }

    #[test]
    fn thirteenth_month_bonus_and_tax_free_allowances() {
        let mut e = employee("monthly", 3_000_000, 5);
        let (rates, brackets) = (rates(), brackets());
        let w = || Work {
            scheduled: 11.0,
            ..Work::default()
        };
        let pay = |e: &Employee, run: &Run, year: repo::Year| {
            let rules = Rules {
                rates: &rates,
                brackets: &brackets,
                second: run.starts_on.day() == 16,
                run,
            };
            let earlier = Earlier {
                year,
                ..Earlier::default()
            };
            compute(e, &w(), &rules, &earlier, &[], &[])
        };
        let paid = |basic, thirteenth, benefits| repo::Year {
            employee_id: 1,
            basic,
            thirteenth,
            benefits,
        };
        let plain = draft("2026-12-01", "2026-12-15");
        let without = pay(&e, &plain, paid(33_000_000, 0, 0));
        assert_eq!(of(&without, "thirteenth"), 0);

        // Eleven months paid, this half, and the half that has not ended: a full year.
        let mut run = draft("2026-12-01", "2026-12-15");
        run.thirteenth = true;
        let c = pay(&e, &run, paid(33_000_000, 0, 0));
        assert_eq!(of(&c, "thirteenth"), 3_000_000);
        assert_eq!(
            of(&c, "tax"),
            of(&without, "tax"),
            "under 90,000 is tax-free"
        );
        // Already paid in full, so a second run adds nothing.
        let mut last = draft("2026-12-16", "2026-12-31");
        last.thirteenth = true;
        let c = pay(&e, &last, paid(34_500_000, 3_000_000, 3_000_000));
        assert_eq!(of(&c, "thirteenth"), 0);
        // Leaving in April: a share for the months worked, without HR asking for it.
        let april = draft("2026-04-01", "2026-04-15");
        e.separated_on = Some("2026-04-15".parse().unwrap());
        let c = pay(&e, &april, paid(9_000_000, 0, 0));
        assert_eq!(of(&c, "thirteenth"), 875_000);
        e.separated_on = None;

        // Half a month as a bonus plus 1,000.00. Only what goes over 90,000.00 a year is taxed.
        run.thirteenth = false;
        run.bonus_label = "Christmas bonus".into();
        run.bonus_percent = 50.0;
        run.bonus_centavos = 100_000;
        let free = pay(&e, &run, paid(0, 0, 7_400_000));
        assert_eq!(of(&free, "bonus"), 1_600_000);
        assert_eq!(of(&free, "tax"), of(&without, "tax"));
        let over = pay(&e, &run, paid(0, 0, 7_500_000));
        assert_eq!(of(&over, "tax") - of(&without, "tax"), 15_000);

        // Rice of 3,000.00 a month: 2,500.00 is free, the rest counts with the bonuses.
        e.rice_centavos = 300_000;
        e.laundry_centavos = 30_000;
        let c = pay(&e, &plain, paid(0, 0, 0));
        assert_eq!((of(&c, "allowance"), of(&c, "bonus")), (140_000, 25_000));
        assert_eq!(of(&c, "tax"), of(&without, "tax"));
        assert_eq!(c.gross, without.gross + 165_000);
    }

    #[test]
    fn adjustments_and_loans() {
        let e = employee("monthly", 1_000_000, 5);
        let bonus = |taxable| Line {
            kind: "earning".into(),
            code: "adjustment".into(),
            amount_centavos: 1_000_000,
            taxable,
            manual: true,
            ..Line::default()
        };
        let w = || Work {
            scheduled: 11.0,
            ..Work::default()
        };
        assert_eq!(of(&run(&e, w(), &[bonus(false)], &[]), "tax"), 0);
        assert!(of(&run(&e, w(), &[bonus(true)], &[]), "tax") > 0);
        let loan = |total, each, paid| Loan {
            id: 1,
            employee_id: 1,
            full_name: String::new(),
            name: "SSS loan".into(),
            total_centavos: total,
            per_cutoff_centavos: each,
            paid_centavos: paid,
            stopped: false,
        };
        assert_eq!(
            of(&run(&e, w(), &[], &[loan(100_000, 50_000, 0)]), "loan"),
            50_000
        );
        assert_eq!(
            of(&run(&e, w(), &[], &[loan(100_000, 50_000, 80_000)]), "loan"),
            20_000
        );
        let big = run(&e, w(), &[], &[loan(9_000_000, 9_000_000, 0)]);
        assert_eq!(big.net, 0, "a loan stops at the pay that is left");
    }
}
