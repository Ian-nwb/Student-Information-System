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
    Ok(SheetView {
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
    let max = [d.ww_max, d.pt_max, d.qa_max];
    let enrolled = repo::enrolled_ids(&app.db, class.section_id).await?;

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
        let scores = [e.ww, e.pt, e.qa];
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
    tx.commit().await?;
    sheet_view(app, auth, offering_id, quarter).await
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
        json!({ "school_year": year.name, "periods": year.periods, "starts_on": year.starts_on, "ends_on": year.ends_on, "classes": classes, "advisory": advisory }),
    )
}

// Attendance

const STATUSES: [&str; 4] = ["present", "absent", "late", "excused"];

async fn section_for(app: &App, auth: &Auth, section_id: i64) -> Result<(SectionInfo, bool)> {
    let section = repo::section(&app.db, section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let adviser = section.adviser_id == Some(auth.user.id);
    if !adviser && !auth.can("attendance.view") {
        return Err(AppError::NotFound);
    }
    let can_edit = adviser || auth.can("attendance.manage");
    Ok((section, can_edit))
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
    section_id: i64,
    day: NaiveDate,
) -> Result<AttendanceDay> {
    let (section, can_edit) = section_for(app, auth, section_id).await?;
    let rows = repo::attendance(&app.db, section_id, day).await?;
    Ok(AttendanceDay {
        section,
        day,
        can_edit,
        rows,
    })
}

pub async fn save_attendance(
    app: &App,
    auth: &Auth,
    section_id: i64,
    d: dto::SaveAttendance,
) -> Result<()> {
    let (section, can_edit) = section_for(app, auth, section_id).await?;
    if !can_edit {
        return Err(AppError::Forbidden(
            "Only the adviser records this section's attendance",
        ));
    }
    if let Some(problem) = day_problem(&section, d.day) {
        return Err(bad(problem));
    }
    let enrolled = repo::enrolled_ids(&app.db, section_id).await?;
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
        repo::mark(&mut tx, m.enrollment_id, d.day, &m.status, auth.user.id).await?;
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
pub async fn import(app: &App, auth: &Auth, section_id: i64, d: dto::Import) -> Result<Imported> {
    let (section, can_edit) = section_for(app, auth, section_id).await?;
    if !can_edit {
        return Err(AppError::Forbidden(
            "Only the adviser records this section's attendance",
        ));
    }
    let roster = repo::attendance(&app.db, section_id, section.starts_on).await?;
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
        if let Some(reason) = day_problem(&section, day) {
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
        repo::mark(&mut tx, *enrollment_id, *day, status, auth.user.id).await?;
    }
    repo::save_mapping(&mut tx, "student_attendance", &d.mapping).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        auth.user.id,
        "attendance.import",
        &format!(
            "{} {}: {} rows imported, {} not",
            section.grade_level,
            section.name,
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
    let mut subjects: Vec<(i64, SubjectGrades)> = Vec::new();
    let (grades, attendance) = try_join!(
        repo::grades(&app.db, enrollment_id, section_id, statuses),
        repo::attendance_months(&app.db, enrollment_id, section_id)
    )?;
    for row in grades {
        if subjects.last().is_none_or(|(id, _)| *id != row.offering_id) {
            subjects.push((
                row.offering_id,
                SubjectGrades {
                    subject_code: row.subject_code,
                    subject_name: row.subject_name,
                    semester: row.semester,
                    quarters: [None; 4],
                    final_grade: None,
                },
            ));
        }
        if let (Some(q), Some(grade)) = (row.quarter, row.grade) {
            subjects.last_mut().unwrap().1.quarters[(q - 1) as usize] = Some(grade);
        }
    }
    let mut subjects: Vec<SubjectGrades> = subjects.into_iter().map(|(_, s)| s).collect();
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
            .filter(|s| semester.is_none() || s.semester == semester)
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
