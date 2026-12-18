use chrono::{Datelike, NaiveDate};
use sqlx::{PgConnection, Postgres, Transaction};

use crate::{
    App,
    dto::documents as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{
        User,
        documents::{DocumentRequest, DocumentType},
    },
    repositories::{audit, billing as payments, documents as repo, enrollment, hr, notifications},
    services::{
        billing::{Upload, peso, proof_reference, today},
        email,
        enrollment::normalize_phone,
        storage,
    },
};

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

pub fn reference(id: i64) -> String {
    format!("DOC-{id:06}")
}

/// The date `days` school days after `from`, skipping weekends and holidays.
fn school_days_after(from: NaiveDate, days: i32, holidays: &[NaiveDate]) -> NaiveDate {
    let open = |d: NaiveDate| d.weekday().number_from_monday() <= 5 && !holidays.contains(&d);
    let mut date = from;
    let mut left = days;
    while left > 0 || !open(date) {
        date = date + chrono::Days::new(1);
        if open(date) {
            left -= 1;
        }
    }
    date
}

async fn ready_on(app: &App, r: &DocumentRequest) -> Result<NaiveDate> {
    let from = today();
    let holidays: Vec<_> = hr::holidays(&app.db, from, from + chrono::Days::new(365))
        .await?
        .iter()
        .map(|h| h.day)
        .collect();
    Ok(school_days_after(from, r.processing_days, &holidays))
}

fn long_date(date: NaiveDate) -> String {
    date.format("%B %-d, %Y").to_string()
}

// Document types

pub async fn set_type(app: &App, actor: &User, id: i64, t: dto::DocumentType) -> Result<()> {
    let name = repo::set_type(&app.db, id, t.fee_centavos, t.processing_days)
        .await?
        .ok_or(AppError::NotFound)?;
    let fee = t.fee_centavos.map_or("not offered".into(), peso);
    audit::insert(
        &app.db,
        actor.id,
        "documents.type",
        &format!("{name}: {fee}, {} days", t.processing_days),
    )
    .await?;
    Ok(())
}

/// The document types with their fees, each one once, if the school offers them all.
async fn offered(app: &App, ids: &[i64]) -> Result<Vec<(DocumentType, i64)>> {
    let chosen: Vec<_> = repo::types(&app.db)
        .await?
        .into_iter()
        .filter(|t| ids.contains(&t.id))
        .filter_map(|t| t.fee_centavos.map(|fee| (t, fee)))
        .collect();
    if chosen.is_empty() || !ids.iter().all(|id| chosen.iter().any(|(t, _)| t.id == *id)) {
        return Err(bad("Choose documents from the list"));
    }
    Ok(chosen)
}

// Requesting

/// The student, if this user is the student or a guardian.
async fn my_student(app: &App, user: &User, student_id: i64) -> Result<enrollment::Mine> {
    enrollment::my_students(&app.db, user.id)
        .await?
        .into_iter()
        .find(|s| s.id == student_id)
        .ok_or(AppError::NotFound)
}

pub async fn my_requests(app: &App, user: &User, student_id: i64) -> Result<Vec<DocumentRequest>> {
    my_student(app, user, student_id).await?;
    Ok(repo::student_requests(&app.db, student_id).await?)
}

/// One request per document, since each has its own fee, release date and receipt.
pub async fn request(
    app: &App,
    user: &User,
    student_id: i64,
    r: dto::NewRequest,
) -> Result<Vec<i64>> {
    if my_student(app, user, student_id)
        .await?
        .student_number
        .is_none()
    {
        return Err(bad(
            "Documents can be requested once the student is registered",
        ));
    }
    let chosen = offered(app, &r.document_type_ids).await?;
    let mut tx = app.db.begin().await?;
    let mut ids = Vec::new();
    for (kind, fee) in &chosen {
        ids.push(
            repo::insert_portal(&mut tx, kind, *fee, r.purpose.trim(), student_id, user.id).await?,
        );
    }
    tx.commit().await?;
    Ok(ids)
}

/// The public form. Returns the reference number of each document.
pub async fn request_as_graduate(app: &App, r: dto::GraduateRequest) -> Result<Vec<String>> {
    if !r.consent {
        return Err(bad("Agree to the data privacy notice to send the request"));
    }
    if !(10..=100).contains(&today().years_since(r.birthdate).unwrap_or(0)) {
        return Err(bad("Check the birthdate"));
    }
    let phone = normalize_phone(&r.phone)
        .ok_or_else(|| bad("Enter a mobile number such as 0917 123 4567"))?;
    let chosen = offered(app, &r.document_type_ids).await?;
    let graduate = repo::Graduate {
        name: r.full_name.trim(),
        student_number: r.student_number.trim(),
        birthdate: r.birthdate,
        email: &r.email.trim().to_lowercase(),
        phone: &phone,
    };
    let mut tx = app.db.begin().await?;
    let mut references = Vec::new();
    for (kind, fee) in &chosen {
        let id = repo::insert_graduate(&mut tx, kind, *fee, r.purpose.trim(), &graduate).await?;
        references.push(reference(id));
    }
    tx.commit().await?;
    Ok(references)
}

// Viewing

pub async fn detail(app: &App, auth: &Auth, id: i64) -> Result<DocumentRequest> {
    let mut r = repo::request(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !auth.can("documents.view") {
        let student = r
            .student_id
            .filter(|_| r.portal)
            .ok_or(AppError::NotFound)?;
        my_student(app, &auth.user, student).await?;
    }
    r.payments = payments::request_payments(&app.db, id).await?;
    if r.status == "requested"
        && auth.can("documents.manage")
        && let (Some(number), Some(birthdate)) = (&r.graduate_number, r.graduate_birthdate)
    {
        r.candidates = repo::candidates(&app.db, number, birthdate).await?;
    }
    if auth.can("billing.manage")
        && let Some(student) = r.student_id
    {
        r.payable_with = repo::payable(&app.db, student, id).await?;
    }
    Ok(r)
}

// Registrar

async fn locked(tx: &mut PgConnection, id: i64) -> Result<DocumentRequest> {
    repo::lock(tx, id).await?.ok_or(AppError::NotFound)
}

/// Accepts a new request. From the portal it goes on to payment, or straight to
/// processing when free. A graduate's request is matched to a student record.
pub async fn approve(app: &App, actor: &User, id: i64, student_id: Option<i64>) -> Result<()> {
    let mut tx = app.db.begin().await?;
    let r = locked(&mut tx, id).await?;
    if r.status != "requested" {
        return Err(bad("This request was already decided"));
    }
    let date = ready_on(app, &r).await?;
    let what = format!("The request for {} ({})", r.document, reference(id));
    let (title, text) = if let (Some(number), Some(birthdate)) =
        (&r.graduate_number, r.graduate_birthdate)
    {
        let matches = repo::candidates(&mut *tx, number, birthdate).await?;
        let student = student_id
            .filter(|s| matches.iter().any(|m| m.id == *s))
            .ok_or_else(|| bad("Choose the matching student record"))?;
        repo::set_status(&mut tx, id, "verified", Some(date), Some(student)).await?;
        let fee = if r.paid {
            "There is no fee.".to_owned()
        } else {
            format!(
                "The fee is {}. Pay it at the Cashier when you claim the document.",
                peso(r.fee_centavos)
            )
        };
        (
            "Document request verified",
            format!(
                "{what} is verified. It should be ready on {}. {fee} We will email you when it is ready. Bring a valid ID.",
                long_date(date)
            ),
        )
    } else if r.paid {
        repo::set_status(&mut tx, id, "processing", Some(date), None).await?;
        (
            "Document being prepared",
            format!(
                "{what} is being prepared and should be ready on {}.",
                long_date(date)
            ),
        )
    } else {
        repo::set_status(&mut tx, id, "for_payment", None, None).await?;
        (
            "Document request approved",
            format!(
                "{what} is approved. Pay the fee of {} so the Registrar can prepare it.",
                peso(r.fee_centavos)
            ),
        )
    };
    tx.commit().await?;
    audit::insert(&app.db, actor.id, "documents.approve", &reference(id)).await?;
    notify(app, id, title, &text).await
}

pub async fn reject(app: &App, actor: &User, id: i64, reason: &str) -> Result<()> {
    let reason = reason.trim();
    let mut tx = app.db.begin().await?;
    let r = locked(&mut tx, id).await?;
    if !["requested", "for_payment", "verified"].contains(&r.status.as_str()) {
        return Err(bad("This request can no longer be rejected"));
    }
    if r.payment_pending || (r.paid && r.fee_centavos > 0) {
        return Err(bad("A payment was already sent for this request"));
    }
    repo::reject(&mut tx, id, reason).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "documents.reject",
        &format!("{}: {reason}", reference(id)),
    )
    .await?;
    let text = format!(
        "The request for {} ({}) was not accepted. Reason: {reason}",
        r.document,
        reference(id)
    );
    notify(app, id, "Document request not accepted", &text).await
}

/// Verified to processing, processing to ready, ready to released.
pub async fn advance(app: &App, actor: &User, id: i64, to: &str) -> Result<()> {
    let mut tx = app.db.begin().await?;
    let r = locked(&mut tx, id).await?;
    match (r.status.as_str(), to) {
        ("verified", "processing") | ("processing", "ready") => {
            repo::set_status(&mut tx, id, to, None, None).await?;
        }
        ("ready", "released") if !r.paid => {
            return Err(bad(format!(
                "The fee of {} must be paid at the Cashier before the document is released",
                peso(r.fee_centavos)
            )));
        }
        ("ready", "released") => repo::release(&mut tx, id, actor.id).await?,
        _ => return Err(bad("This request has already moved on. Reload the page.")),
    }
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        &format!("documents.{to}"),
        &reference(id),
    )
    .await?;
    if to == "ready" {
        let fee = if r.paid {
            String::new()
        } else {
            format!(
                " Pay the fee of {} at the Cashier first.",
                peso(r.fee_centavos)
            )
        };
        let text = format!(
            "{} ({}) is ready. Claim it at the Registrar's office and bring a valid ID.{fee}",
            r.document,
            reference(id)
        );
        notify(app, id, "Document ready for release", &text).await?;
    }
    Ok(())
}

// Payment. The fee is paid in full, once.

fn check_payable(r: &DocumentRequest) -> Result<()> {
    if r.paid {
        return Err(bad("This request has no fee left to pay"));
    }
    if !["for_payment", "verified", "processing", "ready"].contains(&r.status.as_str()) {
        return Err(bad("This request is not waiting for payment"));
    }
    Ok(())
}

fn check_proof(r: &DocumentRequest, amount: i64) -> Result<()> {
    check_payable(r)?;
    if r.payment_pending {
        return Err(bad("A payment is already waiting for verification"));
    }
    if amount != r.fee_centavos {
        return Err(bad(format!("The fee is {}", peso(r.fee_centavos))));
    }
    Ok(())
}

/// A family sends proof of a QR or bank payment for the Cashier to verify.
pub async fn submit_payment(app: &App, user: &User, id: i64, u: Upload) -> Result<i64> {
    let reference = proof_reference(&u.method, &u.reference)?;
    // Check the request before uploading so a mistake does not store a file.
    let r = repo::request(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let student = r
        .student_id
        .filter(|_| r.portal)
        .ok_or(AppError::NotFound)?;
    my_student(app, user, student).await?;
    check_proof(&r, u.amount_centavos)?;

    let file_id = storage::put(
        app,
        u.file
            .ok_or_else(|| AppError::BadRequest("Attach the receipt".into()))?,
        &["application/pdf", "image/jpeg", "image/png"],
    )
    .await?;
    let mut tx = app.db.begin().await?;
    check_proof(&locked(&mut tx, id).await?, u.amount_centavos)?;
    let payment = payments::insert_payment(
        &mut tx,
        &payments::NewPayment {
            paid_for: payments::PaidFor::DocumentRequest(id),
            method: &u.method,
            amount_centavos: u.amount_centavos,
            reference,
            receipt_file_id: Some(file_id),
            submitted_by: user.id,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(payment)
}

/// A family pays several document requests with one QR or bank payment and one receipt.
/// Returns the first payment, which the Cashier verifies for all of them.
pub async fn submit_batch(app: &App, user: &User, ids: &[i64], u: Upload) -> Result<i64> {
    let reference = proof_reference(&u.method, &u.reference)?;
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if !(2..=20).contains(&ids.len()) {
        return Err(bad("Choose two or more requests to pay together"));
    }
    let mut total = 0;
    for &id in &ids {
        let r = repo::request(&app.db, id)
            .await?
            .ok_or(AppError::NotFound)?;
        let student = r
            .student_id
            .filter(|_| r.portal)
            .ok_or(AppError::NotFound)?;
        my_student(app, user, student).await?;
        check_proof(&r, r.fee_centavos)?;
        total += r.fee_centavos;
    }
    if u.amount_centavos != total {
        return Err(bad(format!("The fees add up to {}", peso(total))));
    }
    let file_id = storage::put(
        app,
        u.file
            .ok_or_else(|| AppError::BadRequest("Attach the receipt".into()))?,
        &["application/pdf", "image/jpeg", "image/png"],
    )
    .await?;
    let mut tx = app.db.begin().await?;
    let mut made = Vec::new();
    for &id in &ids {
        let r = locked(&mut tx, id).await?;
        check_proof(&r, r.fee_centavos)?;
        let payment = payments::insert_payment(
            &mut tx,
            &payments::NewPayment {
                paid_for: payments::PaidFor::DocumentRequest(id),
                method: &u.method,
                amount_centavos: r.fee_centavos,
                reference,
                receipt_file_id: Some(file_id),
                submitted_by: user.id,
            },
        )
        .await?;
        made.push(payment);
    }
    payments::set_batch(&mut tx, &made).await?;
    tx.commit().await?;
    Ok(made[0])
}

/// Posts every payment of a batch under one official receipt, called with the first locked.
pub async fn post_batch(
    app: &App,
    actor: &User,
    mut tx: Transaction<'_, Postgres>,
    batch_id: i64,
) -> Result<i64> {
    let rows = payments::lock_batch(&mut tx, batch_id).await?;
    let number = payments::next_receipt_number(&mut tx).await?;
    let mut done = Vec::new();
    for (payment, request) in rows {
        let r = locked(&mut tx, request).await?;
        check_payable(&r)?;
        payments::post(&mut tx, payment, actor.id, number).await?;
        let mut ready = None;
        if r.status == "for_payment" {
            let date = ready_on(app, &r).await?;
            repo::set_status(&mut tx, r.id, "processing", Some(date), None).await?;
            ready = Some(date);
        }
        done.push((r, ready));
    }
    tx.commit().await?;
    let total: i64 = done.iter().map(|(r, _)| r.fee_centavos).sum();
    let refs: Vec<String> = done.iter().map(|(r, _)| reference(r.id)).collect();
    audit::insert(
        &app.db,
        actor.id,
        "billing.payment.post",
        &format!("OR {number}: {} for {}", peso(total), refs.join(", ")),
    )
    .await?;
    for (r, ready) in &done {
        let mut text = format!(
            "{} was received for {} ({}), paid together with other requests. Official receipt no. {number}.",
            peso(r.fee_centavos),
            r.document,
            reference(r.id)
        );
        if let Some(date) = ready {
            text += &format!(" The document should be ready on {}.", long_date(*date));
        }
        notify(app, r.id, "Payment posted", &text).await?;
    }
    Ok(number)
}

/// Cashier records one cash payment for several requests of the same student, under one receipt.
pub async fn record_cash_together(
    app: &App,
    actor: &User,
    ids: &[i64],
    note: &str,
) -> Result<(i64, i64)> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() == 1 {
        return record_cash(app, actor, ids[0], note).await;
    }
    if ids.len() > 20 {
        return Err(bad("Take at most 20 requests in one payment"));
    }
    let mut tx = app.db.begin().await?;
    let mut student = None;
    let mut made = Vec::new();
    for &id in &ids {
        let r = locked(&mut tx, id).await?;
        check_payable(&r)?;
        if r.payment_pending {
            return Err(bad(format!(
                "{} already has a payment waiting for verification",
                reference(id)
            )));
        }
        if student.get_or_insert(r.student_id) != &r.student_id || r.student_id.is_none() {
            return Err(bad("Requests paid together must be for the same student"));
        }
        let payment = payments::insert_payment(
            &mut tx,
            &payments::NewPayment {
                paid_for: payments::PaidFor::DocumentRequest(id),
                method: "onsite",
                amount_centavos: r.fee_centavos,
                reference: note.trim(),
                receipt_file_id: None,
                submitted_by: actor.id,
            },
        )
        .await?;
        made.push(payment);
    }
    payments::set_batch(&mut tx, &made).await?;
    let number = post_batch(app, actor, tx, made[0]).await?;
    Ok((made[0], number))
}

/// Cashier records the fee paid in cash at the window.
pub async fn record_cash(app: &App, actor: &User, id: i64, note: &str) -> Result<(i64, i64)> {
    let mut tx = app.db.begin().await?;
    let r = locked(&mut tx, id).await?;
    check_payable(&r)?;
    let payment = payments::insert_payment(
        &mut tx,
        &payments::NewPayment {
            paid_for: payments::PaidFor::DocumentRequest(id),
            method: "onsite",
            amount_centavos: r.fee_centavos,
            reference: note.trim(),
            receipt_file_id: None,
            submitted_by: actor.id,
        },
    )
    .await?;
    let number = settle(app, actor, tx, &r, payment).await?;
    Ok((payment, number))
}

/// The document side of posting a verified payment, called with the payment locked.
pub async fn post_payment(
    app: &App,
    actor: &User,
    mut tx: Transaction<'_, Postgres>,
    payment: i64,
    request: i64,
) -> Result<i64> {
    let r = locked(&mut tx, request).await?;
    check_payable(&r)?;
    settle(app, actor, tx, &r, payment).await
}

/// Posts the payment with an official receipt. A portal request then moves on to processing.
async fn settle(
    app: &App,
    actor: &User,
    mut tx: Transaction<'_, Postgres>,
    r: &DocumentRequest,
    payment: i64,
) -> Result<i64> {
    let number = payments::next_receipt_number(&mut tx).await?;
    payments::post(&mut tx, payment, actor.id, number).await?;
    let mut text = format!(
        "{} was received for {} ({}). Official receipt no. {number}.",
        peso(r.fee_centavos),
        r.document,
        reference(r.id)
    );
    if r.status == "for_payment" {
        let date = ready_on(app, r).await?;
        repo::set_status(&mut tx, r.id, "processing", Some(date), None).await?;
        text += &format!(" The document should be ready on {}.", long_date(date));
    }
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.payment.post",
        &format!(
            "OR {number}: {} for {}",
            peso(r.fee_centavos),
            reference(r.id)
        ),
    )
    .await?;
    notify(app, r.id, "Payment posted", &text).await?;
    Ok(number)
}

/// In the app for a portal request, and by email to whoever asked.
pub async fn notify(app: &App, id: i64, title: &str, text: &str) -> Result<()> {
    let r = repo::request(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(student) = r.student_id.filter(|_| r.portal) {
        for user in repo::family_user_ids(&app.db, student).await? {
            notifications::insert(&app.db, user, title, text).await?;
        }
    }
    if let Some(to) = &r.contact_email {
        email::send(
            app,
            to,
            title,
            format!("Hello {},\n\n{text}\n", r.requester),
        )
        .await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processing_days_skip_weekends() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        // December 11, 2026 is a Friday.
        assert_eq!(school_days_after(day(11), 0, &[]), day(11));
        assert_eq!(school_days_after(day(11), 1, &[]), day(14));
        assert_eq!(school_days_after(day(11), 5, &[]), day(18));
        assert_eq!(school_days_after(day(12), 0, &[]), day(14));
        assert_eq!(school_days_after(day(12), 1, &[]), day(14));
        assert_eq!(school_days_after(day(11), 1, &[day(14)]), day(15));
    }
}
