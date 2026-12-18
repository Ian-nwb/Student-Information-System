use chrono::NaiveDate;
use sqlx::{PgConnection, PgPool};

use crate::models::billing::{
    BatchItem, Discount, DueDate, FeeLine, Payment, PaymentDetails, Refund, Statement, StatementRow,
};

const NAME: &str = "s.last_name || ', ' || s.first_name || CASE WHEN s.middle_name = '' THEN '' ELSE ' ' || s.middle_name END";

// Due dates

pub async fn due_dates(db: &PgPool, school_year_id: i64) -> sqlx::Result<Vec<DueDate>> {
    sqlx::query_as("SELECT id, school_year_id, due_on FROM due_dates WHERE school_year_id = $1 ORDER BY due_on")
        .bind(school_year_id)
        .fetch_all(db)
        .await
}

pub async fn insert_due_date(
    db: &PgPool,
    school_year_id: i64,
    due_on: NaiveDate,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO due_dates (school_year_id, due_on) VALUES ($1, $2) RETURNING id",
    )
    .bind(school_year_id)
    .bind(due_on)
    .fetch_one(db)
    .await
}

pub async fn update_due_date(db: &PgPool, id: i64, due_on: NaiveDate) -> sqlx::Result<u64> {
    let done = sqlx::query("UPDATE due_dates SET due_on = $2 WHERE id = $1")
        .bind(id)
        .bind(due_on)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}

pub async fn delete_due_date(db: &PgPool, id: i64) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM due_dates WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}

pub async fn school_year_of_due_date(db: &PgPool, id: i64) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT school_year_id FROM due_dates WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
}

/// The school year's first and last day.
pub async fn school_year_range(
    db: &PgPool,
    id: i64,
) -> sqlx::Result<Option<(NaiveDate, NaiveDate)>> {
    sqlx::query_as("SELECT starts_on, ends_on FROM school_years WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
}

// Assessment at registration

/// Copies the grade level's fee schedule onto the enrollment. Returns the number of fee lines.
pub async fn assess(tx: &mut PgConnection, enrollment_id: i64) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "INSERT INTO enrollment_fees (enrollment_id, name, amount_centavos) \
         SELECT e.id, f.name, f.amount_centavos FROM enrollments e JOIN fee_items f \
         ON f.school_year_id = e.school_year_id AND f.grade_level_id = e.grade_level_id WHERE e.id = $1 ORDER BY f.id",
    )
    .bind(enrollment_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE enrollments e SET downpayment_centavos = y.downpayment_centavos FROM school_years y \
         WHERE y.id = e.school_year_id AND e.id = $1",
    )
    .bind(enrollment_id)
    .execute(tx)
    .await?;
    Ok(done.rows_affected())
}

// Statements

pub async fn statement(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Option<Statement>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id AS enrollment_id, s.id AS student_id, {NAME} AS student_name, s.student_number, \
         y.name AS school_year, g.name AS grade_level, e.strand, sec.name AS section, e.status, e.guardian_name, \
         e.guardian_email, e.downpayment_centavos, e.paid_before_centavos, e.withdrawn_on, e.withdrawal_reason, y.enrollment_closes_on \
         FROM enrollments e JOIN students s ON s.id = e.student_id JOIN school_years y ON y.id = e.school_year_id \
         JOIN grade_levels g ON g.id = e.grade_level_id LEFT JOIN sections sec ON sec.id = e.section_id \
         WHERE e.id = $1 AND e.downpayment_centavos IS NOT NULL"
    )))
    .bind(enrollment_id)
    .fetch_optional(db)
    .await
}

pub async fn fee_lines(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<FeeLine>> {
    sqlx::query_as(
        "SELECT name, amount_centavos FROM enrollment_fees WHERE enrollment_id = $1 ORDER BY id",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

pub async fn statement_due_dates(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<NaiveDate>> {
    sqlx::query_scalar(
        "SELECT d.due_on FROM due_dates d JOIN enrollments e ON e.school_year_id = d.school_year_id \
         WHERE e.id = $1 ORDER BY d.due_on",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

/// total is the fees less discounts; paid is posted payments less refunds.
pub const TOTALS: &str = "coalesce((SELECT sum(amount_centavos) FROM enrollment_fees f WHERE f.enrollment_id = e.id), 0)::bigint AS fees_centavos, \
     (coalesce((SELECT sum(amount_centavos) FROM enrollment_fees f WHERE f.enrollment_id = e.id), 0) \
      - coalesce((SELECT sum(amount_centavos) FROM enrollment_discounts d WHERE d.enrollment_id = e.id), 0))::bigint AS total_centavos, \
     (coalesce((SELECT sum(amount_centavos) FROM payments p WHERE p.enrollment_id = e.id AND p.status = 'posted'), 0) + e.paid_before_centavos \
      - coalesce((SELECT sum(amount_centavos) FROM refunds r WHERE r.enrollment_id = e.id), 0))::bigint AS paid_centavos, \
     coalesce((SELECT sum(amount_centavos) FROM payments p WHERE p.enrollment_id = e.id AND p.status = 'pending'), 0)::bigint AS pending_centavos";

#[derive(sqlx::FromRow)]
pub struct Balance {
    pub enrollment_id: i64,
    pub total_centavos: i64,
    pub paid_centavos: i64,
    pub downpayment_centavos: i64,
    pub enrollment_closes_on: Option<NaiveDate>,
    pub due_dates: Vec<NaiveDate>,
}

/// What the balances of every statement of these students are computed from.
pub async fn balances(db: &PgPool, student_ids: &[i64]) -> sqlx::Result<Vec<Balance>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id AS enrollment_id, {TOTALS}, e.downpayment_centavos, y.enrollment_closes_on, \
         ARRAY(SELECT d.due_on FROM due_dates d WHERE d.school_year_id = e.school_year_id ORDER BY d.due_on) AS due_dates \
         FROM enrollments e JOIN school_years y ON y.id = e.school_year_id \
         WHERE e.student_id = ANY($1) AND e.downpayment_centavos IS NOT NULL"
    )))
    .bind(student_ids)
    .fetch_all(db)
    .await
}

pub async fn statements(
    db: &PgPool,
    school_year_id: i64,
    q: &str,
    unpaid: bool,
    sort: &str,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<StatementRow>, i64)> {
    let order = super::order_by(
        sort,
        &[
            ("student", "last_name; first_name"),
            ("number", "student_number"),
            ("grade", "grade_level_id; section"),
            ("status", "status"),
            ("total", "total_centavos"),
            ("paid", "paid_centavos"),
            ("balance", "total_centavos - paid_centavos"),
        ],
        "last_name, first_name, enrollment_id",
        "enrollment_id",
    );
    let inner = format!(
        "SELECT e.id AS enrollment_id, {NAME} AS student_name, s.student_number, g.name AS grade_level, \
         sec.name AS section, e.status, {TOTALS}, s.last_name, s.first_name, e.grade_level_id \
         FROM enrollments e JOIN students s ON s.id = e.student_id JOIN grade_levels g ON g.id = e.grade_level_id \
         LEFT JOIN sections sec ON sec.id = e.section_id \
         WHERE e.school_year_id = $1 AND e.status IN ('registered', 'enrolled') \
         AND ($2 = '' OR s.last_name || ' ' || s.first_name ILIKE '%' || $2 || '%' OR s.student_number = $2 OR s.lrn = $2)"
    );
    let filter = "WHERE NOT $3 OR paid_centavos < total_centavos";
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * FROM ({inner}) t {filter} ORDER BY {order} LIMIT $4 OFFSET $5"
    )))
    .bind(school_year_id)
    .bind(q)
    .bind(unpaid)
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM ({inner}) t {filter}"
    )))
    .bind(school_year_id)
    .bind(q)
    .bind(unpaid)
    .fetch_one(db)
    .await?;
    Ok((rows, total))
}

// Payments

const PAYMENT: &str = "SELECT p.id, p.enrollment_id, p.document_request_id, t.name AS document, s.first_name || ' ' || s.last_name AS student_name, s.student_number, \
     g.name AS grade_level, y.name AS school_year, p.method, p.amount_centavos, p.reference, \
     p.receipt_file_id IS NOT NULL AS has_file, p.status, p.rejection_reason, sb.full_name AS submitted_by, \
     p.submitted_at, db.full_name AS decided_by, p.decided_at, p.receipt_number, p.batch_id, \
     (SELECT count(*) FROM payments b WHERE b.batch_key = p.batch_key) AS batch_size, \
     (SELECT sum(b.amount_centavos)::bigint FROM payments b WHERE b.batch_key = p.batch_key) AS batch_total_centavos \
     FROM payments p LEFT JOIN enrollments e ON e.id = p.enrollment_id \
     LEFT JOIN grade_levels g ON g.id = e.grade_level_id LEFT JOIN school_years y ON y.id = e.school_year_id \
     LEFT JOIN document_requests r ON r.id = p.document_request_id LEFT JOIN document_types t ON t.id = r.document_type_id \
     JOIN students s ON s.id = coalesce(e.student_id, r.student_id) \
     LEFT JOIN users sb ON sb.id = p.submitted_by LEFT JOIN users db ON db.id = p.decided_by";

pub async fn payment(db: &PgPool, id: i64) -> sqlx::Result<Option<Payment>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PAYMENT} WHERE p.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn statement_payments(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<Payment>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PAYMENT} WHERE p.enrollment_id = $1 ORDER BY p.submitted_at DESC, p.id DESC"
    )))
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

pub async fn request_payments(db: &PgPool, request_id: i64) -> sqlx::Result<Vec<Payment>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PAYMENT} WHERE p.document_request_id = $1 ORDER BY p.id DESC"
    )))
    .bind(request_id)
    .fetch_all(db)
    .await
}

pub async fn payments(
    db: &PgPool,
    status: &str,
    sort: &str,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<Payment>, i64)> {
    // Oldest first while waiting, so the queue is worked in order; newest first otherwise.
    let default = if status == "pending" {
        "p.submitted_at, p.id"
    } else {
        "coalesce(p.decided_at, p.submitted_at) DESC, p.id DESC"
    };
    let order = super::order_by(
        sort,
        &[
            ("sent", "p.submitted_at"),
            ("student", "s.last_name; s.first_name"),
            ("method", "p.method"),
            ("reference", "p.reference"),
            (
                "amount",
                "coalesce((SELECT sum(b.amount_centavos) FROM payments b WHERE b.batch_key = p.batch_key), p.amount_centavos)",
            ),
            ("status", "p.status"),
            ("receipt", "p.receipt_number"),
        ],
        default,
        "p.id DESC",
    );
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PAYMENT} WHERE ($1 = '' OR p.status = $1) AND p.batch_key = p.id ORDER BY {order} LIMIT $2 OFFSET $3"
    )))
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(
        "SELECT count(*) FROM payments p WHERE ($1 = '' OR p.status = $1) AND p.batch_key = p.id",
    )
    .bind(status)
    .fetch_one(db)
    .await?;
    Ok((rows, total))
}

/// The requests paid together with this payment, itself included. Empty when it is alone.
pub async fn batch_items(db: &PgPool, payment_id: i64) -> sqlx::Result<Vec<BatchItem>> {
    sqlx::query_as(
        "SELECT b.id AS payment_id, r.id AS document_request_id, t.name AS document, \
         s.first_name || ' ' || s.last_name AS student_name, b.amount_centavos \
         FROM payments p JOIN payments b ON b.batch_id = p.batch_id JOIN document_requests r ON r.id = b.document_request_id \
         JOIN document_types t ON t.id = r.document_type_id JOIN students s ON s.id = r.student_id \
         WHERE p.id = $1 ORDER BY b.id",
    )
    .bind(payment_id)
    .fetch_all(db)
    .await
}

/// Ties payments to the batch of the first.
pub async fn set_batch(tx: &mut PgConnection, ids: &[i64]) -> sqlx::Result<()> {
    sqlx::query("UPDATE payments SET batch_id = $2 WHERE id = ANY($1)")
        .bind(ids)
        .bind(ids[0])
        .execute(tx)
        .await?;
    Ok(())
}

/// Pending payments of a batch, locked, with their requests. Oldest first.
pub async fn lock_batch(tx: &mut PgConnection, batch_id: i64) -> sqlx::Result<Vec<(i64, i64)>> {
    sqlx::query_as(
        "SELECT id, document_request_id FROM payments WHERE batch_id = $1 AND status = 'pending' ORDER BY id FOR UPDATE",
    )
    .bind(batch_id)
    .fetch_all(tx)
    .await
}

pub async fn payment_file_id(db: &PgPool, id: i64) -> sqlx::Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("SELECT receipt_file_id FROM payments WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?
            .flatten(),
    )
}

/// Whether the payment is for this user or their child. One for a graduate's
/// request is not: it was made outside the portal.
pub async fn is_payment_family(db: &PgPool, user_id: i64, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM payments p LEFT JOIN enrollments e ON e.id = p.enrollment_id \
         LEFT JOIN document_requests r ON r.id = p.document_request_id AND r.requested_by IS NOT NULL \
         JOIN students s ON s.id = coalesce(e.student_id, r.student_id) WHERE p.id = $2 AND (s.user_id = $1 \
         OR EXISTS (SELECT 1 FROM student_guardians g WHERE g.student_id = s.id AND g.user_id = $1)))",
    )
    .bind(user_id)
    .bind(id)
    .fetch_one(db)
    .await
}

#[derive(sqlx::FromRow)]
pub struct Account {
    pub status: String,
    pub downpayment_centavos: i64,
    pub total_centavos: i64,
    pub paid_centavos: i64,
    pub pending_centavos: i64,
}

impl Account {
    /// The amount is a positive, sane number of centavos.
    pub fn amount_check(&self, amount: i64) -> crate::error::Result<()> {
        if (1..=crate::dto::setup::MAX_CENTAVOS).contains(&amount) {
            Ok(())
        } else {
            Err(crate::error::AppError::BadRequest(
                "Enter an amount greater than zero".into(),
            ))
        }
    }
}

/// Locks the enrollment, then reads its totals. Two statements, because a query
/// that waits for a lock still reads payments as they were before the wait.
pub async fn lock_account(
    tx: &mut PgConnection,
    enrollment_id: i64,
) -> sqlx::Result<Option<Account>> {
    sqlx::query("SELECT 1 FROM enrollments WHERE id = $1 FOR UPDATE")
        .bind(enrollment_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.status, e.downpayment_centavos, {TOTALS} FROM enrollments e \
         WHERE e.id = $1 AND e.downpayment_centavos IS NOT NULL"
    )))
    .bind(enrollment_id)
    .fetch_optional(tx)
    .await
}

#[derive(Clone, Copy)]
pub enum PaidFor {
    Enrollment(i64),
    DocumentRequest(i64),
}

pub struct NewPayment<'a> {
    pub paid_for: PaidFor,
    pub method: &'a str,
    pub amount_centavos: i64,
    pub reference: &'a str,
    pub receipt_file_id: Option<i64>,
    pub submitted_by: i64,
}

pub async fn insert_payment(tx: &mut PgConnection, p: &NewPayment<'_>) -> sqlx::Result<i64> {
    let (enrollment_id, document_request_id) = match p.paid_for {
        PaidFor::Enrollment(id) => (Some(id), None),
        PaidFor::DocumentRequest(id) => (None, Some(id)),
    };
    sqlx::query_scalar(
        "INSERT INTO payments (enrollment_id, document_request_id, method, amount_centavos, reference, receipt_file_id, \
         submitted_by) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(enrollment_id)
    .bind(document_request_id)
    .bind(p.method)
    .bind(p.amount_centavos)
    .bind(p.reference)
    .bind(p.receipt_file_id)
    .bind(p.submitted_by)
    .fetch_one(tx)
    .await
}

#[derive(sqlx::FromRow)]
pub struct Pending {
    pub batch_id: Option<i64>,
    pub enrollment_id: Option<i64>,
    pub document_request_id: Option<i64>,
    pub amount_centavos: i64,
}

pub async fn lock_pending(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<Pending>> {
    sqlx::query_as("SELECT batch_id, enrollment_id, document_request_id, amount_centavos FROM payments WHERE id = $1 AND status = 'pending' FOR UPDATE")
        .bind(id)
        .fetch_optional(tx)
        .await
}

/// The amount the Cashier actually received, before posting.
pub async fn set_amount(tx: &mut PgConnection, id: i64, amount: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE payments SET amount_centavos = $2 WHERE id = $1 AND status = 'pending'")
        .bind(id)
        .bind(amount)
        .execute(tx)
        .await?;
    Ok(())
}

/// The next official receipt number. The counter row stays locked until the
/// transaction ends, so numbers have no gaps and no repeats.
pub async fn next_receipt_number(tx: &mut PgConnection) -> sqlx::Result<i64> {
    sqlx::query_scalar("UPDATE settings SET last_receipt_number = last_receipt_number + 1 RETURNING last_receipt_number")
        .fetch_one(tx)
        .await
}

pub async fn post(
    tx: &mut PgConnection,
    id: i64,
    by: i64,
    receipt_number: i64,
) -> sqlx::Result<()> {
    // The number is taken by this payment, or shared with the rest of its batch.
    sqlx::query("INSERT INTO receipts (number, batch_key) SELECT $2, batch_key FROM payments WHERE id = $1 ON CONFLICT (number) DO NOTHING")
        .bind(id)
        .bind(receipt_number)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE payments SET status = 'posted', decided_by = $2, decided_at = now(), receipt_number = $3 WHERE id = $1")
        .bind(id)
        .bind(by)
        .bind(receipt_number)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn reject(db: &PgPool, id: i64, by: i64, reason: &str) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE payments SET status = 'rejected', decided_by = $2, decided_at = now(), rejection_reason = $3 \
         WHERE batch_key = (SELECT batch_key FROM payments WHERE id = $1) AND status = 'pending'",
    )
    .bind(id)
    .bind(by)
    .bind(reason)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

pub async fn mark_enrolled(tx: &mut PgConnection, enrollment_id: i64) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE enrollments SET status = 'enrolled' WHERE id = $1 AND status = 'registered'",
    )
    .bind(enrollment_id)
    .execute(tx)
    .await?;
    Ok(())
}

/// The student's own account and the guardians', for notifications.
pub async fn family_user_ids(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT s.user_id FROM enrollments e JOIN students s ON s.id = e.student_id WHERE e.id = $1 AND s.user_id IS NOT NULL \
         UNION SELECT g.user_id FROM enrollments e JOIN student_guardians g ON g.student_id = e.student_id WHERE e.id = $1",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

/// Email addresses of the learner's family: the guardian on the enrollment and the parent accounts.
pub async fn family_emails(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT DISTINCT lower(trim(email)) FROM (SELECT e.guardian_email AS email FROM enrollments e WHERE e.id = $1 \
         UNION SELECT u.email FROM enrollments e JOIN student_guardians g ON g.student_id = e.student_id \
         JOIN users u ON u.id = g.user_id AND u.active WHERE e.id = $1) f WHERE email LIKE '%_@_%' ORDER BY 1",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

pub async fn is_family(db: &PgPool, user_id: i64, enrollment_id: i64) -> sqlx::Result<bool> {
    Ok(family_user_ids(db, enrollment_id).await?.contains(&user_id))
}

// Payment details

pub async fn payment_details(db: &PgPool) -> sqlx::Result<PaymentDetails> {
    sqlx::query_as(
        "SELECT bank_name, bank_account_name, bank_account_number, payment_qr_file_id IS NOT NULL AS has_qr, \
         receipt_title, receipt_tin, receipt_header, receipt_footer, last_receipt_number + 1 AS next_receipt_number, \
         refund_charge_before_pct, refund_charge_week1_pct, refund_charge_week2_pct FROM settings",
    )
    .fetch_one(db)
    .await
}

pub async fn set_payment_details(
    db: &PgPool,
    bank: &str,
    name: &str,
    number: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE settings SET bank_name = $1, bank_account_name = $2, bank_account_number = $3",
    )
    .bind(bank)
    .bind(name)
    .bind(number)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_qr(db: &PgPool, file_id: Option<i64>) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET payment_qr_file_id = $1")
        .bind(file_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn qr_file_id(db: &PgPool) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT payment_qr_file_id FROM settings")
        .fetch_one(db)
        .await
}

pub async fn set_receipt_settings(
    db: &PgPool,
    title: &str,
    tin: &str,
    header: &str,
    footer: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET receipt_title = $1, receipt_tin = $2, receipt_header = $3, receipt_footer = $4")
        .bind(title)
        .bind(tin)
        .bind(header)
        .bind(footer)
        .execute(db)
        .await?;
    Ok(())
}

/// Moves the receipt series forward, for example to the start of a new BIR-approved range.
/// Never backward, so a number cannot be issued twice.
pub async fn set_next_receipt_number(db: &PgPool, next: i64) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE settings SET last_receipt_number = $1 - 1 WHERE $1 - 1 >= last_receipt_number",
    )
    .bind(next)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

// Discounts and refunds

pub async fn discounts(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<Discount>> {
    sqlx::query_as(
        "SELECT d.id, d.name, d.amount_centavos, u.full_name AS granted_by, d.created_at FROM enrollment_discounts d \
         LEFT JOIN users u ON u.id = d.granted_by WHERE d.enrollment_id = $1 ORDER BY d.id",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

pub async fn insert_discount(
    tx: &mut PgConnection,
    enrollment_id: i64,
    name: &str,
    amount: i64,
    by: i64,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO enrollment_discounts (enrollment_id, name, amount_centavos, granted_by) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(enrollment_id)
    .bind(name)
    .bind(amount)
    .bind(by)
    .fetch_one(tx)
    .await
}

#[derive(sqlx::FromRow)]
pub struct DiscountRow {
    pub enrollment_id: i64,
    pub name: String,
    pub amount_centavos: i64,
}

pub async fn discount(db: &PgPool, id: i64) -> sqlx::Result<Option<DiscountRow>> {
    sqlx::query_as(
        "SELECT enrollment_id, name, amount_centavos FROM enrollment_discounts WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn delete_discount(tx: &mut PgConnection, id: i64) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM enrollment_discounts WHERE id = $1")
        .bind(id)
        .execute(tx)
        .await?;
    Ok(done.rows_affected())
}

pub async fn refunds(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<Refund>> {
    sqlx::query_as(
        "SELECT r.id, r.amount_centavos, r.reason, u.full_name AS created_by, r.created_at FROM refunds r \
         LEFT JOIN users u ON u.id = r.created_by WHERE r.enrollment_id = $1 ORDER BY r.id",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

pub async fn insert_refund(
    tx: &mut PgConnection,
    enrollment_id: i64,
    amount: i64,
    reason: &str,
    by: i64,
) -> sqlx::Result<i64> {
    sqlx::query_scalar("INSERT INTO refunds (enrollment_id, amount_centavos, reason, created_by) VALUES ($1, $2, $3, $4) RETURNING id")
        .bind(enrollment_id)
        .bind(amount)
        .bind(reason)
        .bind(by)
        .fetch_one(tx)
        .await
}

// Reminders

/// Active enrollments in school years with a due date, or an enrollment
/// deadline, between `from` and `to`.
pub async fn enrollments_due_between(
    db: &PgPool,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT e.id FROM enrollments e JOIN school_years y ON y.id = e.school_year_id \
         WHERE e.status IN ('registered', 'enrolled') AND e.downpayment_centavos IS NOT NULL \
         AND (y.enrollment_closes_on BETWEEN $1 AND $2 \
              OR EXISTS (SELECT 1 FROM due_dates d WHERE d.school_year_id = y.id AND d.due_on BETWEEN $1 AND $2))",
    )
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

/// Records a reminder. False when it was already sent.
pub async fn mark_reminded(
    db: &PgPool,
    enrollment_id: i64,
    due_on: NaiveDate,
    kind: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query("INSERT INTO billing_reminders (enrollment_id, due_on, kind) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(enrollment_id)
        .bind(due_on)
        .bind(kind)
        .execute(db)
        .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_refund_policy(
    db: &PgPool,
    before: i16,
    week1: i16,
    week2: i16,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET refund_charge_before_pct = $1, refund_charge_week1_pct = $2, refund_charge_week2_pct = $3")
        .bind(before)
        .bind(week1)
        .bind(week2)
        .execute(db)
        .await?;
    Ok(())
}

/// The first day of classes of the enrollment's school year.
pub async fn classes_start(tx: &mut PgConnection, enrollment_id: i64) -> sqlx::Result<NaiveDate> {
    sqlx::query_scalar("SELECT y.starts_on FROM enrollments e JOIN school_years y ON y.id = e.school_year_id WHERE e.id = $1")
        .bind(enrollment_id)
        .fetch_one(tx)
        .await
}

pub async fn mark_withdrawn(
    tx: &mut PgConnection,
    id: i64,
    on: NaiveDate,
    reason: &str,
    by: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE enrollments SET status = 'withdrawn', withdrawn_on = $2, withdrawal_reason = $3, decided_by = $4, \
         decided_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(on)
    .bind(reason)
    .bind(by)
    .execute(tx)
    .await?;
    Ok(())
}
