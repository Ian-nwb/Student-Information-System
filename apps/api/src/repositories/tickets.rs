use sqlx::{PgConnection, PgPool};

use crate::{dto::tickets as dto, models::tickets::*};

const TICKET: &str = "SELECT t.id, t.department, t.category, t.location, t.priority, t.description, t.file_id, \
     t.file_id IS NOT NULL AS has_photo, t.status, t.filed_by AS filed_by_id, f.full_name AS filed_by, \
     t.assigned_to AS assigned_to_id, a.full_name AS assigned_to, t.created_at, t.resolved_at, t.closed_at \
     FROM tickets t JOIN users f ON f.id = t.filed_by LEFT JOIN users a ON a.id = t.assigned_to";
const MATCHES: &str = "t.department = ANY($1) AND ($2 = '' OR t.status = $2 OR ($2 = 'active' AND t.status <> 'closed')) \
     AND ($3 = '%%' OR t.location ILIKE $3 OR t.category ILIKE $3 OR t.description ILIKE $3 \
     OR t.filed_by IN (SELECT id FROM users WHERE full_name ILIKE $3))";

/// The queue: most urgent first, then oldest first.
pub async fn list(
    db: &PgPool,
    departments: &[String],
    f: &dto::Filter,
    size: i64,
    offset: i64,
) -> sqlx::Result<(Vec<Ticket>, i64)> {
    let q = format!("%{}%", f.q.trim().replace(['%', '_', '\\'], " "));
    let order = super::order_by(
        &f.sort,
        &[
            ("ticket", "t.id"),
            ("location", "t.location"),
            ("department", "t.department"),
            (
                "priority",
                "array_position(ARRAY['low', 'normal', 'high', 'urgent'], t.priority)",
            ),
            ("filed_by", "f.full_name"),
            ("assigned_to", "a.full_name"),
            ("filed", "t.created_at"),
            ("status", "t.status"),
        ],
        "t.status IN ('resolved', 'closed'), array_position(ARRAY['urgent', 'high', 'normal', 'low'], t.priority), t.created_at",
        "t.id",
    );
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM tickets t WHERE {MATCHES}"
    )))
    .bind(departments)
    .bind(&f.status)
    .bind(&q)
    .fetch_one(db)
    .await?;
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TICKET} WHERE {MATCHES} ORDER BY {order} LIMIT $4 OFFSET $5"
    )))
    .bind(departments)
    .bind(&f.status)
    .bind(&q)
    .bind(size)
    .bind(offset)
    .fetch_all(db)
    .await?;
    Ok((rows, total))
}

pub async fn filed_by(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Ticket>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TICKET} WHERE t.filed_by = $1 ORDER BY t.created_at DESC LIMIT 200"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn ticket(db: &PgPool, id: i64) -> sqlx::Result<Option<Ticket>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{TICKET} WHERE t.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn insert(
    db: &PgPool,
    t: &dto::NewTicket,
    file_id: Option<i64>,
    by: i64,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO tickets (department, category, location, priority, description, file_id, filed_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(&t.department)
    .bind(&t.category)
    .bind(t.location.trim())
    .bind(&t.priority)
    .bind(t.description.trim())
    .bind(file_id)
    .bind(by)
    .fetch_one(db)
    .await
}

/// The status, with the ticket locked against other changes.
pub async fn lock(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT status FROM tickets WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_optional(tx)
        .await
}

pub async fn assign(tx: &mut PgConnection, id: i64, a: &dto::Assign) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE tickets SET assigned_to = $2, priority = $3, status = CASE status WHEN 'open' THEN 'assigned' ELSE status END WHERE id = $1",
    )
    .bind(id)
    .bind(a.user_id)
    .bind(&a.priority)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn set_status(tx: &mut PgConnection, id: i64, status: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE tickets SET status = $2, closed_at = CASE $2 WHEN 'closed' THEN now() END, \
         resolved_at = CASE $2 WHEN 'resolved' THEN now() WHEN 'closed' THEN resolved_at END WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn comments(db: &PgPool, ticket_id: i64) -> sqlx::Result<Vec<Comment>> {
    sqlx::query_as(
        "SELECT u.full_name AS author, c.event, c.body, c.created_at FROM ticket_comments c JOIN users u ON u.id = c.author_id \
         WHERE c.ticket_id = $1 ORDER BY c.id",
    )
    .bind(ticket_id)
    .fetch_all(db)
    .await
}

pub async fn comment(
    tx: &mut PgConnection,
    ticket_id: i64,
    author_id: i64,
    event: &str,
    body: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO ticket_comments (ticket_id, author_id, event, body) VALUES ($1, $2, $3, $4)",
    )
    .bind(ticket_id)
    .bind(author_id)
    .bind(event)
    .bind(body)
    .execute(tx)
    .await?;
    Ok(())
}

/// Active staff of a department, who can be given its tickets.
pub async fn staff(db: &PgPool, department: &str) -> sqlx::Result<Vec<Staff>> {
    sqlx::query_as(
        "SELECT u.id, u.full_name FROM users u JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id \
         WHERE r.key = $1 AND u.active ORDER BY u.full_name",
    )
    .bind(department)
    .fetch_all(db)
    .await
}
