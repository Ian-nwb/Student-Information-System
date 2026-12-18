use std::collections::HashMap;

use chrono::NaiveDate;
use futures_util::try_join;

use crate::{
    App,
    dto::billing as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{
        User,
        billing::{Installment, Payment, PaymentDetails, Statement},
    },
    repositories::{audit, billing as repo, notifications},
    services::{documents, email, storage},
};

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

/// 1250050 as "PHP 12,500.50". Plain text, for emails and messages.
pub fn peso(centavos: i64) -> String {
    let whole = (centavos / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("PHP {grouped}.{:02}", centavos % 100)
}

pub fn today() -> NaiveDate {
    (chrono::Utc::now() + chrono::Duration::hours(8)).date_naive()
}

/// The downpayment, then the rest split evenly across the due dates, with
/// payments applied to the earliest installment first. Any centavos left over
/// from the split go on the last installment.
pub fn installments(
    total: i64,
    downpayment: i64,
    downpayment_due: Option<NaiveDate>,
    due_dates: &[NaiveDate],
    paid: i64,
    today: NaiveDate,
) -> Vec<Installment> {
    let downpayment = downpayment.min(total);
    let rest = total - downpayment;
    let mut plan = vec![("Downpayment".to_owned(), downpayment_due, downpayment)];
    if rest > 0 && due_dates.is_empty() {
        plan.push(("Balance".to_owned(), None, rest));
    } else if rest > 0 {
        let n = due_dates.len() as i64;
        for (i, due) in due_dates.iter().enumerate() {
            let extra = if i as i64 == n - 1 { rest % n } else { 0 };
            plan.push((
                format!("Installment {}", i + 1),
                Some(*due),
                rest / n + extra,
            ));
        }
    }
    let mut left = paid;
    plan.into_iter()
        .map(|(label, due_on, amount)| {
            let applied = left.min(amount);
            left -= applied;
            Installment {
                label,
                due_on,
                amount_centavos: amount,
                paid_centavos: applied,
                past_due: applied < amount && due_on.is_some_and(|d| d < today),
            }
        })
        .collect()
}

fn past_due(installments: &[Installment]) -> i64 {
    installments
        .iter()
        .filter(|i| i.past_due)
        .map(|i| i.amount_centavos - i.paid_centavos)
        .sum()
}

/// Balance and past due amount per enrollment of these students, as on their statements.
pub async fn balances(app: &App, student_ids: &[i64]) -> Result<HashMap<i64, (i64, i64)>> {
    let rows = repo::balances(&app.db, student_ids).await?;
    Ok(rows
        .into_iter()
        .map(|b| {
            let plan = installments(
                b.total_centavos,
                b.downpayment_centavos,
                b.enrollment_closes_on,
                &b.due_dates,
                b.paid_centavos,
                today(),
            );
            let balance = b.total_centavos - b.paid_centavos;
            (b.enrollment_id, (balance, past_due(&plan)))
        })
        .collect())
}

// Access

/// Staff with billing access, or the student and guardians on the statement.
pub async fn check_access(app: &App, auth: &Auth, enrollment_id: i64) -> Result<()> {
    if auth.can("billing.view") || repo::is_family(&app.db, auth.user.id, enrollment_id).await? {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

pub async fn statement(app: &App, enrollment_id: i64) -> Result<Statement> {
    let db = &app.db;
    let (s, fees, payments, discounts, refunds, due_dates) = try_join!(
        repo::statement(db, enrollment_id),
        repo::fee_lines(db, enrollment_id),
        repo::statement_payments(db, enrollment_id),
        repo::discounts(db, enrollment_id),
        repo::refunds(db, enrollment_id),
        repo::statement_due_dates(db, enrollment_id),
    )?;
    let mut s = s.ok_or(AppError::NotFound)?;
    s.fees = fees;
    s.payments = payments;
    s.discounts = discounts;
    s.refunds = refunds;
    s.fees_centavos = s.fees.iter().map(|f| f.amount_centavos).sum();
    s.discount_centavos = s.discounts.iter().map(|d| d.amount_centavos).sum();
    s.refunded_centavos = s.refunds.iter().map(|r| r.amount_centavos).sum();
    s.total_centavos = s.fees_centavos - s.discount_centavos;
    let sum = |status: &str| {
        s.payments
            .iter()
            .filter(|p| p.status == status)
            .map(|p| p.amount_centavos)
            .sum::<i64>()
    };
    s.paid_centavos = sum("posted") + s.paid_before_centavos - s.refunded_centavos;
    s.pending_centavos = sum("pending");
    s.balance_centavos = s.total_centavos - s.paid_centavos;
    s.installments = installments(
        s.total_centavos,
        s.downpayment_centavos,
        s.enrollment_closes_on,
        &due_dates,
        s.paid_centavos,
        today(),
    );
    s.past_due_centavos = past_due(&s.installments);
    Ok(s)
}

pub async fn payment(app: &App, auth: &Auth, id: i64) -> Result<Payment> {
    check_payment_access(app, auth, id).await?;
    let mut p = repo::payment(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if p.batch_id.is_some() {
        p.batch = repo::batch_items(&app.db, id).await?;
    }
    Ok(p)
}

async fn check_payment_access(app: &App, auth: &Auth, id: i64) -> Result<()> {
    if auth.can("billing.view") || repo::is_payment_family(&app.db, auth.user.id, id).await? {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

// Due dates

async fn check_due_date(app: &App, school_year_id: i64, due_on: NaiveDate) -> Result<()> {
    let (starts, ends) = repo::school_year_range(&app.db, school_year_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if due_on < starts || due_on > ends {
        return Err(bad("The due date must fall within the school year"));
    }
    Ok(())
}

pub async fn add_due_date(app: &App, actor: &User, d: dto::NewDueDate) -> Result<i64> {
    check_due_date(app, d.school_year_id, d.due_on).await?;
    let id = repo::insert_due_date(&app.db, d.school_year_id, d.due_on).await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.due_date.add",
        &d.due_on.to_string(),
    )
    .await?;
    Ok(id)
}

pub async fn move_due_date(app: &App, actor: &User, id: i64, due_on: NaiveDate) -> Result<()> {
    let year = repo::school_year_of_due_date(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_due_date(app, year, due_on).await?;
    repo::update_due_date(&app.db, id, due_on).await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.due_date.move",
        &format!("{id} to {due_on}"),
    )
    .await?;
    Ok(())
}

pub async fn remove_due_date(app: &App, actor: &User, id: i64) -> Result<()> {
    if repo::delete_due_date(&app.db, id).await? == 0 {
        return Err(AppError::NotFound);
    }
    audit::insert(
        &app.db,
        actor.id,
        "billing.due_date.remove",
        &id.to_string(),
    )
    .await?;
    Ok(())
}

// Payments

fn check_amount(amount: i64, account: &repo::Account) -> Result<()> {
    if !(1..=crate::dto::setup::MAX_CENTAVOS).contains(&amount) {
        return Err(bad("Enter an amount greater than zero"));
    }
    let open = account.total_centavos - account.paid_centavos - account.pending_centavos;
    if amount > open {
        let waiting = if account.pending_centavos > 0 {
            format!(
                ", with {} still waiting for verification",
                peso(account.pending_centavos)
            )
        } else {
            String::new()
        };
        return Err(bad(format!(
            "This is more than the remaining balance of {}{waiting}",
            peso(open.max(0))
        )));
    }
    Ok(())
}

fn check_open(account: &repo::Account) -> Result<()> {
    // A withdrawn student may still owe the withdrawal charge.
    if !["registered", "enrolled", "withdrawn"].contains(&account.status.as_str()) {
        return Err(bad(
            "This registration is no longer active. Contact the Registrar.",
        ));
    }
    Ok(())
}

pub struct Upload {
    pub method: String,
    pub amount_centavos: i64,
    pub reference: String,
    /// The receipt. Required for QR and bank payments; optional for cash already paid at the window.
    pub file: Option<Vec<u8>>,
}

/// Checks the method and returns the trimmed reference number.
pub fn proof_reference<'a>(method: &str, reference: &'a str) -> Result<&'a str> {
    if !["qr", "bank"].contains(&method) {
        return Err(bad("Choose QR or bank transfer"));
    }
    let reference = reference.trim();
    if !(4..=60).contains(&reference.len()) {
        return Err(bad("Enter the reference number from your receipt"));
    }
    Ok(reference)
}

/// A family sends proof of a QR or bank payment, or says they already paid cash at
/// the window, for the Cashier to verify.
pub async fn submit(app: &App, user: &User, enrollment_id: i64, u: Upload) -> Result<i64> {
    let reference = if u.method == "onsite" {
        let note = u.reference.trim();
        if note.chars().count() > 60 {
            return Err(bad("Keep the receipt number or note to 60 characters"));
        }
        note
    } else {
        if u.file.is_none() {
            return Err(bad("Attach the receipt"));
        }
        proof_reference(&u.method, &u.reference)?
    };
    // Check the amount before uploading so a mistake does not store a file.
    let mut tx = app.db.begin().await?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_open(&account)?;
    check_amount(u.amount_centavos, &account)?;
    tx.rollback().await?;

    let file_id = match u.file {
        Some(file) => {
            Some(storage::put(app, file, &["application/pdf", "image/jpeg", "image/png"]).await?)
        }
        None => None,
    };
    let mut tx = app.db.begin().await?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_open(&account)?;
    check_amount(u.amount_centavos, &account)?;
    let id = repo::insert_payment(
        &mut tx,
        &repo::NewPayment {
            paid_for: repo::PaidFor::Enrollment(enrollment_id),
            method: &u.method,
            amount_centavos: u.amount_centavos,
            reference,
            receipt_file_id: file_id,
            submitted_by: user.id,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Cashier posts a verified payment and issues the official receipt. Moves a
/// Registered student to Enrolled once the downpayment is covered.
/// `received` is what the Cashier counted, when it is not what the family reported.
pub async fn post(app: &App, actor: &User, id: i64, received: Option<i64>) -> Result<i64> {
    let mut tx = app.db.begin().await?;
    let pending = repo::lock_pending(&mut tx, id)
        .await?
        .ok_or_else(|| bad("This payment was already verified or rejected"))?;
    let reported = pending.amount_centavos;
    let amount = received.unwrap_or(reported);
    let changed = amount != reported;
    if changed && pending.enrollment_id.is_none() {
        return Err(bad(
            "The amount can be changed only for school fees. Reject this one and ask for a new payment.",
        ));
    }
    if let Some(batch) = pending.batch_id {
        return documents::post_batch(app, actor, tx, batch).await;
    }
    if let Some(request) = pending.document_request_id {
        return documents::post_payment(app, actor, tx, id, request).await;
    }
    let enrollment_id = pending.enrollment_id.ok_or(AppError::NotFound)?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_open(&account)?;
    // It is already counted as pending, so take it out before checking the balance.
    let without_self = repo::Account {
        pending_centavos: account.pending_centavos - reported,
        ..account
    };
    check_amount(amount, &without_self)?;
    if changed {
        repo::set_amount(&mut tx, id, amount).await?;
    }
    let number = repo::next_receipt_number(&mut tx).await?;
    repo::post(&mut tx, id, actor.id, number).await?;
    let enrolled = settle(&mut tx, enrollment_id, &without_self, amount).await?;
    tx.commit().await?;
    if changed {
        audit::insert(
            &app.db,
            actor.id,
            "billing.payment.amount",
            &format!(
                "OR {number}: reported {}, received {}",
                peso(reported),
                peso(amount)
            ),
        )
        .await?;
    }
    after_posting(
        app,
        actor,
        enrollment_id,
        amount,
        number,
        enrolled,
        changed.then_some(reported),
    )
    .await?;
    Ok(number)
}

/// Cashier records cash paid at the window. Posted at once with a receipt.
pub async fn record_onsite(
    app: &App,
    actor: &User,
    enrollment_id: i64,
    o: dto::Onsite,
) -> Result<(i64, i64)> {
    let mut tx = app.db.begin().await?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_open(&account)?;
    // Pending uploads are not counted: the family may be paying in person instead.
    let cash = repo::Account {
        pending_centavos: 0,
        ..account
    };
    check_amount(o.amount_centavos, &cash)?;
    let id = repo::insert_payment(
        &mut tx,
        &repo::NewPayment {
            paid_for: repo::PaidFor::Enrollment(enrollment_id),
            method: "onsite",
            amount_centavos: o.amount_centavos,
            reference: o.reference.trim(),
            receipt_file_id: None,
            submitted_by: actor.id,
        },
    )
    .await?;
    let number = repo::next_receipt_number(&mut tx).await?;
    repo::post(&mut tx, id, actor.id, number).await?;
    let enrolled = settle(&mut tx, enrollment_id, &cash, o.amount_centavos).await?;
    tx.commit().await?;
    after_posting(
        app,
        actor,
        enrollment_id,
        o.amount_centavos,
        number,
        enrolled,
        None,
    )
    .await?;
    Ok((id, number))
}

async fn settle(
    tx: &mut sqlx::PgConnection,
    enrollment_id: i64,
    before: &repo::Account,
    amount: i64,
) -> Result<bool> {
    let covered =
        before.paid_centavos + amount >= before.downpayment_centavos.min(before.total_centavos);
    if before.status == "registered" && covered {
        repo::mark_enrolled(tx, enrollment_id).await?;
        return Ok(true);
    }
    Ok(false)
}

async fn after_posting(
    app: &App,
    actor: &User,
    enrollment_id: i64,
    amount: i64,
    number: i64,
    enrolled: bool,
    reported: Option<i64>,
) -> Result<()> {
    let s = statement(app, enrollment_id).await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.payment.post",
        &format!("OR {number}: {} for {}", peso(amount), s.student_name),
    )
    .await?;
    let mut text = format!(
        "{} was received for {} ({}). Official receipt no. {number}. Remaining balance {}.",
        peso(amount),
        s.student_name,
        s.school_year,
        peso(s.balance_centavos)
    );
    if let Some(reported) = reported {
        text += &format!(
            " You reported {}; the Cashier counted {}, so that is what was deducted.",
            peso(reported),
            peso(amount)
        );
    }
    if enrolled {
        text += " The downpayment is complete and the student is now enrolled.";
    }
    notify(
        app,
        enrollment_id,
        if enrolled {
            "Enrolled"
        } else {
            "Payment posted"
        },
        &text,
    )
    .await?;
    email::send(
        app,
        &s.guardian_email,
        "Payment received",
        format!("Hello {},\n\n{text}\n", s.guardian_name),
    )
    .await;
    Ok(())
}

pub async fn reject(app: &App, actor: &User, id: i64, reason: &str) -> Result<()> {
    let reason = reason.trim();
    if repo::reject(&app.db, id, actor.id, reason).await? == 0 {
        return Err(bad("This payment was already verified or rejected"));
    }
    let p = repo::payment(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.payment.reject",
        &format!("{id}: {reason}"),
    )
    .await?;
    let text = format!(
        "The {} payment for {} (reference {}) was not accepted. Reason: {reason}",
        peso(p.amount_centavos),
        p.student_name,
        p.reference
    );
    if p.batch_id.is_some() {
        let items = repo::batch_items(&app.db, id).await?;
        let names: Vec<&str> = items.iter().map(|i| i.document.as_str()).collect();
        let text = format!(
            "The {} payment for {} (reference {}) was not accepted. Reason: {reason}",
            peso(p.batch_total_centavos),
            names.join(", "),
            p.reference
        );
        for item in &items {
            documents::notify(app, item.document_request_id, "Payment not accepted", &text).await?;
        }
        return Ok(());
    }
    if let Some(request) = p.document_request_id {
        return documents::notify(app, request, "Payment not accepted", &text).await;
    }
    let enrollment_id = p.enrollment_id.ok_or(AppError::NotFound)?;
    notify(app, enrollment_id, "Payment not accepted", &text).await?;
    let s = repo::statement(&app.db, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    email::send(
        app,
        &s.guardian_email,
        "Payment not accepted",
        format!("Hello {},\n\n{text}\n", s.guardian_name),
    )
    .await;
    Ok(())
}

async fn notify(app: &App, enrollment_id: i64, title: &str, body: &str) -> Result<()> {
    for user in repo::family_user_ids(&app.db, enrollment_id).await? {
        notifications::insert(&app.db, user, title, body).await?;
    }
    Ok(())
}

pub async fn file(app: &App, auth: &Auth, payment_id: i64) -> Result<storage::File> {
    check_payment_access(app, auth, payment_id).await?;
    let file_id = repo::payment_file_id(&app.db, payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    storage::get(app, file_id).await
}

// Payment details

pub async fn set_details(app: &App, actor: &User, d: dto::PaymentDetails) -> Result<()> {
    repo::set_payment_details(
        &app.db,
        d.bank_name.trim(),
        d.bank_account_name.trim(),
        d.bank_account_number.trim(),
    )
    .await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.payment_details",
        d.bank_name.trim(),
    )
    .await?;
    Ok(())
}

pub async fn set_qr(app: &App, actor: &User, bytes: Option<Vec<u8>>) -> Result<()> {
    let id = match bytes {
        Some(b) => Some(storage::put(app, b, &["image/jpeg", "image/png"]).await?),
        None => None,
    };
    repo::set_qr(&app.db, id).await?;
    let action = if id.is_some() {
        "billing.qr.upload"
    } else {
        "billing.qr.remove"
    };
    audit::insert(&app.db, actor.id, action, "").await?;
    Ok(())
}

pub async fn details(app: &App) -> Result<PaymentDetails> {
    Ok(repo::payment_details(&app.db).await?)
}

// Receipts

pub async fn set_receipt_settings(app: &App, actor: &User, r: dto::ReceiptSettings) -> Result<()> {
    repo::set_receipt_settings(
        &app.db,
        r.receipt_title.trim(),
        r.receipt_tin.trim(),
        r.receipt_header.trim(),
        r.receipt_footer.trim(),
    )
    .await?;
    let current = repo::payment_details(&app.db).await?.next_receipt_number;
    if r.next_receipt_number != current
        && repo::set_next_receipt_number(&app.db, r.next_receipt_number).await? == 0
    {
        return Err(bad(format!(
            "Receipts up to no. {} are already issued. The next number must be {current} or higher.",
            current - 1
        )));
    }
    audit::insert(
        &app.db,
        actor.id,
        "billing.receipt_settings",
        &format!("next no. {}", r.next_receipt_number),
    )
    .await?;
    Ok(())
}

// Scholarships, discounts and refunds

pub async fn add_discount(
    app: &App,
    actor: &User,
    enrollment_id: i64,
    d: dto::NewDiscount,
) -> Result<()> {
    let mut tx = app.db.begin().await?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if account.amount_check(d.amount_centavos).is_err() {
        return Err(bad("Enter an amount greater than zero"));
    }
    if d.amount_centavos > account.total_centavos {
        return Err(bad(format!(
            "Discounts cannot be more than the fees. At most {} is left to discount.",
            peso(account.total_centavos)
        )));
    }
    repo::insert_discount(
        &mut tx,
        enrollment_id,
        d.name.trim(),
        d.amount_centavos,
        actor.id,
    )
    .await?;
    // A full scholarship, or one that covers what is left of the downpayment, completes enrollment.
    let after = repo::Account {
        total_centavos: account.total_centavos - d.amount_centavos,
        ..account
    };
    let enrolled = settle(&mut tx, enrollment_id, &after, 0).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.discount.add",
        &format!(
            "enrollment {enrollment_id}: {} {}",
            d.name.trim(),
            peso(d.amount_centavos)
        ),
    )
    .await?;
    let s = statement(app, enrollment_id).await?;
    let mut text = format!(
        "{} ({}) was applied to the account of {}. New balance {}.",
        d.name.trim(),
        peso(d.amount_centavos),
        s.student_name,
        peso(s.balance_centavos)
    );
    if enrolled {
        text += " The student is now enrolled.";
    }
    notify(app, enrollment_id, "Discount applied", &text).await?;
    Ok(())
}

pub async fn remove_discount(app: &App, actor: &User, id: i64) -> Result<()> {
    let d = repo::discount(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let mut tx = app.db.begin().await?;
    repo::lock_account(&mut tx, d.enrollment_id).await?;
    repo::delete_discount(&mut tx, id).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.discount.remove",
        &format!(
            "enrollment {}: {} {}",
            d.enrollment_id,
            d.name,
            peso(d.amount_centavos)
        ),
    )
    .await?;
    Ok(())
}

/// Money paid back to the family, for example after a withdrawal.
pub async fn refund(app: &App, actor: &User, enrollment_id: i64, r: dto::NewRefund) -> Result<()> {
    let mut tx = app.db.begin().await?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    account.amount_check(r.amount_centavos)?;
    // Only money paid above what is owed goes back; a discount or withdrawal creates that credit.
    // A dropped registration owes nothing, so everything paid on it can go back.
    let owed = if account.status == "dropped" {
        0
    } else {
        account.total_centavos
    };
    let credit = account.paid_centavos - owed;
    if r.amount_centavos > credit {
        return Err(bad(if credit > 0 {
            format!(
                "Only the {} paid above the amount due can be refunded",
                peso(credit)
            )
        } else {
            "Nothing was paid above the amount due, so there is nothing to refund".to_owned()
        }));
    }
    repo::insert_refund(
        &mut tx,
        enrollment_id,
        r.amount_centavos,
        r.reason.trim(),
        actor.id,
    )
    .await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "billing.refund",
        &format!(
            "enrollment {enrollment_id}: {} {}",
            peso(r.amount_centavos),
            r.reason.trim()
        ),
    )
    .await?;
    let s = statement(app, enrollment_id).await?;
    let text = format!(
        "A refund of {} was recorded for {}. Reason: {}",
        peso(r.amount_centavos),
        s.student_name,
        r.reason.trim()
    );
    notify(app, enrollment_id, "Refund recorded", &text).await?;
    Ok(())
}

// Withdrawal and the refund policy

/// Percent of the amount due the school keeps when a student withdraws on
/// `withdrawn_on`, with classes starting on `classes_start`.
pub fn withdrawal_charge_pct(
    withdrawn_on: NaiveDate,
    classes_start: NaiveDate,
    policy: &RefundPolicy,
) -> i16 {
    match (withdrawn_on - classes_start).num_days() {
        ..0 => policy.before,
        0..=6 => policy.week1,
        7..=13 => policy.week2,
        _ => 100,
    }
}

pub struct RefundPolicy {
    pub before: i16,
    pub week1: i16,
    pub week2: i16,
}

pub async fn set_refund_policy(app: &App, actor: &User, p: dto::RefundPolicy) -> Result<()> {
    repo::set_refund_policy(&app.db, p.before_pct, p.week1_pct, p.week2_pct).await?;
    let detail = format!(
        "before {}%, week 1 {}%, week 2 {}%",
        p.before_pct, p.week1_pct, p.week2_pct
    );
    audit::insert(&app.db, actor.id, "billing.refund_policy", &detail).await?;
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Withdrawal {
    pub charge_pct: i16,
    pub charge_centavos: i64,
    /// Positive: owed to the family. Negative: still owed to the school.
    pub refundable_centavos: i64,
}

/// Withdraws a registered or enrolled student and releases the slot. The
/// school keeps the share of the amount due set by the refund policy; the rest
/// is written off, so anything paid above the charge shows as a refund due.
pub async fn withdraw(
    app: &App,
    actor: &User,
    enrollment_id: i64,
    w: dto::Withdraw,
) -> Result<Withdrawal> {
    let reason = w.reason.trim();
    if w.withdrawn_on > today() {
        return Err(bad("The withdrawal date cannot be in the future"));
    }
    let details = repo::payment_details(&app.db).await?;
    let policy = RefundPolicy {
        before: details.refund_charge_before_pct,
        week1: details.refund_charge_week1_pct,
        week2: details.refund_charge_week2_pct,
    };
    let mut tx = app.db.begin().await?;
    let account = repo::lock_account(&mut tx, enrollment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !["registered", "enrolled"].contains(&account.status.as_str()) {
        return Err(bad(
            "Only a registered or enrolled student can be withdrawn",
        ));
    }
    let classes_start = repo::classes_start(&mut tx, enrollment_id).await?;
    let pct = withdrawal_charge_pct(w.withdrawn_on, classes_start, &policy);
    let charge = account.total_centavos * i64::from(pct) / 100;
    let written_off = account.total_centavos - charge;
    if written_off > 0 {
        let name = format!(
            "Withdrawal on {}: {pct}% of the amount due charged under the refund policy",
            w.withdrawn_on.format("%b %-d, %Y")
        );
        repo::insert_discount(&mut tx, enrollment_id, &name, written_off, actor.id).await?;
    }
    repo::mark_withdrawn(&mut tx, enrollment_id, w.withdrawn_on, reason, actor.id).await?;
    tx.commit().await?;

    let refundable = account.paid_centavos - charge;
    let s = statement(app, enrollment_id).await?;
    audit::insert(
        &app.db,
        actor.id,
        "enrollment.withdraw",
        &format!(
            "{} on {}: charged {pct}% ({})",
            s.student_name,
            w.withdrawn_on,
            peso(charge)
        ),
    )
    .await?;
    let money = match refundable {
        r if r > 0 => format!(
            "{} will be refunded. The Cashier will contact you.",
            peso(r)
        ),
        r if r < 0 => format!("{} is still owed to the school.", peso(-r)),
        _ => "Nothing is owed and nothing is refunded.".to_owned(),
    };
    let text = format!(
        "{} was withdrawn from {} on {}. Under the refund policy the school keeps {pct}% of the amount due ({}). {money}",
        s.student_name,
        s.school_year,
        w.withdrawn_on.format("%B %-d, %Y"),
        peso(charge)
    );
    notify(app, enrollment_id, "Withdrawal recorded", &text).await?;
    email::send(
        app,
        &s.guardian_email,
        "Withdrawal recorded",
        format!("Hello {},\n\n{text}\n", s.guardian_name),
    )
    .await;
    Ok(Withdrawal {
        charge_pct: pct,
        charge_centavos: charge,
        refundable_centavos: refundable,
    })
}

// Reminders

const REMIND_DAYS_BEFORE: i64 = 3;

/// Which reminder an unpaid installment due on `due_on` needs today, if any:
/// one in the 3 days before, and one past-due notice within a week after.
pub fn reminder_kind(due_on: NaiveDate, today: NaiveDate) -> Option<&'static str> {
    let days = (due_on - today).num_days();
    match days {
        0..=REMIND_DAYS_BEFORE => Some("upcoming"),
        -7..=-1 => Some("past_due"),
        _ => None,
    }
}

/// Sends due-date reminders and past-due notices. Safe to run often: each is sent once.
pub async fn send_reminders(app: &App) -> Result<usize> {
    let today = today();
    let from = today - chrono::Duration::days(7);
    let to = today + chrono::Duration::days(REMIND_DAYS_BEFORE);
    let mut sent = 0;
    for enrollment_id in repo::enrollments_due_between(&app.db, from, to).await? {
        let s = statement(app, enrollment_id).await?;
        for i in &s.installments {
            let (Some(due_on), true) = (i.due_on, i.paid_centavos < i.amount_centavos) else {
                continue;
            };
            let Some(kind) = reminder_kind(due_on, today) else {
                continue;
            };
            if !repo::mark_reminded(&app.db, enrollment_id, due_on, kind).await? {
                continue;
            }
            let owed = peso(i.amount_centavos - i.paid_centavos);
            let (title, text) = if kind == "upcoming" {
                (
                    "Payment due soon",
                    format!(
                        "{owed} for {} of {} is due on {}.",
                        i.label.to_lowercase(),
                        s.student_name,
                        due_on.format("%B %-d, %Y")
                    ),
                )
            } else {
                (
                    "Payment past due",
                    format!(
                        "{owed} for {} of {} was due on {} and is not yet paid.",
                        i.label.to_lowercase(),
                        s.student_name,
                        due_on.format("%B %-d, %Y")
                    ),
                )
            };
            notify(app, enrollment_id, title, &text).await?;
            let body = format!(
                "Hello {},\n\n{text}\n\nSign in to see the statement of account and pay by QR, bank transfer or at the Cashier:\n{}/statements/{enrollment_id}\n\nIgnore this message if you have already paid.\n",
                s.guardian_name, app.config.app_url
            );
            email::send(app, &s.guardian_email, title, body).await;
            sent += 1;
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn peso_groups_thousands() {
        assert_eq!(peso(0), "PHP 0.00");
        assert_eq!(peso(7), "PHP 0.07");
        assert_eq!(peso(500000), "PHP 5,000.00");
        assert_eq!(peso(123456789), "PHP 1,234,567.89");
    }

    #[test]
    fn splits_the_balance_and_applies_payments_in_order() {
        let dates = [d("2026-08-15"), d("2026-10-15"), d("2026-12-15")];
        // 25,000.50 total, 5,000 down: 20,000.50 over three dates.
        let plan = installments(
            2500050,
            500000,
            Some(d("2026-06-30")),
            &dates,
            0,
            d("2026-07-01"),
        );
        let amounts: Vec<_> = plan.iter().map(|i| i.amount_centavos).collect();
        assert_eq!(amounts, [500000, 666683, 666683, 666684]);
        assert_eq!(amounts.iter().sum::<i64>(), 2500050);
        assert!(plan[0].past_due, "downpayment unpaid after its due date");
        assert!(!plan[1].past_due);

        // 8,000 paid: the downpayment in full, then 3,000 toward the first installment.
        let plan = installments(2500050, 500000, None, &dates, 800000, d("2026-09-01"));
        assert_eq!(plan[0].paid_centavos, 500000);
        assert_eq!(plan[1].paid_centavos, 300000);
        assert!(plan[1].past_due);
        assert_eq!(plan[2].paid_centavos, 0);
        assert!(!plan[2].past_due);
    }

    #[test]
    fn reminders_go_out_before_and_shortly_after_the_due_date() {
        let due = d("2026-08-15");
        assert_eq!(reminder_kind(due, d("2026-08-11")), None);
        assert_eq!(reminder_kind(due, d("2026-08-12")), Some("upcoming"));
        assert_eq!(reminder_kind(due, d("2026-08-15")), Some("upcoming"));
        assert_eq!(reminder_kind(due, d("2026-08-16")), Some("past_due"));
        assert_eq!(reminder_kind(due, d("2026-08-22")), Some("past_due"));
        assert_eq!(reminder_kind(due, d("2026-08-23")), None);
    }

    #[test]
    fn withdrawal_charge_follows_the_policy() {
        let policy = RefundPolicy {
            before: 0,
            week1: 10,
            week2: 20,
        };
        let start = d("2026-06-08");
        assert_eq!(withdrawal_charge_pct(d("2026-06-01"), start, &policy), 0);
        assert_eq!(withdrawal_charge_pct(d("2026-06-08"), start, &policy), 10);
        assert_eq!(withdrawal_charge_pct(d("2026-06-14"), start, &policy), 10);
        assert_eq!(withdrawal_charge_pct(d("2026-06-15"), start, &policy), 20);
        assert_eq!(withdrawal_charge_pct(d("2026-06-21"), start, &policy), 20);
        assert_eq!(withdrawal_charge_pct(d("2026-06-22"), start, &policy), 100);
    }

    #[test]
    fn small_totals_and_missing_dates() {
        let plan = installments(300000, 500000, None, &[], 0, d("2026-07-01"));
        assert_eq!(
            plan.len(),
            1,
            "a total under the downpayment is one payment"
        );
        assert_eq!(plan[0].amount_centavos, 300000);
        let plan = installments(1000000, 500000, None, &[], 0, d("2026-07-01"));
        assert_eq!(plan[1].label, "Balance");
        assert_eq!(plan[1].due_on, None);
    }
}
