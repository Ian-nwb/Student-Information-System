use chrono::NaiveDate;
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::models::documents::{Candidate, DocumentRequest, DocumentType, Payable};

// Document types

pub async fn types(db: &PgPool) -> sqlx::Result<Vec<DocumentType>> {
    sqlx::query_as("SELECT id, name, fee_centavos, processing_days FROM document_types ORDER BY id")
        .fetch_all(db)
        .await
}

pub async fn set_type(
    db: &PgPool,
    id: i64,
    fee_centavos: Option<i64>,
    processing_days: i32,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "UPDATE document_types SET fee_centavos = $2, processing_days = $3 WHERE id = $1 RETURNING name",
    )
    .bind(id)
    .bind(fee_centavos)
    .bind(processing_days)
    .fetch_optional(db)
    .await
}

// Requests

const REQUEST: &str = "SELECT r.id, t.name AS document, t.key AS document_key, r.fee_centavos, r.processing_days, r.purpose, r.status, \
     r.rejection_reason, r.requested_by IS NOT NULL AS portal, r.student_id, \
     s.first_name || ' ' || s.last_name AS student_name, s.student_number, \
     coalesce(r.graduate_name, u.full_name) AS requester, coalesce(r.graduate_email, u.email) AS contact_email, \
     r.graduate_number, r.graduate_birthdate, r.graduate_phone, r.requested_at, r.ready_on, r.released_at, \
     rb.full_name AS released_by, \
     r.fee_centavos = 0 OR EXISTS (SELECT 1 FROM payments p WHERE p.document_request_id = r.id AND p.status = 'posted') AS paid, \
     EXISTS (SELECT 1 FROM payments p WHERE p.document_request_id = r.id AND p.status = 'pending') AS payment_pending \
     FROM document_requests r JOIN document_types t ON t.id = r.document_type_id \
     LEFT JOIN students s ON s.id = r.student_id LEFT JOIN users u ON u.id = r.requested_by \
     LEFT JOIN users rb ON rb.id = r.released_by";

/// Requests of the student, other than `except`, that wait for a fee with no payment pending.
pub async fn payable(db: &PgPool, student_id: i64, except: i64) -> sqlx::Result<Vec<Payable>> {
    sqlx::query_as(
        "SELECT r.id, t.name AS document, r.fee_centavos FROM document_requests r \
         JOIN document_types t ON t.id = r.document_type_id \
         WHERE r.student_id = $1 AND r.id <> $2 AND r.fee_centavos > 0 \
         AND r.status IN ('for_payment', 'verified', 'processing', 'ready') \
         AND NOT EXISTS (SELECT 1 FROM payments p WHERE p.document_request_id = r.id AND p.status IN ('posted', 'pending')) \
         ORDER BY r.id",
    )
    .bind(student_id)
    .bind(except)
    .fetch_all(db)
    .await
}

pub async fn request(db: impl PgExecutor<'_>, id: i64) -> sqlx::Result<Option<DocumentRequest>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{REQUEST} WHERE r.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

/// Locks the request, then reads it. Two statements, because a query that waits
/// for a lock still reads payments as they were before the wait.
pub async fn lock(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<DocumentRequest>> {
    sqlx::query("SELECT 1 FROM document_requests WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    request(tx, id).await
}

/// What the family asked for from the portal. A graduate's own request stays with the Registrar.
pub async fn student_requests(db: &PgPool, student_id: i64) -> sqlx::Result<Vec<DocumentRequest>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{REQUEST} WHERE r.student_id = $1 AND r.requested_by IS NOT NULL ORDER BY r.id DESC"
    )))
    .bind(student_id)
    .fetch_all(db)
    .await
}

/// `status` is a status, "open" for everything not finished, or empty for all.
pub async fn requests(
    db: &PgPool,
    status: &str,
    q: &str,
    sort: &str,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<DocumentRequest>, i64)> {
    let filter = "($1 = '' OR r.status = $1 OR ($1 = 'open' AND r.status NOT IN ('released', 'rejected'))) \
         AND ($2 = '' OR r.id = $3 OR r.graduate_name ILIKE '%' || $2 || '%' OR r.graduate_number = $2 \
              OR s.first_name || ' ' || s.last_name ILIKE '%' || $2 || '%' OR s.student_number = $2)";
    let reference = q
        .to_uppercase()
        .strip_prefix("DOC-")
        .and_then(|n| n.parse::<i64>().ok());
    // Oldest first while there is work to do, newest first otherwise.
    let default = if ["", "released", "rejected"].contains(&status) {
        "r.id DESC"
    } else {
        "r.id ASC"
    };
    let order = super::order_by(
        sort,
        &[
            ("ref", "r.id"),
            (
                "student",
                "coalesce(s.last_name, r.graduate_name); s.first_name",
            ),
            ("document", "t.name"),
            ("from", "r.requested_by IS NULL"),
            ("fee", "r.fee_centavos"),
            ("status", "r.status"),
            ("expected", "r.ready_on"),
            ("requested", "r.requested_at"),
        ],
        default,
        "r.id",
    );
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{REQUEST} WHERE {filter} ORDER BY {order} LIMIT $4 OFFSET $5"
    )))
    .bind(status)
    .bind(q)
    .bind(reference)
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM document_requests r LEFT JOIN students s ON s.id = r.student_id WHERE {filter}"
    )))
    .bind(status)
    .bind(q)
    .bind(reference)
    .fetch_one(db)
    .await?;
    Ok((rows, total))
}

pub async fn insert_portal(
    tx: &mut PgConnection,
    t: &DocumentType,
    fee_centavos: i64,
    purpose: &str,
    student_id: i64,
    requested_by: i64,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO document_requests (document_type_id, fee_centavos, processing_days, purpose, student_id, requested_by) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(t.id)
    .bind(fee_centavos)
    .bind(t.processing_days)
    .bind(purpose)
    .bind(student_id)
    .bind(requested_by)
    .fetch_one(tx)
    .await
}

pub struct Graduate<'a> {
    pub name: &'a str,
    pub student_number: &'a str,
    pub birthdate: NaiveDate,
    pub email: &'a str,
    pub phone: &'a str,
}

pub async fn insert_graduate(
    tx: &mut PgConnection,
    t: &DocumentType,
    fee_centavos: i64,
    purpose: &str,
    g: &Graduate<'_>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO document_requests (document_type_id, fee_centavos, processing_days, purpose, graduate_name, \
         graduate_number, graduate_birthdate, graduate_email, graduate_phone) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
    )
    .bind(t.id)
    .bind(fee_centavos)
    .bind(t.processing_days)
    .bind(purpose)
    .bind(g.name)
    .bind(g.student_number)
    .bind(g.birthdate)
    .bind(g.email)
    .bind(g.phone)
    .fetch_one(tx)
    .await
}

/// Registered students with the same student number, LRN or birthdate.
pub async fn candidates(
    db: impl PgExecutor<'_>,
    number: &str,
    birthdate: NaiveDate,
) -> sqlx::Result<Vec<Candidate>> {
    sqlx::query_as(
        "SELECT s.id, s.first_name || ' ' || s.last_name AS name, s.student_number, s.birthdate, \
         (SELECT g.name || ', ' || y.name FROM enrollments e JOIN school_years y ON y.id = e.school_year_id \
          JOIN grade_levels g ON g.id = e.grade_level_id WHERE e.student_id = s.id AND e.status = 'enrolled' \
          ORDER BY y.starts_on DESC LIMIT 1) AS last_enrolled \
         FROM students s WHERE s.student_number IS NOT NULL AND (s.student_number = $1 OR s.lrn = $1 OR s.birthdate = $2) \
         ORDER BY (s.student_number = $1 OR coalesce(s.lrn = $1, false)) DESC, s.last_name, s.first_name",
    )
    .bind(number)
    .bind(birthdate)
    .fetch_all(db)
    .await
}

/// Moves the request on. `ready_on` and `student_id` are kept when None.
pub async fn set_status(
    tx: &mut PgConnection,
    id: i64,
    status: &str,
    ready_on: Option<NaiveDate>,
    student_id: Option<i64>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE document_requests SET status = $2, ready_on = coalesce($3, ready_on), \
         student_id = coalesce($4, student_id) WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(ready_on)
    .bind(student_id)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn release(tx: &mut PgConnection, id: i64, by: i64) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE document_requests SET status = 'released', released_at = now(), released_by = $2 WHERE id = $1",
    )
    .bind(id)
    .bind(by)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn reject(tx: &mut PgConnection, id: i64, reason: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE document_requests SET status = 'rejected', rejection_reason = $2 WHERE id = $1",
    )
    .bind(id)
    .bind(reason)
    .execute(tx)
    .await?;
    Ok(())
}

/// The student's own account and the guardians'.
pub async fn family_user_ids(db: &PgPool, student_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT user_id FROM students WHERE id = $1 AND user_id IS NOT NULL \
         UNION SELECT user_id FROM student_guardians WHERE student_id = $1",
    )
    .bind(student_id)
    .fetch_all(db)
    .await
}
