use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate, Utc};
use futures_util::try_join;
use serde::Serialize;

use crate::{
    App,
    dto::enrollment as dto,
    error::{AppError, Result},
    models::{
        User,
        enrollment::{ApplicantView, Application, MyStudent, NextEnrollment, Period},
    },
    repositories::{
        audit, billing,
        enrollment::{self as repo, NewEnrollment, NewStudent},
        notifications, setup as levels_repo, users,
    },
    services::{
        auth, billing as bills, email,
        setup::{self, STRANDS},
        storage, users as accounts,
    },
};

pub const DOCUMENTS: [&str; 4] = ["birth_certificate", "report_card", "good_moral", "photo"];
const UPLOAD_DAYS: i64 = 7;

fn bad(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

fn document_label(kind: &str) -> &'static str {
    match kind {
        "birth_certificate" => "PSA birth certificate",
        "report_card" => "Previous report card (SF9)",
        "good_moral" => "Good moral certificate",
        _ => "2x2 photo",
    }
}

/// Documents asked of a new applicant. Nursery and Kinder have no previous school records.
fn documents_for(grade_level_id: i32) -> Vec<&'static str> {
    DOCUMENTS
        .into_iter()
        .filter(|k| grade_level_id > 0 || matches!(*k, "birth_certificate" | "photo"))
        .collect()
}

fn check_strand(grade_level_id: i32, strand: Option<&str>) -> Result<()> {
    match (strand, grade_level_id >= 11) {
        (None, true) => Err(bad("Choose a strand for Senior High")),
        (Some(_), false) => Err(bad("Only Senior High has strands")),
        (Some(s), true) if !STRANDS.contains(&s) => Err(bad("Unknown strand")),
        _ => Ok(()),
    }
}

/// Philippine mobile number in 09XXXXXXXXX form, or None if it is not one.
pub fn normalize_phone(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
        .collect();
    let local = digits
        .strip_prefix("+63")
        .map(|rest| format!("0{rest}"))
        .unwrap_or(digits);
    (local.len() == 11 && local.starts_with("09") && local.chars().all(|c| c.is_ascii_digit()))
        .then_some(local)
}

fn blank_to_none(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// `on` is the day the age is checked against.
fn check_student(sex: &str, lrn: Option<&str>, birthdate: NaiveDate, on: NaiveDate) -> Result<()> {
    if !["male", "female"].contains(&sex) {
        return Err(bad("Choose the student's sex"));
    }
    if lrn.is_some_and(|l| l.len() != 12 || !l.chars().all(|c| c.is_ascii_digit())) {
        return Err(bad("The LRN has 12 digits"));
    }
    if !(3..=25).contains(&on.years_since(birthdate).unwrap_or(0)) {
        return Err(bad("Check the birthdate"));
    }
    Ok(())
}

/// Whether the section takes this student.
fn check_section(a: &repo::Locked, section: &repo::LockedSection) -> Result<()> {
    if section.school_year_id != a.school_year_id
        || section.grade_level_id != a.grade_level_id
        || section.strand != a.strand
    {
        return Err(bad(
            "That section is for a different school year, grade level or strand",
        ));
    }
    if section.filled >= i64::from(section.capacity) {
        return Err(bad("That section is full"));
    }
    Ok(())
}

// Enrollment periods

pub async fn set_period(
    app: &App,
    actor: &User,
    school_year_id: i64,
    p: dto::Period,
) -> Result<()> {
    if !["onsite", "online", "both"].contains(&p.document_mode.as_str()) {
        return Err(bad("Choose how documents are submitted"));
    }
    match (p.opens_on, p.closes_on) {
        (Some(open), Some(close)) if close < open => {
            return Err(bad("The closing date must be on or after the opening date"));
        }
        (Some(_), None) | (None, Some(_)) => {
            return Err(bad("Set both the opening and closing dates, or neither"));
        }
        _ => {}
    }
    if repo::set_period(
        &app.db,
        school_year_id,
        p.opens_on,
        p.closes_on,
        &p.document_mode,
    )
    .await?
        == 0
    {
        return Err(AppError::NotFound);
    }
    let detail = format!(
        "{school_year_id}: {:?} to {:?}, documents {}",
        p.opens_on, p.closes_on, p.document_mode
    );
    audit::insert(&app.db, actor.id, "enrollment.period", &detail).await?;
    Ok(())
}

async fn open_period(app: &App) -> Result<Period> {
    repo::open_period(&app.db)
        .await?
        .ok_or_else(|| bad("Enrollment is closed right now"))
}

// Public application

#[derive(Serialize)]
pub struct Applied {
    pub reference: String,
    pub document_mode: String,
    /// For uploading documents; absent when documents are brought onsite.
    pub upload_token: Option<String>,
}

pub fn reference(id: i64) -> String {
    format!("APP-{id:06}")
}

pub async fn apply(app: &App, a: dto::Apply) -> Result<Applied> {
    let period = open_period(app).await?;
    if !a.consent {
        return Err(bad(
            "The parent or guardian must agree to the data privacy notice",
        ));
    }
    if !["new", "transferee"].contains(&a.kind.as_str()) {
        return Err(bad("Choose new student or transferee"));
    }
    if a.kind == "transferee" && a.previous_school.trim().is_empty() {
        return Err(bad("Enter the previous school"));
    }
    let lrn = blank_to_none(&a.lrn);
    check_student(&a.sex, lrn, a.birthdate, Utc::now().date_naive())?;
    let strand = blank_to_none(&a.strand);
    check_strand(a.grade_level_id, strand)?;
    let grade = setup::offered(app, a.grade_level_id).await?;
    setup::offers_strand(app, strand).await?;
    let phone = normalize_phone(&a.guardian_phone)
        .ok_or_else(|| bad("Enter a mobile number such as 0917 123 4567"))?;
    let guardian_email = a.guardian_email.trim().to_lowercase();
    let student_email = blank_to_none(&a.student_email).map(str::to_lowercase);

    let mut tx = app.db.begin().await?;
    let student_id = repo::insert_student(
        &mut tx,
        &NewStudent {
            lrn,
            last_name: a.last_name.trim(),
            first_name: a.first_name.trim(),
            middle_name: a.middle_name.trim(),
            suffix: a.suffix.trim(),
            sex: &a.sex,
            birthdate: a.birthdate,
            address: a.address.trim(),
            email: student_email.as_deref(),
        },
    )
    .await?;
    let id = repo::insert_enrollment(
        &mut tx,
        &NewEnrollment {
            school_year_id: period.id,
            student_id,
            grade_level_id: a.grade_level_id,
            strand,
            kind: &a.kind,
            previous_school: a.previous_school.trim(),
            guardian_name: a.guardian_name.trim(),
            guardian_relationship: a.guardian_relationship.trim(),
            guardian_email: &guardian_email,
            guardian_phone: &phone,
        },
    )
    .await?;
    let kinds = documents_for(a.grade_level_id);
    repo::insert_documents(&mut tx, id, &kinds, period.document_mode == "onsite").await?;
    let token = (period.document_mode != "onsite").then(|| hex::encode(rand::random::<[u8; 32]>()));
    if let Some(token) = &token {
        repo::set_upload_token(
            &mut tx,
            id,
            &auth::token_hash(token),
            Utc::now() + Duration::days(UPLOAD_DAYS),
        )
        .await?;
    }
    tx.commit().await?;

    let reference = reference(id);
    let checklist: Vec<_> = kinds
        .iter()
        .map(|k| format!("- {}", document_label(k)))
        .collect();
    let next = match &token {
        Some(t) => format!(
            "Upload the documents here within {UPLOAD_DAYS} days. You can also replace an upload there:\n{}/apply/documents#{t}\n\n{}",
            app.config.app_url,
            checklist.join("\n")
        ),
        None => format!(
            "Bring these documents to the Registrar's office:\n{}",
            checklist.join("\n")
        ),
    };
    let body = format!(
        "Hello {},\n\nWe received the enrollment application of {} {} for {} {}. Reference number: {reference}.\n\n{next}\n\n\
         We will email you once the Registrar has reviewed it.\n",
        a.guardian_name.trim(),
        a.first_name.trim(),
        a.last_name.trim(),
        period.name,
        grade.name,
    );
    email::send(
        app,
        &guardian_email,
        &format!("Enrollment application {reference}"),
        body,
    )
    .await;
    Ok(Applied {
        reference,
        document_mode: period.document_mode,
        upload_token: token,
    })
}

pub async fn applicant_view(app: &App, token: &str) -> Result<ApplicantView> {
    let mut view = repo::by_upload_token(&app.db, &auth::token_hash(token))
        .await?
        .ok_or(AppError::Unauthorized(
            "This link has expired. Contact the Registrar.",
        ))?;
    view.documents = repo::documents(&app.db, view.id).await?;
    Ok(view)
}

/// Uploads are accepted until the Registrar has decided on the application.
async fn editable(app: &App, token: &str, kind: &str) -> Result<ApplicantView> {
    let view = applicant_view(app, token).await?;
    if !["submitted", "under_review"].contains(&view.status.as_str()) {
        return Err(bad("This application can no longer be changed"));
    }
    if !view.documents.iter().any(|d| d.kind == kind) {
        return Err(AppError::NotFound);
    }
    Ok(view)
}

pub async fn upload_document(app: &App, token: &str, kind: &str, bytes: Vec<u8>) -> Result<()> {
    let view = editable(app, token, kind).await?;
    if view.document_mode == "onsite" {
        return Err(bad(
            "Documents for this school year are submitted at the Registrar's office",
        ));
    }
    if view
        .documents
        .iter()
        .any(|d| d.kind == kind && d.completed_at.is_some())
    {
        return Err(bad("The Registrar has already accepted this document"));
    }
    let allowed: &[&str] = if kind == "photo" {
        &["image/jpeg", "image/png"]
    } else {
        &["application/pdf", "image/jpeg", "image/png"]
    };
    let file_id = storage::put(app, bytes, allowed).await?;
    repo::set_document_file(&app.db, view.id, kind, file_id).await?;
    Ok(())
}

pub async fn bring_onsite(app: &App, token: &str, kind: &str) -> Result<()> {
    let view = editable(app, token, kind).await?;
    if view.document_mode != "both" {
        return Err(bad("Documents for this school year must be uploaded"));
    }
    repo::set_bring_onsite(&app.db, view.id, kind).await?;
    Ok(())
}

// Registrar

pub async fn application(app: &App, id: i64) -> Result<Application> {
    let (a, documents) = try_join!(repo::application(&app.db, id), repo::documents(&app.db, id))?;
    let mut a = a.ok_or(AppError::NotFound)?;
    a.documents = documents;
    a.possible_duplicates = repo::duplicates(&app.db, a.student_id).await?;
    Ok(a)
}

pub async fn start_review(app: &App, actor: &User, id: i64) -> Result<()> {
    let mut conn = app.db.acquire().await?;
    if repo::decide(
        &mut conn,
        id,
        &["submitted"],
        "under_review",
        Some(actor.id),
        "",
    )
    .await?
        == 0
    {
        return Err(bad(
            "Only a newly submitted application can be put under review",
        ));
    }
    audit::insert(&app.db, actor.id, "enrollment.review", &reference(id)).await?;
    Ok(())
}

pub async fn reject(app: &App, actor: &User, id: i64, reason: &str) -> Result<()> {
    let reason = reason.trim();
    let mut conn = app.db.acquire().await?;
    if repo::decide(
        &mut conn,
        id,
        &["submitted", "under_review"],
        "rejected",
        Some(actor.id),
        reason,
    )
    .await?
        == 0
    {
        return Err(bad(
            "Only an application that is not yet registered can be rejected",
        ));
    }
    drop(conn);
    let a = repo::application(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    audit::insert(
        &app.db,
        actor.id,
        "enrollment.reject",
        &format!("{} {reason}", reference(id)),
    )
    .await?;
    let body = format!(
        "Hello {},\n\nThe enrollment application of {} {} ({}) was not accepted.\n\nReason: {reason}\n\n\
         Contact the Registrar's office if you have questions.\n",
        a.guardian_name,
        a.first_name,
        a.last_name,
        reference(id)
    );
    email::send(
        app,
        &a.guardian_email,
        &format!("Enrollment application {}", reference(id)),
        body,
    )
    .await;
    Ok(())
}

pub async fn complete_document(
    app: &App,
    actor: &User,
    id: i64,
    kind: &str,
    complete: bool,
) -> Result<()> {
    if repo::set_document_complete(&app.db, id, kind, complete.then_some(actor.id)).await? == 0 {
        return Err(AppError::NotFound);
    }
    let action = if complete {
        "enrollment.document.complete"
    } else {
        "enrollment.document.reopen"
    };
    audit::insert(
        &app.db,
        actor.id,
        action,
        &format!("{} {kind}", reference(id)),
    )
    .await?;
    Ok(())
}

pub async fn document_file(app: &App, id: i64, kind: &str) -> Result<storage::File> {
    let file_id = repo::document_file_id(&app.db, id, kind)
        .await?
        .ok_or(AppError::NotFound)?;
    storage::get(app, file_id).await
}

/// A set-password link that could not be emailed, for the Registrar to pass on.
#[derive(Serialize)]
pub struct PendingLink {
    pub account: String,
    pub link: String,
}

#[derive(Serialize)]
pub struct Registered {
    pub student_number: String,
    pub email_sent: bool,
    pub links: Vec<PendingLink>,
}

/// Places the student in a section and creates the student and guardian
/// accounts. The slot stays reserved until the downpayment is paid or the
/// enrollment period closes.
pub async fn register(app: &App, actor: &User, id: i64, section_id: i64) -> Result<Registered> {
    let mut tx = app.db.begin().await?;
    let a = repo::lock_application(&mut tx, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !["submitted", "under_review"].contains(&a.status.as_str()) {
        return Err(bad("This application has already been decided"));
    }
    let section = repo::lock_section(&mut tx, section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_section(&a, &section)?;
    if billing::assess(&mut tx, id).await? == 0 {
        return Err(AppError::BadRequest(format!(
            "Set the {} fees for {} under School setup first",
            a.grade_level, a.school_year
        )));
    }

    // The guardian may already have an account, for example from an older sibling.
    let guardian = users::by_email(&app.db, &a.guardian_email).await?;
    if guardian.as_ref().is_some_and(|g| g.has_role("superadmin")) {
        return Err(bad(
            "The guardian email belongs to a system account. Ask the family for another email.",
        ));
    }
    let (guardian_id, guardian_needs_link) = match &guardian {
        Some(g) => (g.id, g.password_hash.is_none()),
        None => (
            users::insert(
                &mut tx,
                Some(&a.guardian_email),
                &a.guardian_name,
                None,
                false,
            )
            .await?,
            true,
        ),
    };
    users::add_role(&mut tx, guardian_id, "parent").await?;
    repo::link_guardian(&mut tx, a.student_id, guardian_id, &a.guardian_relationship).await?;

    let (student_user_id, student_number, student_is_new) = match a.student_user_id {
        Some(user_id) => {
            let number: String =
                sqlx::query_scalar("SELECT student_number FROM students WHERE id = $1")
                    .bind(a.student_id)
                    .fetch_one(&mut *tx)
                    .await?;
            (user_id, number, false)
        }
        None => {
            let number = repo::next_student_number(&mut tx, a.starts_on.year()).await?;
            let user_id = users::insert(
                &mut tx,
                a.student_email.as_deref(),
                &a.student_name,
                None,
                false,
            )
            .await?;
            users::add_role(&mut tx, user_id, "student").await?;
            repo::set_student_account(&mut tx, a.student_id, user_id, &number).await?;
            (user_id, number, true)
        }
    };
    repo::place(&mut tx, id, section_id, actor.id).await?;
    tx.commit().await?;

    audit::insert(
        &app.db,
        actor.id,
        "enrollment.register",
        &format!(
            "{} {} into {} {}",
            reference(id),
            a.student_name,
            a.grade_level,
            section.name
        ),
    )
    .await?;
    notifications::insert(
        &app.db,
        guardian_id,
        "Registered",
        &format!(
            "{} is registered in {} {} for {}. Pay the downpayment to complete enrollment.",
            a.student_name, a.grade_level, section.name, a.school_year
        ),
    )
    .await?;

    let guardian_link = if guardian_needs_link {
        Some(accounts::new_link(app, guardian_id).await?)
    } else {
        None
    };
    let student_link = if student_is_new {
        Some(accounts::new_link(app, student_user_id).await?)
    } else {
        None
    };

    let mut body = format!(
        "Hello {},\n\n{} is registered in {} {} for school year {}. The slot is reserved until the enrollment period closes. \
         Pay the downpayment before then to complete the enrollment.\n\n",
        a.guardian_name, a.student_name, a.grade_level, section.name, a.school_year
    );
    if let Some(link) = &guardian_link {
        body += &format!(
            "Set the password for your parent account ({}):\n{link}\n\n",
            a.guardian_email
        );
    }
    // A student with their own email gets their link there instead.
    let student_link_to_guardian = student_link.as_ref().filter(|_| a.student_email.is_none());
    if let Some(link) = student_link_to_guardian {
        body += &format!(
            "Set the password for {}'s student account. They sign in with student number {student_number}:\n{link}\n\n",
            a.student_name
        );
    }
    body += "Each link works once and expires in 48 hours.\n";
    let email_sent = email::send(app, &a.guardian_email, "Enrollment registration", body).await;

    let mut links = Vec::new();
    if !email_sent {
        if let Some(link) = guardian_link {
            links.push(PendingLink {
                account: format!("Parent: {}", a.guardian_email),
                link,
            });
        }
        if let Some(link) = student_link_to_guardian {
            links.push(PendingLink {
                account: format!("Student: {student_number}"),
                link: link.clone(),
            });
        }
    }
    if let (Some(link), Some(address)) = (&student_link, &a.student_email) {
        let body = format!(
            "Hello {},\n\nYou are registered for school year {}. Your student number is {student_number}. \
             Set your password here (works once, expires in 48 hours):\n{link}\n",
            a.student_name, a.school_year
        );
        if !email::send(app, address, "Your student account", body).await {
            links.push(PendingLink {
                account: format!("Student: {student_number}"),
                link: link.clone(),
            });
        }
    }
    Ok(Registered {
        student_number,
        email_sent,
        links,
    })
}

/// Moves placed students to another section of the same grade level, all or none.
/// Submitted grades stay in the former section's class records and still count;
/// attendance and the statement belong to the enrollment, so nothing about them changes.
pub async fn transfer(app: &App, actor: &User, ids: &[i64], t: dto::Transfer) -> Result<()> {
    let mut ids = ids.to_vec();
    // Always locked in the same order, so two moves at once cannot block each other.
    ids.sort_unstable();
    ids.dedup();
    let mut tx = app.db.begin().await?;
    let mut students = Vec::new();
    for id in &ids {
        let a = repo::lock_application(&mut tx, *id)
            .await?
            .ok_or(AppError::NotFound)?;
        let placed = ["registered", "enrolled"].contains(&a.status.as_str());
        let Some(from) = a.section_id.filter(|_| placed) else {
            return Err(AppError::BadRequest(format!(
                "{} is not registered or enrolled in a section",
                a.student_name
            )));
        };
        if from == t.section_id {
            return Err(AppError::BadRequest(format!(
                "{} is already in that section",
                a.student_name
            )));
        }
        students.push((*id, from, a));
    }
    let section = repo::lock_section(&mut tx, t.section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    for (id, _, a) in &students {
        check_section(a, &section)?;
        if let Some(subject) = repo::graded_subject_missing(&mut tx, *id, t.section_id).await? {
            return Err(AppError::BadRequest(format!(
                "{} has no class in {subject}, where {} already has a grade. Add the subject to the section first.",
                section.name, a.student_name
            )));
        }
    }
    let free = i64::from(section.capacity) - section.filled;
    if free < students.len() as i64 {
        return Err(AppError::BadRequest(format!(
            "{} has only {free} free {}",
            section.name,
            if free == 1 { "place" } else { "places" }
        )));
    }
    let mut from_names = HashMap::new();
    for (id, from, _) in &students {
        if !from_names.contains_key(from) {
            let name: String = sqlx::query_scalar("SELECT name FROM sections WHERE id = $1")
                .bind(from)
                .fetch_one(&mut *tx)
                .await?;
            from_names.insert(*from, name);
        }
        repo::move_to(&mut tx, *id, t.section_id).await?;
    }
    tx.commit().await?;

    const TITLE: &str = "Section changed";
    let mut moved = Vec::new();
    for (id, from, a) in &students {
        let text = format!(
            "{} moved from {} {} to {}",
            a.student_name, a.grade_level, from_names[from], section.name
        );
        audit::insert(
            &app.db,
            actor.id,
            "enrollment.transfer",
            &format!("{} {text}. {}", reference(*id), t.reason.trim()),
        )
        .await?;
        let mut family = repo::guardian_ids(&app.db, a.student_id).await?;
        family.extend(a.student_user_id);
        for user in family {
            notifications::insert(&app.db, user, TITLE, &format!("{text}.")).await?;
        }
        moved.push(text);
    }
    // One notice for each teacher, however many students moved.
    let mut sections: Vec<i64> = from_names.into_keys().collect();
    sections.push(t.section_id);
    let text = format!("{}.", moved.join(". "));
    for user in repo::section_staff(&app.db, &sections).await? {
        notifications::insert(&app.db, user, TITLE, &text).await?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Corrected {
    /// Addresses that were emailed a new link.
    pub emailed: Vec<String>,
    /// Links that could not be emailed, for the Registrar to hand over.
    pub links: Vec<PendingLink>,
}

/// Corrects what was typed on the application. The student's own details apply
/// to every school year, the guardian's to the years with the same guardian.
///
/// An email that changes may have belonged to a stranger, so whatever was sent
/// there stops working: the account is signed out and gets a new link.
pub async fn correct(app: &App, actor: &User, id: i64, d: dto::Correct) -> Result<Corrected> {
    let mut tx = app.db.begin().await?;
    let locked = repo::lock_application(&mut tx, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let a = repo::application(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let lrn = blank_to_none(&d.lrn);
    check_student(&d.sex, lrn, d.birthdate, a.submitted_at.date_naive())?;
    let phone = normalize_phone(&d.guardian_phone)
        .ok_or_else(|| bad("Enter a mobile number such as 0917 123 4567"))?;
    let guardian_email = d.guardian_email.trim().to_lowercase();
    let student_email = blank_to_none(&d.student_email).map(str::to_lowercase);
    let student_email = student_email.as_deref();
    let student = NewStudent {
        lrn,
        last_name: d.last_name.trim(),
        first_name: d.first_name.trim(),
        middle_name: d.middle_name.trim(),
        suffix: d.suffix.trim(),
        sex: &d.sex,
        birthdate: d.birthdate,
        address: d.address.trim(),
        email: student_email,
    };
    if student.last_name.is_empty() || student.first_name.is_empty() {
        return Err(bad("Enter the student's first and last name"));
    }
    let contact = repo::Contact {
        name: d.guardian_name.trim(),
        relationship: d.guardian_relationship.trim(),
        email: &guardian_email,
        phone: &phone,
    };
    let previous_school = d.previous_school.trim();

    let (born, now_born) = (a.birthdate.to_string(), d.birthdate.to_string());
    let changes: Vec<(&str, &str, &str)> = [
        ("last name", a.last_name.as_str(), student.last_name),
        ("first name", &a.first_name, student.first_name),
        ("middle name", &a.middle_name, student.middle_name),
        ("suffix", &a.suffix, student.suffix),
        ("sex", &a.sex, student.sex),
        ("birthdate", &born, &now_born),
        ("LRN", a.lrn.as_deref().unwrap_or(""), lrn.unwrap_or("")),
        ("address", &a.address, student.address),
        (
            "student email",
            a.student_email.as_deref().unwrap_or(""),
            student_email.unwrap_or(""),
        ),
        ("previous school", &a.previous_school, previous_school),
        ("guardian name", &a.guardian_name, contact.name),
        (
            "guardian relationship",
            &a.guardian_relationship,
            contact.relationship,
        ),
        ("guardian email", &a.guardian_email, contact.email),
        ("guardian mobile", &a.guardian_phone, contact.phone),
    ]
    .into_iter()
    .filter(|(_, old, new)| old != new)
    .collect();
    if changes.is_empty() {
        return Err(bad("Nothing was changed"));
    }

    let registered = a.student_number.is_some();
    if registered
        && let Some(lrn) = lrn
        && let Some(number) = repo::lrn_holder(&mut tx, lrn, a.student_id).await?
    {
        return Err(AppError::BadRequest(format!(
            "Student no. {number} already has this LRN"
        )));
    }
    repo::update_student(&mut tx, a.student_id, &student).await?;
    repo::update_contact(&mut tx, id, &a.guardian_email, &contact).await?;
    repo::set_previous_school(&mut tx, id, previous_school).await?;

    let student_name = format!("{} {}", student.first_name, student.last_name);
    // Accounts that need a new link: who it is for, and where it goes.
    let mut relink: Vec<(i64, String, &str)> = Vec::new();
    if let Some(user_id) = locked.student_user_id {
        let changed = a.student_email.as_deref() != student_email;
        if changed
            && let Some(email) = student_email
            && users::by_email(&app.db, email).await?.is_some()
        {
            return Err(bad("Another account already uses the student's email"));
        }
        users::set_identity(&mut tx, user_id, student_email, &student_name).await?;
        if changed && a.student_email.is_some() {
            let number = a.student_number.as_deref().unwrap_or_default();
            let to = student_email.unwrap_or(contact.email);
            relink.push((user_id, format!("Student: {number}"), to));
        }
    }
    if registered {
        let old = repo::guardian_by_email(&mut tx, a.student_id, &a.guardian_email).await?;
        let label = format!("Parent: {}", contact.email);
        if a.guardian_email == contact.email {
            if let Some(g) = &old {
                repo::link_guardian(&mut tx, a.student_id, g.id, contact.relationship).await?;
                if g.only_parent && a.guardian_name != contact.name {
                    users::set_identity(&mut tx, g.id, Some(contact.email), contact.name).await?;
                }
            }
        } else {
            let target = users::by_email(&app.db, contact.email).await?;
            if target
                .as_ref()
                .is_some_and(|t| t.has_role("superadmin") || t.has_role("student"))
            {
                return Err(bad(
                    "The guardian email belongs to a system or student account. Ask the family for another email.",
                ));
            }
            match (target, old) {
                // The same person at another address. Staff accounts are changed by an administrator only.
                (None, Some(g)) if g.only_parent => {
                    repo::move_guardian_email(&mut tx, g.id, &a.guardian_email, contact.email)
                        .await?;
                    users::set_identity(&mut tx, g.id, Some(contact.email), contact.name).await?;
                    repo::link_guardian(&mut tx, a.student_id, g.id, contact.relationship).await?;
                    relink.push((g.id, label, contact.email));
                }
                (target, old) => {
                    if let Some(g) = old {
                        repo::unlink_guardian(&mut tx, a.student_id, g.id).await?;
                    }
                    let (user_id, needs_link) = match target {
                        Some(t) => (t.id, t.password_hash.is_none()),
                        None => {
                            let email = Some(contact.email);
                            (
                                users::insert(&mut tx, email, contact.name, None, false).await?,
                                true,
                            )
                        }
                    };
                    users::add_role(&mut tx, user_id, "parent").await?;
                    repo::link_guardian(&mut tx, a.student_id, user_id, contact.relationship)
                        .await?;
                    if needs_link {
                        relink.push((user_id, label, contact.email));
                    }
                }
            }
        }
    }
    // The upload link of an undecided application went to the old address.
    let undecided = ["submitted", "under_review"].contains(&a.status.as_str());
    let upload = (undecided
        && a.kind != "returning"
        && a.document_mode != "onsite"
        && a.guardian_email != contact.email)
        .then(|| hex::encode(rand::random::<[u8; 32]>()));
    if let Some(token) = &upload {
        let until = Utc::now() + Duration::days(UPLOAD_DAYS);
        repo::set_upload_token(&mut tx, id, &auth::token_hash(token), until).await?;
    }
    tx.commit().await?;

    let described: Vec<String> = changes
        .iter()
        .map(|(field, old, new)| {
            let shown = |v: &str| {
                if v.is_empty() {
                    "blank".to_owned()
                } else {
                    v.to_owned()
                }
            };
            format!("{field} {} to {}", shown(old), shown(new))
        })
        .collect();
    audit::insert(
        &app.db,
        actor.id,
        "enrollment.correct",
        &format!(
            "{} {student_name}: {}. {}",
            reference(id),
            described.join("; "),
            d.reason.trim()
        ),
    )
    .await?;
    if registered {
        let fields: Vec<&str> = changes.iter().map(|(field, ..)| *field).collect();
        let text = format!(
            "The Registrar corrected these details of {student_name}: {}.",
            fields.join(", ")
        );
        for user in repo::guardian_ids(&app.db, a.student_id).await? {
            notifications::insert(&app.db, user, "Details corrected", &text).await?;
        }
    }

    let mut out = Corrected {
        emailed: Vec::new(),
        links: Vec::new(),
    };
    let mut messages = Vec::new();
    for (user_id, account, to) in relink {
        let link = accounts::new_link(app, user_id).await?;
        let body = format!(
            "Hello,\n\nThe school corrected the email of this account ({account}). Set a new password here \
             (works once, expires in 48 hours):\n{link}\n"
        );
        messages.push((account, to, "Set your password", body, link));
    }
    if let Some(token) = upload {
        let link = format!("{}/apply/documents#{token}", app.config.app_url);
        let body = format!(
            "Hello {},\n\nUpload the documents of {student_name} here within {UPLOAD_DAYS} days:\n{link}\n",
            contact.name
        );
        let subject = "Enrollment application documents";
        messages.push(("Document upload".into(), contact.email, subject, body, link));
    }
    for (account, to, subject, body, link) in messages {
        if email::send(app, to, subject, body).await {
            out.emailed.push(to.to_owned());
        } else {
            out.links.push(PendingLink { account, link });
        }
    }
    Ok(out)
}

/// Drops registrations whose enrollment period closed without a downpayment.
pub async fn drop_overdue(app: &App) -> Result<usize> {
    let dropped = repo::drop_overdue(&app.db).await?;
    for d in &dropped {
        audit::system(
            &app.db,
            "enrollment.drop",
            &format!("{} {}", reference(d.id), d.student_name),
        )
        .await?;
        let text = format!(
            "{} was dropped from {} because the enrollment period closed before the downpayment was paid.",
            d.student_name, d.school_year
        );
        for guardian in repo::guardian_ids(&app.db, d.student_id).await? {
            notifications::insert(&app.db, guardian, "Registration dropped", &text).await?;
        }
        let body =
            format!("Hello,\n\n{text} Contact the Registrar's office if this is a mistake.\n");
        email::send(
            app,
            &d.guardian_email,
            "Enrollment registration dropped",
            body,
        )
        .await;
    }
    Ok(dropped.len())
}

// Student and parent portal

pub async fn my_students(app: &App, user: &User) -> Result<Vec<MyStudent>> {
    let (period, students, levels) = try_join!(
        repo::open_period(&app.db),
        repo::my_students(&app.db, user.id),
        levels_repo::grade_levels(&app.db)
    )?;
    let ids: Vec<i64> = students.iter().map(|s| s.id).collect();
    let (mut all, balances) = try_join!(
        async { Ok(repo::student_enrollments(&app.db, &ids).await?) },
        bills::balances(app, &ids)
    )?;
    for e in all
        .iter_mut()
        .filter(|e| ["registered", "enrolled", "withdrawn"].contains(&e.status.as_str()))
    {
        if let Some((balance, past_due)) = balances.get(&e.id) {
            e.balance_centavos = Some(*balance);
            e.past_due_centavos = Some(*past_due);
        }
    }
    let mut out = Vec::new();
    for s in students {
        let (enrollments, others): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|e| e.student_id == s.id);
        all = others;
        let can_enroll = period.as_ref().and_then(|p| {
            let active = enrollments.iter().any(|e| {
                e.school_year_id == p.id
                    && !["rejected", "dropped", "withdrawn"].contains(&e.status.as_str())
            });
            let last = enrollments.iter().find(|e| e.status == "enrolled")?;
            let next = levels
                .iter()
                .find(|g| g.offered && g.id == last.grade_level_id + 1)?;
            (!active).then(|| NextEnrollment {
                school_year: p.name.clone(),
                grade_level_id: next.id,
                grade_level: next.name.clone(),
                needs_strand: next.id == 11,
            })
        });
        out.push(MyStudent {
            id: s.id,
            name: s.name,
            student_number: s.student_number,
            enrollments,
            can_enroll,
        });
    }
    Ok(out)
}

pub async fn reenroll(app: &App, user: &User, student_id: i64, r: dto::Reenroll) -> Result<String> {
    if !r.consent {
        return Err(bad("Agree to the data privacy notice to continue"));
    }
    let student = repo::my_students(&app.db, user.id)
        .await?
        .into_iter()
        .find(|s| s.id == student_id)
        .ok_or(AppError::NotFound)?;
    let period = open_period(app).await?;
    if repo::has_active_enrollment(&app.db, student_id, period.id).await? {
        return Err(bad("There is already an application for this school year"));
    }
    let last = repo::last_enrolled(&app.db, student_id)
        .await?
        .ok_or_else(|| bad("No completed enrollment on record. Contact the Registrar."))?;
    let grade = last.grade_level_id + 1;
    if grade > 12 {
        return Err(bad("This student has finished Grade 12"));
    }
    setup::offered(app, grade).await?;
    let strand = if grade == 12 {
        last.strand.clone()
    } else {
        blank_to_none(&r.strand).map(str::to_owned)
    };
    check_strand(grade, strand.as_deref())?;
    // Grade 12 stays in the strand of Grade 11, even one turned off since.
    if grade < 12 {
        setup::offers_strand(app, strand.as_deref()).await?;
    }

    let mut tx = app.db.begin().await?;
    let id = repo::insert_enrollment(
        &mut tx,
        &NewEnrollment {
            school_year_id: period.id,
            student_id,
            grade_level_id: grade,
            strand: strand.as_deref(),
            kind: "returning",
            previous_school: &last.previous_school,
            guardian_name: &last.guardian_name,
            guardian_relationship: &last.guardian_relationship,
            guardian_email: &last.guardian_email,
            guardian_phone: &last.guardian_phone,
        },
    )
    .await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        user.id,
        "enrollment.reenroll",
        &format!("{} {}", reference(id), student.name),
    )
    .await?;
    Ok(reference(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_numbers() {
        assert_eq!(
            normalize_phone("0917 123 4567").as_deref(),
            Some("09171234567")
        );
        assert_eq!(
            normalize_phone("+63 917-123-4567").as_deref(),
            Some("09171234567")
        );
        assert_eq!(
            normalize_phone("(0917) 1234567").as_deref(),
            Some("09171234567")
        );
        assert!(normalize_phone("02 8123 4567").is_none());
        assert!(normalize_phone("0917123456").is_none());
        assert!(normalize_phone("0917abc4567").is_none());
    }

    #[test]
    fn kinder_skips_school_records() {
        assert_eq!(documents_for(0), ["birth_certificate", "photo"]);
        assert_eq!(documents_for(-2).len(), 2);
        assert_eq!(documents_for(7).len(), 4);
    }
}
