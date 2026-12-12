use chrono::NaiveDate;
use sqlx::PgPool;

use super::billing::TOTALS;
use crate::models::reports::*;

pub async fn enrollment(db: &PgPool, school_year_id: i64) -> sqlx::Result<Vec<GradeEnrollment>> {
    sqlx::query_as(
        "WITH s AS (SELECT grade_level_id AS grade, coalesce(strand, '') AS strand, count(*) AS sections, sum(capacity)::bigint AS capacity \
         FROM sections WHERE school_year_id = $1 GROUP BY 1, 2), \
         e AS (SELECT e.grade_level_id AS grade, coalesce(e.strand, '') AS strand, \
         count(*) FILTER (WHERE e.status IN ('submitted', 'under_review')) AS applied, \
         count(*) FILTER (WHERE e.status = 'registered') AS registered, count(*) FILTER (WHERE e.status = 'enrolled') AS enrolled, \
         count(*) FILTER (WHERE e.status = 'enrolled' AND st.sex = 'male') AS male, \
         count(*) FILTER (WHERE e.status = 'enrolled' AND st.sex = 'female') AS female, \
         count(*) FILTER (WHERE e.status = 'dropped') AS dropped \
         FROM enrollments e JOIN students st ON st.id = e.student_id WHERE e.school_year_id = $1 GROUP BY 1, 2) \
         SELECT g.name AS grade_level, nullif(strand, '') AS strand, coalesce(sections, 0) AS sections, coalesce(capacity, 0) AS capacity, \
         coalesce(applied, 0) AS applied, coalesce(registered, 0) AS registered, coalesce(enrolled, 0) AS enrolled, \
         coalesce(male, 0) AS male, coalesce(female, 0) AS female, coalesce(dropped, 0) AS dropped \
         FROM s FULL JOIN e USING (grade, strand) JOIN grade_levels g ON g.id = grade ORDER BY grade, strand",
    )
    .bind(school_year_id)
    .fetch_all(db)
    .await
}

/// Payments by the day they were posted, and refunds by the day they were given, Philippine time.
pub async fn collections(
    db: &PgPool,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<Vec<CollectionRow>> {
    sqlx::query_as(
        "SELECT (at AT TIME ZONE 'Asia/Manila')::date AS day, at, receipt_number, s.last_name || ', ' || s.first_name AS student_name, \
         s.student_number, paid_for, method, reference, amount_centavos, u.full_name AS handled_by FROM ( \
         SELECT p.decided_at AS at, p.receipt_number, coalesce(e.student_id, r.student_id) AS student_id, \
         coalesce(t.name, 'School fees') AS paid_for, p.method, p.reference, p.amount_centavos, p.decided_by AS by \
         FROM payments p LEFT JOIN enrollments e ON e.id = p.enrollment_id LEFT JOIN document_requests r ON r.id = p.document_request_id \
         LEFT JOIN document_types t ON t.id = r.document_type_id WHERE p.status = 'posted' \
         AND p.decided_at >= $1::timestamp AT TIME ZONE 'Asia/Manila' AND p.decided_at < ($2 + 1)::timestamp AT TIME ZONE 'Asia/Manila' \
         UNION ALL SELECT f.created_at, NULL, e.student_id, 'Refund: ' || f.reason, 'refund', '', -f.amount_centavos, f.created_by \
         FROM refunds f JOIN enrollments e ON e.id = f.enrollment_id \
         WHERE f.created_at >= $1::timestamp AT TIME ZONE 'Asia/Manila' AND f.created_at < ($2 + 1)::timestamp AT TIME ZONE 'Asia/Manila' \
         ) c JOIN students s ON s.id = c.student_id LEFT JOIN users u ON u.id = c.by ORDER BY at, receipt_number",
    )
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

/// Tickets filed in the period, with where they stand now.
pub async fn tickets(
    db: &PgPool,
    departments: &[String],
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<Vec<TicketSummary>> {
    sqlx::query_as(
        "SELECT department, category, count(*) AS filed, count(*) FILTER (WHERE status NOT IN ('resolved', 'closed')) AS unresolved, \
         count(*) FILTER (WHERE resolved_at IS NOT NULL) AS resolved, \
         (extract(epoch FROM avg(resolved_at - created_at)) / 3600)::float8 AS hours FROM tickets WHERE department = ANY($1) \
         AND created_at >= $2::timestamp AT TIME ZONE 'Asia/Manila' AND created_at < ($3 + 1)::timestamp AT TIME ZONE 'Asia/Manila' \
         GROUP BY 1, 2 ORDER BY department DESC, filed DESC, category",
    )
    .bind(departments)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

// Dashboard

pub async fn receivables(db: &PgPool, school_year_id: i64) -> sqlx::Result<Receivables> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT coalesce(sum(total_centavos), 0)::bigint AS billed_centavos, coalesce(sum(paid_centavos), 0)::bigint AS collected_centavos, \
         coalesce(sum(greatest(total_centavos - paid_centavos, 0)), 0)::bigint AS balance_centavos, \
         count(*) FILTER (WHERE paid_centavos < total_centavos) AS with_balance, \
         coalesce(sum(pending_centavos), 0)::bigint AS pending_centavos \
         FROM (SELECT {TOTALS} FROM enrollments e WHERE e.school_year_id = $1 AND e.status IN ('registered', 'enrolled')) t"
    )))
    .bind(school_year_id)
    .fetch_one(db)
    .await
}

/// Net collections of the last six months, this one included, zeros too.
pub async fn months(db: &PgPool, today: NaiveDate) -> sqlx::Result<Vec<Month>> {
    sqlx::query_as(
        "SELECT m::date AS month, (coalesce((SELECT sum(amount_centavos) FROM payments WHERE status = 'posted' \
         AND decided_at >= m AT TIME ZONE 'Asia/Manila' AND decided_at < (m + interval '1 month') AT TIME ZONE 'Asia/Manila'), 0) \
         - coalesce((SELECT sum(amount_centavos) FROM refunds \
         WHERE created_at >= m AT TIME ZONE 'Asia/Manila' AND created_at < (m + interval '1 month') AT TIME ZONE 'Asia/Manila'), 0))::bigint AS amount_centavos \
         FROM generate_series(date_trunc('month', $1::timestamp) - interval '5 months', date_trunc('month', $1::timestamp), interval '1 month') m ORDER BY m",
    )
    .bind(today)
    .fetch_all(db)
    .await
}

pub async fn open_tickets(db: &PgPool) -> sqlx::Result<Vec<OpenTickets>> {
    sqlx::query_as(
        "SELECT d AS department, count(t.id) FILTER (WHERE t.status = 'open') AS unassigned, \
         count(t.id) FILTER (WHERE t.status <> 'open') AS being_handled, count(t.id) FILTER (WHERE t.priority = 'urgent') AS urgent \
         FROM unnest(ARRAY['maintenance', 'it']) WITH ORDINALITY AS x(d, n) \
         LEFT JOIN tickets t ON t.department = d AND t.status NOT IN ('resolved', 'closed') GROUP BY d, n ORDER BY n",
    )
    .fetch_all(db)
    .await
}
