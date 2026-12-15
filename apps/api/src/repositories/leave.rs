use chrono::NaiveDate;
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::{
    dto::leave::{CreditDays, NewLeave},
    models::leave::{CarryOver, Credit, LeaveRequest, LeaveType},
};

pub async fn types(db: &PgPool) -> sqlx::Result<Vec<LeaveType>> {
    sqlx::query_as(
        "SELECT key, name, days_per_year, carry_over, every_day FROM leave_types ORDER BY position",
    )
    .fetch_all(db)
    .await
}

pub async fn set_type_days(
    db: &PgPool,
    key: &str,
    days: f64,
    carry_over: f64,
) -> sqlx::Result<u64> {
    let done =
        sqlx::query("UPDATE leave_types SET days_per_year = $2, carry_over = $3 WHERE key = $1")
            .bind(key)
            .bind(days)
            .bind(carry_over)
            .execute(db)
            .await?;
    Ok(done.rows_affected())
}

pub async fn credits(
    db: impl PgExecutor<'_>,
    employee_id: i64,
    year: i32,
) -> sqlx::Result<Vec<Credit>> {
    sqlx::query_as(
        "SELECT t.key, t.name, t.every_day, coalesce(c.days, t.days_per_year) AS days, coalesce(c.carried, 0) AS carried, c.days IS NOT NULL AS custom, \
         u.used, u.pending FROM leave_types t \
         LEFT JOIN leave_credits c ON c.leave_type = t.key AND c.employee_id = $1 AND c.year = $2 \
         CROSS JOIN LATERAL (SELECT coalesce(sum(d.paid) FILTER (WHERE d.status = 'approved'), 0) AS used, \
         coalesce(sum(d.length) FILTER (WHERE d.status = 'pending'), 0) AS pending FROM counted_leave_days d \
         WHERE d.employee_id = $1 AND d.leave_type = t.key AND extract(year FROM d.day) = $2) u ORDER BY t.position",
    )
    .bind(employee_id)
    .bind(year)
    .fetch_all(db)
    .await
}

pub async fn set_credit(
    db: &PgPool,
    employee_id: i64,
    key: &str,
    c: &CreditDays,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO leave_credits (employee_id, leave_type, year, days, carried) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (employee_id, leave_type, year) DO UPDATE SET days = excluded.days, carried = excluded.carried",
    )
    .bind(employee_id)
    .bind(key)
    .bind(c.year)
    .bind(c.days)
    .bind(c.carried)
    .execute(db)
    .await?;
    Ok(())
}

// Up to the limit of each kind, for current employees who have nothing carried into $1 yet.
const CARRY_OVER: &str = "SELECT e.id AS employee_id, u.full_name, t.key AS leave_type, t.name AS type_name, l.unused, \
     least(l.unused, t.carry_over) AS carried FROM employees e JOIN users u ON u.id = e.user_id \
     CROSS JOIN leave_types t LEFT JOIN leave_credits p ON p.employee_id = e.id AND p.leave_type = t.key AND p.year = $1 - 1 \
     LEFT JOIN leave_credits c ON c.employee_id = e.id AND c.leave_type = t.key AND c.year = $1 \
     CROSS JOIN LATERAL (SELECT coalesce(p.days, t.days_per_year) + coalesce(p.carried, 0) - coalesce(sum(d.paid), 0) AS unused \
     FROM counted_leave_days d WHERE d.employee_id = e.id AND d.leave_type = t.key AND d.status = 'approved' \
     AND extract(year FROM d.day) = $1 - 1) l \
     WHERE t.carry_over > 0 AND l.unused > 0 AND coalesce(c.carried, 0) = 0 \
     AND e.hired_on < make_date($1, 1, 1) AND (e.separated_on IS NULL OR e.separated_on >= make_date($1, 1, 1))";

pub async fn carry_over(db: &PgPool, year: i32) -> sqlx::Result<Vec<CarryOver>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{CARRY_OVER} ORDER BY u.full_name, e.id, t.position"
    )))
    .bind(year)
    .fetch_all(db)
    .await
}

pub async fn apply_carry_over(db: &PgPool, year: i32) -> sqlx::Result<u64> {
    let done = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO leave_credits (employee_id, leave_type, year, carried) \
         SELECT employee_id, leave_type, $1, carried FROM ({CARRY_OVER}) r \
         ON CONFLICT (employee_id, leave_type, year) DO UPDATE SET carried = excluded.carried"
    )))
    .bind(year)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

/// Attaches a file and returns the one it replaces.
pub async fn set_proof(tx: &mut PgConnection, id: i64, file: i64) -> sqlx::Result<Option<i64>> {
    let old = sqlx::query_scalar("SELECT file_id FROM leave_requests WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("UPDATE leave_requests SET file_id = $2 WHERE id = $1")
        .bind(id)
        .bind(file)
        .execute(tx)
        .await?;
    Ok(old)
}

/// The employee's user and the attached file.
pub async fn proof(db: &PgPool, id: i64) -> sqlx::Result<Option<(i64, Option<i64>)>> {
    sqlx::query_as(
        "SELECT e.user_id, r.file_id FROM leave_requests r JOIN employees e ON e.id = r.employee_id WHERE r.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

const REQUEST: &str = "SELECT r.id, r.employee_id, e.user_id, u.full_name, e.employee_number, r.leave_type, t.name AS type_name, \
     r.starts_on, r.ends_on, r.half, r.reason, r.file_id IS NOT NULL AS has_proof, r.status, c.days, c.paid_days, r.filed_at, b.full_name AS decided_by, r.decided_at, r.note, \
     EXISTS (SELECT 1 FROM user_roles ur JOIN roles ro ON ro.id = ur.role_id WHERE ur.user_id = e.user_id AND ro.key = 'hr') AS for_owner \
     FROM leave_requests r JOIN employees e ON e.id = r.employee_id JOIN users u ON u.id = e.user_id \
     JOIN leave_types t ON t.key = r.leave_type LEFT JOIN users b ON b.id = r.decided_by \
     CROSS JOIN LATERAL (SELECT coalesce(sum(d.length), 0) AS days, coalesce(sum(d.paid), 0) AS paid_days \
     FROM counted_leave_days d WHERE d.request_id = r.id) c";

pub async fn request(db: &PgPool, id: i64) -> sqlx::Result<Option<LeaveRequest>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{REQUEST} WHERE r.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn requests_of(db: &PgPool, employee_id: i64) -> sqlx::Result<Vec<LeaveRequest>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{REQUEST} WHERE r.employee_id = $1 ORDER BY r.starts_on DESC, r.id DESC LIMIT 100"
    )))
    .bind(employee_id)
    .fetch_all(db)
    .await
}

pub async fn requests(
    db: &PgPool,
    status: &str,
    q: &str,
    sort: &str,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<LeaveRequest>, i64)> {
    let order = super::order_by(
        sort,
        &[
            ("employee", "u.full_name"),
            ("leave", "t.name"),
            ("dates", "r.starts_on"),
            ("length", "c.days"),
            ("filed", "r.filed_at"),
            ("status", "r.status"),
        ],
        "r.filed_at DESC, r.id DESC",
        "r.id DESC",
    );
    const WHERE: &str = "($1 = '' OR r.status = $1) AND ($2 = '' OR strpos(lower(u.full_name || ' ' || e.employee_number), lower($2)) > 0)";
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{REQUEST} WHERE {WHERE} ORDER BY {order} LIMIT $3 OFFSET $4"
    )))
    .bind(status)
    .bind(q)
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM leave_requests r JOIN employees e ON e.id = r.employee_id \
         JOIN users u ON u.id = e.user_id WHERE {WHERE}"
    )))
    .bind(status)
    .bind(q)
    .fetch_one(db)
    .await?;
    Ok((rows, total))
}

/// Whether a pending or approved request already covers one of these dates.
pub async fn overlaps(
    tx: &mut PgConnection,
    employee_id: i64,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM leave_requests WHERE employee_id = $1 AND status IN ('pending', 'approved') \
         AND starts_on <= $3 AND ends_on >= $2)",
    )
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_one(tx)
    .await
}

/// The first of these days with a time entry.
pub async fn first_worked(
    tx: &mut PgConnection,
    employee_id: i64,
    days: &[NaiveDate],
) -> sqlx::Result<Option<NaiveDate>> {
    sqlx::query_scalar(
        "SELECT min(day) FROM time_entries WHERE employee_id = $1 AND NOT void AND day = ANY($2)",
    )
    .bind(employee_id)
    .bind(days)
    .fetch_one(tx)
    .await
}

pub async fn insert(
    tx: &mut PgConnection,
    employee_id: i64,
    n: &NewLeave,
    days: &[NaiveDate],
) -> sqlx::Result<i64> {
    let id = sqlx::query_scalar(
        "INSERT INTO leave_requests (employee_id, leave_type, starts_on, ends_on, reason, half) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(employee_id)
    .bind(&n.leave_type)
    .bind(n.starts_on)
    .bind(n.ends_on)
    .bind(n.reason.trim())
    .bind(&n.half)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO leave_days (request_id, day, length) SELECT $1, unnest($2::date[]), $3",
    )
    .bind(id)
    .bind(days)
    .bind(if n.half.is_some() { 0.5 } else { 1.0 })
    .execute(tx)
    .await?;
    Ok(id)
}

pub async fn days(tx: &mut PgConnection, id: i64) -> sqlx::Result<Vec<(NaiveDate, f64)>> {
    sqlx::query_as("SELECT day, length FROM counted_leave_days WHERE request_id = $1 ORDER BY day")
        .bind(id)
        .fetch_all(tx)
        .await
}

pub async fn mark_paid(
    tx: &mut PgConnection,
    id: i64,
    paid: &[(NaiveDate, f64)],
) -> sqlx::Result<()> {
    let (days, amounts): (Vec<_>, Vec<_>) = paid.iter().copied().unzip();
    sqlx::query(
        "UPDATE leave_days d SET paid = p.paid FROM unnest($2::date[], $3::float8[]) AS p(day, paid) \
         WHERE d.request_id = $1 AND d.day = p.day",
    )
    .bind(id)
    .bind(days)
    .bind(amounts)
    .execute(tx)
    .await?;
    Ok(())
}

/// Returns false when the request is no longer in the `from` status.
pub async fn decide(
    tx: &mut PgConnection,
    id: i64,
    from: &str,
    to: &str,
    by: i64,
    note: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE leave_requests SET status = $3, decided_by = $4, decided_at = now(), note = $5 WHERE id = $1 AND status = $2",
    )
    .bind(id)
    .bind(from)
    .bind(to)
    .bind(by)
    .bind(note)
    .execute(tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Who decides a request: HR, or the Owner when HR files.
pub async fn approver_ids(db: &PgPool, role: &str, except: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT u.id FROM users u JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id \
         WHERE r.key = $1 AND u.active AND u.id <> $2",
    )
    .bind(role)
    .bind(except)
    .fetch_all(db)
    .await
}

#[derive(sqlx::FromRow)]
pub struct Approved {
    pub employee_id: i64,
    pub day: NaiveDate,
    pub name: String,
    pub half: Option<String>,
    pub length: f64,
    pub paid: f64,
}

/// Approved leave in a date range, for the time record.
pub async fn approved(
    db: &PgPool,
    employee_id: Option<i64>,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<Vec<Approved>> {
    sqlx::query_as(
        "SELECT d.employee_id, d.day, t.name, d.half, d.length, d.paid FROM counted_leave_days d JOIN leave_types t ON t.key = d.leave_type \
         WHERE d.status = 'approved' AND ($1 IS NULL OR d.employee_id = $1) AND d.day BETWEEN $2 AND $3",
    )
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}
