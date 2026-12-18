//! Grades under DepEd Order 8, s. 2015, daily attendance, and the SF9 report card.

use std::collections::HashMap;

use chrono::NaiveDate;
use futures_util::try_join;
use serde_json::json;

use crate::{
    App,
    dto::academics as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{User, academics::*},
    repositories::{
        academics as repo, audit, billing as billing_repo, notifications,
        settings as settings_repo, setup as setup_repo,
    },
    services::{billing::today, checklist, email},
};

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

// Computation

/// The grading groups a subject can be in. Their weights are in `grading_weights`.
pub const GROUPS: [&str; 7] = [
    "languages",
    "math_science",
    "mapeh_tle",
    "shs_core",
    "shs_applied",
    "shs_research",
    "shs_tvl",
];

/// a / b rounded half up, for non-negative numbers.
fn div_round(a: i64, b: i64) -> i64 {
    (2 * a + b) / (2 * b)
}

/// Initial grade in hundredths. As in the DepEd class record, each percentage
/// score and weighted score is rounded to two decimals before adding up.
pub fn initial_grade(scores: [i64; 3], max: [i64; 3], weights: [i64; 3]) -> i64 {
    (0..3)
        .map(|i| div_round(div_round(scores[i] * 10_000, max[i]) * weights[i], 100))
        .sum()
}

/// The initial grade of DepEd Order 8, s. 2015 that becomes a 75.
#[cfg(test)]
const PASSING_2015: i64 = 6000;

/// An initial grade as the grade on the report card. `passing` is the initial
/// grade that becomes 75: from there up to 100.00 maps evenly to 75 to 100, and
/// below it to 60 to 74. At 60.00 this is the DepEd transmutation table of 2015,
/// with steps of 1.60 and 4.00; at 75.00 a passing grade stays as it is.
pub fn transmute(initial: i64, passing: i64) -> i16 {
    (if initial >= passing {
        75 + (initial - passing) * 25 / (10_000 - passing)
    } else {
        60 + initial * 15 / passing
    }) as i16
}

/// Final grade or general average: the mean, rounded half up to a whole number.
pub fn average(grades: &[i16]) -> i16 {
    let sum: i64 = grades.iter().map(|g| i64::from(*g)).sum();
    div_round(sum, grades.len() as i64) as i16
}

/// The grading periods of a class, in a school year that has `periods` of them:
/// four quarters, three terms or two semesters. Most classes run all year; a
/// Senior High subject can run for one semester or term.
pub fn quarters(semester: Option<i16>, periods: i16) -> Vec<i16> {
    match semester {
        Some(s) if periods == 4 => vec![s * 2 - 1, s * 2],
        Some(s) => vec![s],
        None => (1..=periods).collect(),
    }
}

/// "quarter 3", "term 3" or "semester 1".
pub fn period_name(periods: i16, n: i16) -> String {
    let word = match periods {
        4 => "quarter",
        3 => "term",
        _ => "semester",
    };
    format!("{word} {n}")
}

// Class records

async fn class_for(app: &App, auth: &Auth, offering_id: i64) -> Result<(Class, bool)> {
    let class = repo::class(&app.db, offering_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let teacher = class.teacher_id == Some(auth.user.id);
    if !teacher && !auth.can("grades.view") {
        return Err(AppError::NotFound);
    }
    Ok((class, teacher))
}

fn check_quarter(class: &Class, quarter: i16) -> Result<()> {
    if class.grade_level_id <= 0 {
        return Err(bad(
            "Nursery and Kinder progress is reported on a checklist, not in quarterly grades",
        ));
    }
    if !quarters(class.semester, class.periods).contains(&quarter) {
        return Err(bad("This class is not graded in that part of the year"));
    }
    Ok(())
}

pub async fn sheet_view(
    app: &App,
    auth: &Auth,
    offering_id: i64,
    quarter: i16,
) -> Result<SheetView> {
    let (class, teacher) = class_for(app, auth, offering_id).await?;
    check_quarter(&class, quarter)?;
    let sheet = repo::sheet(&app.db, offering_id, quarter).await?;
    let rows = repo::sheet_rows(
        &app.db,
        class.section_id,
        sheet.as_ref().map(|s| s.id),
        offering_id,
        quarter,
    )
    .await?;
    let can_edit = teacher && sheet.as_ref().is_none_or(|s| s.status == "draft");
    let activities = match &sheet {
        Some(s) => repo::activities(&app.db, s.id).await?,
        None => Vec::new(),
    };
    Ok(SheetView {
        activities,
        weights: class.weights(),
        quarters: quarters(class.semester, class.periods),
        quarter,
        sheet,
        can_edit,
        can_manage: auth.can("grades.manage"),
        rows,
        class,
    })
}

/// The subject teacher saves the highest possible scores and each learner's
/// raw totals. Grades are computed for every learner with all three scores.
pub async fn save_sheet(
    app: &App,
    auth: &Auth,
    offering_id: i64,
    quarter: i16,
    d: dto::SaveSheet,
) -> Result<SheetView> {
    let (class, teacher) = class_for(app, auth, offering_id).await?;
    if !teacher {
        return Err(AppError::Forbidden(
            "Only the subject teacher enters grades",
        ));
    }
    check_quarter(&class, quarter)?;
    let w = class.weights();
    let enrolled = repo::enrolled_ids(&app.db, class.section_id).await?;
    let (max, totals) = activity_totals(&d, &enrolled)?;

    let mut tx = app.db.begin().await?;
    if repo::lock_sheet(&mut tx, offering_id, quarter)
        .await?
        .is_some_and(|s| s.status != "draft")
    {
        return Err(bad(
            "This class record was submitted. Ask the Registrar to return it for changes.",
        ));
    }
    let sheet_id = repo::upsert_sheet(&mut tx, offering_id, quarter, max).await?;
    for e in &d.entries {
        if !enrolled.contains(&e.enrollment_id) {
            return Err(bad(
                "A learner on the list is no longer enrolled in this class. Reload the page.",
            ));
        }
        let mut scores = [e.ww, e.pt, e.qa];
        for (k, total) in &totals {
            scores[*k] = total.get(&e.enrollment_id).copied();
        }
        for (score, top) in scores.iter().zip(max) {
            if score.is_some_and(|s| s < 0 || s > top) {
                return Err(bad(
                    "A score is above the highest possible score, or below zero",
                ));
            }
        }
        let computed = match scores {
            [Some(ww), Some(pt), Some(qa)] if max.iter().all(|m| *m > 0) => {
                let ig = initial_grade([ww, pt, qa].map(i64::from), max.map(i64::from), w);
                Some((ig as i32, transmute(ig, class.passing_initial.into())))
            }
            _ => None,
        };
        repo::upsert_entry(&mut tx, sheet_id, e.enrollment_id, scores, computed).await?;
    }
    repo::replace_activities(&mut tx, sheet_id, &d.activities).await?;
    tx.commit().await?;
    sheet_view(app, auth, offering_id, quarter).await
}

/// Learner totals by component index (0 written works, 1 performance tasks).
type Totals = Vec<(usize, HashMap<i64, i32>)>;

/// The highest possible scores, with those of a component that has activities replaced by
/// their sum, and each learner's total in such a component: the sum of their scores, or
/// none until they have a score in it.
fn activity_totals(d: &dto::SaveSheet, enrolled: &[i64]) -> Result<([i32; 3], Totals)> {
    let mut max = [d.ww_max, d.pt_max, d.qa_max];
    let mut totals = Vec::new();
    if d.activities
        .iter()
        .any(|a| !["ww", "pt"].contains(&a.component.as_str()))
    {
        return Err(bad(
            "Activities are for written works and performance tasks",
        ));
    }
    for (k, component) in [(0, "ww"), (1, "pt")] {
        let activities: Vec<_> = d
            .activities
            .iter()
            .filter(|a| a.component == component)
            .collect();
        if activities.is_empty() {
            continue;
        }
        max[k] = activities.iter().map(|a| a.max_score).sum();
        if max[k] > 10_000 {
            return Err(bad(
                "The highest scores of the activities add up to more than 10000",
            ));
        }
        let mut total: HashMap<i64, i32> = HashMap::new();
        for a in &activities {
            for s in &a.scores {
                if !enrolled.contains(&s.enrollment_id) {
                    return Err(bad(
                        "A learner on the list is no longer enrolled in this class. Reload the page.",
                    ));
                }
                if s.score < 0 || s.score > a.max_score {
                    return Err(bad(format!(
                        "A score in {} is above its highest score of {}, or below zero",
                        a.title.trim(),
                        a.max_score
                    )));
                }
                *total.entry(s.enrollment_id).or_default() += s.score;
            }
        }
        totals.push((k, total));
    }
    Ok((max, totals))
}

fn label(class: &Class, quarter: i16) -> String {
    format!(
        "{} {} {}, {}",
        class.grade_level,
        class.section,
        class.subject_code,
        period_name(class.periods, quarter)
    )
}

pub async fn submit(app: &App, auth: &Auth, offering_id: i64, quarter: i16) -> Result<()> {
    let view = sheet_view(app, auth, offering_id, quarter).await?;
    if view.class.teacher_id != Some(auth.user.id) {
        return Err(AppError::Forbidden(
            "Only the subject teacher submits grades",
        ));
    }
    let sheet = view
        .sheet
        .as_ref()
        .ok_or_else(|| bad("Enter the grades first"))?;
    if sheet.status != "draft" {
        return Err(bad("This class record was already submitted"));
    }
    if [sheet.ww_max, sheet.pt_max, sheet.qa_max].contains(&0) {
        return Err(bad("Enter the highest possible score for each component"));
    }
    if view.rows.is_empty() {
        return Err(bad("No learners are enrolled in this class yet"));
    }
    let missing = view
        .rows
        .iter()
        .filter(|r| r.grade.is_none() && r.carried_grade.is_none())
        .count();
    if missing > 0 {
        return Err(bad(format!(
            "{missing} learner{} still {} no grade",
            if missing == 1 { "" } else { "s" },
            if missing == 1 { "has" } else { "have" }
        )));
    }
    repo::set_status(&app.db, sheet.id, &["draft"], "submitted", auth.user.id, "").await?;
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.submit",
        &label(&view.class, quarter),
    )
    .await?;
    Ok(())
}

pub async fn lock(app: &App, auth: &Auth, offering_id: i64, quarter: i16) -> Result<()> {
    let view = sheet_view(app, auth, offering_id, quarter).await?;
    let sheet = view.sheet.as_ref().ok_or(AppError::NotFound)?;
    if !repo::set_status(
        &app.db,
        sheet.id,
        &["submitted"],
        "locked",
        auth.user.id,
        "",
    )
    .await?
    {
        return Err(bad("Only a submitted class record can be locked"));
    }
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.lock",
        &label(&view.class, quarter),
    )
    .await?;
    Ok(())
}

/// Sends a class record back to the teacher for changes. After release this
/// also hides the quarter from families until it is released again.
pub async fn return_sheet(
    app: &App,
    auth: &Auth,
    offering_id: i64,
    quarter: i16,
    reason: &str,
) -> Result<()> {
    let view = sheet_view(app, auth, offering_id, quarter).await?;
    let sheet = view.sheet.as_ref().ok_or(AppError::NotFound)?;
    let reason = reason.trim();
    if !repo::set_status(
        &app.db,
        sheet.id,
        &["submitted", "locked", "released"],
        "draft",
        auth.user.id,
        reason,
    )
    .await?
    {
        return Err(bad("This class record is already with the teacher"));
    }
    let what = label(&view.class, quarter);
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.return",
        &format!("{what} (was {}): {reason}", sheet.status),
    )
    .await?;
    if let Some(teacher) = view.class.teacher_id {
        let text = format!("The Registrar returned {what} for changes: {reason}");
        notifications::insert(&app.db, teacher, "Class record returned", &text).await?;
    }
    Ok(())
}

/// Emails to the family of a learner that a report card has something new.
pub async fn report_card_mail(
    app: &App,
    enrollment_id: i64,
    subject: &str,
    text: &str,
) -> Result<Vec<email::Mail>> {
    if !email::enabled(app) && !cfg!(test) {
        return Ok(Vec::new());
    }
    let school = settings_repo::get(&app.db).await?.school_name;
    let body = format!(
        "{text}\n\nSign in to see the report card:\n{}/report-cards/{enrollment_id}\n\n{school}\n",
        app.config.app_url
    );
    Ok(billing_repo::family_emails(&app.db, enrollment_id)
        .await?
        .into_iter()
        .map(|to| email::Mail {
            to,
            subject: subject.to_owned(),
            body: body.clone(),
        })
        .collect())
}

/// Releases every locked class record of a quarter to students and parents. Returns the
/// number of class records and the emails to the families.
pub async fn release(app: &App, auth: &Auth, d: dto::Release) -> Result<(u64, Vec<email::Mail>)> {
    let year = setup_repo::school_year(&app.db, d.school_year_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !(1..=year.periods).contains(&d.quarter) {
        return Err(bad("The school year does not have that grading period"));
    }
    let period = period_name(year.periods, d.quarter);
    let (count, enrollments) =
        repo::release(&app.db, d.school_year_id, d.quarter, auth.user.id).await?;
    if count == 0 {
        return Err(bad(format!(
            "There are no locked class records for {period}"
        )));
    }
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.release",
        &format!("{} {period}: {count} class records", year.name),
    )
    .await?;
    let mut mails = Vec::new();
    for enrollment_id in enrollments {
        let Some(learner) = repo::learner(&app.db, enrollment_id).await? else {
            continue;
        };
        let text = format!(
            "The {period} grades of {} are on the report card.",
            learner.name
        );
        for user in billing_repo::family_user_ids(&app.db, enrollment_id).await? {
            notifications::insert(&app.db, user, "Grades released", &text).await?;
        }
        mails.extend(report_card_mail(app, enrollment_id, "Grades released", &text).await?);
    }
    Ok((count, mails))
}

pub async fn sheets(app: &App, f: dto::SheetFilter) -> Result<Vec<SheetSummary>> {
    Ok(repo::sheets(
        &app.db,
        f.school_year_id,
        f.quarter,
        f.status.as_deref().unwrap_or(""),
    )
    .await?)
}

/// The teacher's classes and advisory sections in the current school year.
pub async fn my_classes(app: &App, user: &User) -> Result<serde_json::Value> {
    let Some(year) = setup_repo::current_school_year(&app.db).await? else {
        return Ok(json!({ "school_year": null, "classes": [], "advisory": [] }));
    };
    let classes: Vec<MyClass> = repo::my_classes(&app.db, user.id, year.id)
        .await?
        .into_iter()
        .map(|r| {
            let started: HashMap<i16, String> = r.quarters.into_iter().zip(r.statuses).collect();
            MyClass {
                sheets: quarters(r.semester, year.periods)
                    .into_iter()
                    .map(|q| {
                        (
                            q,
                            started
                                .get(&q)
                                .cloned()
                                .unwrap_or_else(|| "not_started".into()),
                        )
                    })
                    .collect(),
                offering_id: r.offering_id,
                subject_code: r.subject_code,
                subject_name: r.subject_name,
                section_id: r.section_id,
                section: r.section,
                grade_level_id: r.grade_level_id,
                grade_level: r.grade_level,
                semester: r.semester,
                students: r.students,
            }
        })
        .collect();
    let advisory = repo::advisory(&app.db, user.id, year.id).await?;
    Ok(
        json!({ "school_year": year.name, "periods": year.periods, "starts_on": year.starts_on, "ends_on": year.ends_on, "period_starts": year.period_starts, "classes": classes, "advisory": advisory }),
    )
}

// Attendance

const STATUSES: [&str; 4] = ["present", "absent", "late", "excused"];

/// Whose attendance: the adviser's daily record of a section, or one class of a subject teacher.
#[derive(Clone, Copy)]
pub enum Roll {
    Section(i64),
    Class(i64),
}

struct RollAccess {
    section: SectionInfo,
    class: Option<Class>,
    can_edit: bool,
}

impl RollAccess {
    fn offering_id(&self) -> Option<i64> {
        self.class.as_ref().map(|c| c.offering_id)
    }

    fn check_edit(&self) -> Result<()> {
        if self.can_edit {
            return Ok(());
        }
        Err(AppError::Forbidden(if self.class.is_some() {
            "Only the subject teacher records this class's attendance"
        } else {
            "Only the adviser records this section's attendance"
        }))
    }
}

/// The adviser records the daily attendance and sees that of every class in the section.
/// Subject teachers record and see only their own classes.
async fn roll_for(app: &App, auth: &Auth, roll: Roll) -> Result<RollAccess> {
    let (section_id, class) = match roll {
        Roll::Section(id) => (id, None),
        Roll::Class(id) => {
            let class = repo::class(&app.db, id).await?.ok_or(AppError::NotFound)?;
            (class.section_id, Some(class))
        }
    };
    let section = repo::section(&app.db, section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let adviser = section.adviser_id == Some(auth.user.id);
    let keeper = match &class {
        Some(class) => class.teacher_id == Some(auth.user.id),
        None => adviser,
    };
    if !keeper && !adviser && !auth.can("attendance.view") {
        return Err(AppError::NotFound);
    }
    Ok(RollAccess {
        section,
        class,
        can_edit: keeper || auth.can("attendance.manage"),
    })
}

fn day_problem(section: &SectionInfo, day: NaiveDate) -> Option<&'static str> {
    if day > today() {
        Some("Attendance cannot be recorded for a future date")
    } else if day < section.starts_on || day > section.ends_on {
        Some("That date is outside the school year")
    } else {
        None
    }
}

pub async fn attendance_day(
    app: &App,
    auth: &Auth,
    roll: Roll,
    day: NaiveDate,
) -> Result<AttendanceDay> {
    let access = roll_for(app, auth, roll).await?;
    let section_id = access.section.id;
    let rows = repo::attendance(&app.db, section_id, access.offering_id(), day).await?;
    let class_marks = if access.class.is_none() {
        repo::class_marks(&app.db, section_id, day).await?
    } else {
        Vec::new()
    };
    let (subject, teacher) = match access.class {
        Some(c) => (Some(c.subject_name), c.teacher),
        None => (None, None),
    };
    Ok(AttendanceDay {
        section: access.section,
        subject,
        teacher,
        day,
        can_edit: access.can_edit,
        rows,
        class_marks,
    })
}

pub async fn save_attendance(
    app: &App,
    auth: &Auth,
    roll: Roll,
    d: dto::SaveAttendance,
) -> Result<()> {
    let access = roll_for(app, auth, roll).await?;
    access.check_edit()?;
    if let Some(problem) = day_problem(&access.section, d.day) {
        return Err(bad(problem));
    }
    let enrolled = repo::enrolled_ids(&app.db, access.section.id).await?;
    let offering_id = access.offering_id();
    let mut tx = app.db.begin().await?;
    for m in &d.entries {
        if !STATUSES.contains(&m.status.as_str()) {
            return Err(bad("Choose present, absent, late or excused"));
        }
        if !enrolled.contains(&m.enrollment_id) {
            return Err(bad(
                "A learner on the list is no longer enrolled in this section. Reload the page.",
            ));
        }
        repo::mark(
            &mut tx,
            offering_id,
            m.enrollment_id,
            d.day,
            &m.status,
            auth.user.id,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Accepts 2026-12-11, 12/11/2026 or 12/11/2026 07:31, as attendance devices export them.
pub fn parse_day(value: &str) -> Option<NaiveDate> {
    let date = value.trim().split([' ', 'T']).next()?;
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(date, "%m/%d/%Y"))
        .ok()
}

pub fn parse_status(value: &str) -> Option<&'static str> {
    Some(match value.trim().to_lowercase().as_str() {
        "p" | "present" => "present",
        "a" | "absent" => "absent",
        "l" | "t" | "late" | "tardy" => "late",
        "e" | "excused" => "excused",
        _ => return None,
    })
}

/// Imports rows from a CSV the browser has read. Rows that do not match an
/// enrolled learner, or have a bad date or status, are reported, not dropped silently.
pub async fn import(app: &App, auth: &Auth, roll: Roll, d: dto::Import) -> Result<Imported> {
    let access = roll_for(app, auth, roll).await?;
    access.check_edit()?;
    let offering_id = access.offering_id();
    let section = &access.section;
    let roster = repo::attendance(&app.db, section.id, offering_id, section.starts_on).await?;
    let mut by_key = HashMap::new();
    for r in &roster {
        for key in [&r.student_number, &r.lrn].into_iter().flatten() {
            by_key.insert(key.as_str(), r.enrollment_id);
        }
    }
    let mut problems = Vec::new();
    let mut marks = Vec::new();
    for row in &d.rows {
        let mut problem = |value: &str, reason: &str| {
            problems.push(ImportProblem {
                line: row.line,
                value: value.into(),
                reason: reason.into(),
            })
        };
        let Some(enrollment_id) = by_key.get(row.student.trim()) else {
            problem(
                &row.student,
                "No enrolled learner in this section has that student number or LRN",
            );
            continue;
        };
        let Some(day) = parse_day(&row.date) else {
            problem(&row.date, "Use a date such as 2026-12-11 or 12/11/2026");
            continue;
        };
        if let Some(reason) = day_problem(section, day) {
            problem(&row.date, reason);
            continue;
        }
        let Some(status) = parse_status(&row.status) else {
            problem(
                &row.status,
                "Use P, A, L or E, or present, absent, late or excused",
            );
            continue;
        };
        marks.push((*enrollment_id, day, status));
    }
    let mut tx = app.db.begin().await?;
    for (enrollment_id, day, status) in &marks {
        repo::mark(
            &mut tx,
            offering_id,
            *enrollment_id,
            *day,
            status,
            auth.user.id,
        )
        .await?;
    }
    repo::save_mapping(&mut tx, "student_attendance", &d.mapping).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        auth.user.id,
        "attendance.import",
        &format!(
            "{} {}{}: {} rows imported, {} not",
            section.grade_level,
            section.name,
            access
                .class
                .as_ref()
                .map(|c| format!(", {}", c.subject_name))
                .unwrap_or_default(),
            marks.len(),
            problems.len()
        ),
    )
    .await?;
    Ok(Imported {
        imported: marks.len(),
        problems,
    })
}

pub async fn mapping(app: &App) -> Result<Option<serde_json::Value>> {
    Ok(repo::mapping(&app.db, "student_attendance").await?)
}

// Report card

/// One class of the report card, before parts are put under their subject.
pub struct Graded {
    pub subject_id: i64,
    /// The subject this is a part of: id, code and name.
    pub whole: Option<(i64, String, String)>,
    pub grades: SubjectGrades,
}

/// Puts each part (Music, Arts, PE, Health) right under its subject (MAPEH), adding the
/// subject when the section has no class of its own for it. The subject's grade for a
/// period is the average of its parts, once every part has one.
pub fn with_parts(classes: Vec<Graded>) -> Vec<SubjectGrades> {
    /// A subject and semester that has parts.
    type Whole = Option<(i64, Option<i16>)>;
    // A subject with its parts, or a class on its own.
    let mut out: Vec<(Whole, SubjectGrades, Vec<SubjectGrades>)> = Vec::new();
    let wholes: Vec<(i64, Option<i16>)> = classes
        .iter()
        .filter_map(|c| c.whole.as_ref().map(|w| (w.0, c.grades.semester)))
        .collect();
    for c in classes {
        let semester = c.grades.semester;
        if let Some((id, code, name)) = c.whole {
            let key = Some((id, semester));
            let mut part = c.grades;
            part.part = true;
            match out.iter_mut().find(|(k, ..)| *k == key) {
                Some((_, _, parts)) => parts.push(part),
                None => out.push((
                    key,
                    SubjectGrades {
                        subject_code: code,
                        subject_name: name,
                        semester,
                        quarters: [None; 4],
                        final_grade: None,
                        part: false,
                    },
                    vec![part],
                )),
            }
        } else if wholes.contains(&(c.subject_id, semester)) {
            let key = Some((c.subject_id, semester));
            match out.iter_mut().find(|(k, ..)| *k == key) {
                // Listed first by a part: keep the place, take the subject's own details.
                Some((_, whole, _)) => {
                    whole.subject_code = c.grades.subject_code;
                    whole.subject_name = c.grades.subject_name;
                }
                None => out.push((key, c.grades, Vec::new())),
            }
        } else {
            out.push((None, c.grades, Vec::new()));
        }
    }
    let mut list = Vec::new();
    for (key, mut whole, parts) in out {
        if key.is_some() {
            for q in 0..4 {
                let given: Option<Vec<i16>> = parts.iter().map(|p| p.quarters[q]).collect();
                whole.quarters[q] = given.map(|g| average(&g));
            }
        }
        list.push(whole);
        list.extend(parts);
    }
    list
}

pub async fn report_card(app: &App, auth: &Auth, enrollment_id: i64) -> Result<ReportCard> {
    let learner = repo::learner(&app.db, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let staff = auth.can("grades.view") || learner.adviser_id == Some(auth.user.id);
    if !staff && !billing_repo::is_family(&app.db, auth.user.id, enrollment_id).await? {
        return Err(AppError::NotFound);
    }
    let Some(section_id) = learner.section_id else {
        return Err(bad(
            "There is no report card: the learner was not placed in a section",
        ));
    };
    let statuses: &[&str] = if staff {
        &["locked", "released"]
    } else {
        &["released"]
    };
    let mut subjects: Vec<(i64, Graded)> = Vec::new();
    let (grades, attendance) = try_join!(
        repo::grades(&app.db, enrollment_id, section_id, statuses),
        repo::attendance_months(&app.db, enrollment_id, section_id)
    )?;
    for row in grades {
        if subjects.last().is_none_or(|(id, _)| *id != row.offering_id) {
            let whole = match (row.whole_id, row.whole_code, row.whole_name) {
                (Some(id), Some(code), Some(name)) => Some((id, code, name)),
                _ => None,
            };
            subjects.push((
                row.offering_id,
                Graded {
                    subject_id: row.subject_id,
                    whole,
                    grades: SubjectGrades {
                        subject_code: row.subject_code,
                        subject_name: row.subject_name,
                        semester: row.semester,
                        quarters: [None; 4],
                        final_grade: None,
                        part: false,
                    },
                },
            ));
        }
        if let (Some(q), Some(grade)) = (row.quarter, row.grade) {
            subjects.last_mut().unwrap().1.grades.quarters[(q - 1) as usize] = Some(grade);
        }
    }
    let mut subjects = with_parts(subjects.into_iter().map(|(_, s)| s).collect());
    for s in &mut subjects {
        let graded: Option<Vec<i16>> = quarters(s.semester, learner.periods)
            .iter()
            .map(|q| s.quarters[(q - 1) as usize])
            .collect();
        s.final_grade = graded.map(|g| average(&g));
    }
    let general = |semester: Option<i16>| {
        let finals: Option<Vec<i16>> = subjects
            .iter()
            .filter(|s| !s.part && (semester.is_none() || s.semester == semester))
            .map(|s| s.final_grade)
            .collect();
        (
            semester,
            finals.filter(|f| !f.is_empty()).map(|f| average(&f)),
        )
    };
    let general_averages = if learner.grade_level_id >= 11 && learner.periods == 4 {
        vec![general(Some(1)), general(Some(2))]
    } else {
        vec![general(None)]
    };
    let checklist = match learner.grade_level_id {
        grade @ ..=0 => Some(checklist::card(app, enrollment_id, section_id, grade, staff).await?),
        _ => None,
    };
    Ok(ReportCard {
        learner,
        checklist,
        subjects,
        general_averages,
        attendance,
        released_only: !staff,
    })
}

/// Everything the Registrar prints Form 137 and the certificates from.
pub async fn records(app: &App, auth: &Auth, student_id: i64) -> Result<Records> {
    let student = repo::record_student(&app.db, student_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let (school, enrollments) = try_join!(
        settings_repo::records(&app.db),
        repo::record_enrollments(&app.db, student_id)
    )?;
    // Together, because a student can have thirteen years and the database may be far away.
    let years = futures_util::future::try_join_all(
        enrollments.into_iter().map(|id| report_card(app, auth, id)),
    )
    .await?;
    Ok(Records {
        student,
        school,
        years,
        prior: crate::repositories::prior::list(&app.db, student_id).await?,
    })
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn grading_periods() {
        assert_eq!(quarters(None, 4), [1, 2, 3, 4]);
        assert_eq!(quarters(None, 3), [1, 2, 3]);
        assert_eq!(quarters(None, 2), [1, 2]);
        // A semester is two quarters; a term or a graded semester is one period.
        assert_eq!(quarters(Some(1), 4), [1, 2]);
        assert_eq!(quarters(Some(2), 4), [3, 4]);
        assert_eq!(quarters(Some(3), 3), [3]);
        assert_eq!(quarters(Some(2), 2), [2]);
        assert_eq!(period_name(3, 2), "term 2");
    }

    #[test]
    fn transmutation_table() {
        for (initial, grade) in [
            (10_000, 100),
            (9_840, 99),
            (9_839, 98),
            (8_300, 89),
            (7_600, 85),
            (6_160, 76),
            (6_159, 75),
            (6_000, 75),
            (5_999, 74),
            (4_000, 70),
            (399, 60),
            (0, 60),
        ] {
            assert_eq!(
                transmute(initial, PASSING_2015),
                grade,
                "initial grade {initial}"
            );
        }
    }

    #[test]
    fn deped_computation() {
        // Filipino: 18/20 written, 40/50 performance, 40/50 assessment: 27 + 40 + 16 = 83.00.
        let ig = initial_grade([18, 40, 40], [20, 50, 50], [30, 50, 20]);
        assert_eq!((ig, transmute(ig, PASSING_2015)), (8_300, 89));
        // Rounded per component: 2/3 is 66.67%, times 40% is 26.67.
        let ig = initial_grade([2, 3, 30], [3, 3, 40], [40, 40, 20]);
        assert_eq!(ig, 2_667 + 4_000 + 1_500);
        assert_eq!(
            initial_grade([20, 50, 50], [20, 50, 50], [25, 45, 30]),
            10_000
        );
        // Another passing mark moves the 75, and 100 stays 100.
        for (initial, passing, grade) in [
            (7_000, 7_000, 75),
            (6_999, 7_000, 74),
            (8_200, 7_500, 82),
            (10_000, 7_500, 100),
        ] {
            assert_eq!(transmute(initial, passing), grade);
        }
    }

    #[test]
    fn mapeh_is_the_average_of_its_parts() {
        let class = |id: i64, whole: Option<i64>, code: &str, quarters: [Option<i16>; 4]| Graded {
            subject_id: id,
            whole: whole.map(|w| (w, "MAPEH".to_string(), "MAPEH".to_string())),
            grades: SubjectGrades {
                subject_code: code.into(),
                subject_name: code.into(),
                semester: None,
                quarters,
                final_grade: None,
                part: false,
            },
        };
        let card = with_parts(vec![
            class(1, None, "FIL", [Some(90), None, None, None]),
            class(2, Some(9), "MUS", [Some(88), Some(90), None, None]),
            class(3, Some(9), "ARTS", [Some(91), Some(85), None, None]),
            class(4, None, "MATH", [Some(80), None, None, None]),
            class(5, Some(9), "PE", [Some(92), None, None, None]),
            class(6, Some(9), "HEALTH", [Some(89), Some(87), None, None]),
        ]);
        let rows: Vec<(&str, bool, [Option<i16>; 4])> = card
            .iter()
            .map(|s| (s.subject_code.as_str(), s.part, s.quarters))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("FIL", false, [Some(90), None, None, None]),
                // (88 + 91 + 92 + 89) / 4 = 90; quarter 2 waits for PE.
                ("MAPEH", false, [Some(90), None, None, None]),
                ("MUS", true, [Some(88), Some(90), None, None]),
                ("ARTS", true, [Some(91), Some(85), None, None]),
                ("PE", true, [Some(92), None, None, None]),
                ("HEALTH", true, [Some(89), Some(87), None, None]),
                ("MATH", false, [Some(80), None, None, None]),
            ]
        );
        // A section that also has a MAPEH class keeps it in its place, graded by the parts.
        let card = with_parts(vec![
            class(9, None, "MAPEH 7", [Some(75), None, None, None]),
            class(2, Some(9), "MUS", [Some(80), None, None, None]),
            class(3, Some(9), "ARTS", [Some(81), None, None, None]),
        ]);
        assert_eq!(card.len(), 3);
        assert_eq!(
            (card[0].subject_code.as_str(), card[0].quarters[0]),
            ("MAPEH 7", Some(81))
        );
    }

    #[test]
    fn averages_round_half_up() {
        assert_eq!(average(&[89, 90]), 90);
        assert_eq!(average(&[88, 89, 90, 90]), 89);
        assert_eq!(average(&[74, 75]), 75);
    }

    #[test]
    fn imports_read_common_formats() {
        assert_eq!(
            parse_day("2026-12-11"),
            NaiveDate::from_ymd_opt(2026, 12, 11)
        );
        assert_eq!(
            parse_day("12/11/2026 07:31"),
            NaiveDate::from_ymd_opt(2026, 12, 11)
        );
        assert_eq!(parse_day("1/5/2027"), NaiveDate::from_ymd_opt(2027, 1, 5));
        assert_eq!(parse_day("11-12-2026"), None);
        assert_eq!(parse_status(" Tardy "), Some("late"));
        assert_eq!(parse_status("x"), None);
    }
}
