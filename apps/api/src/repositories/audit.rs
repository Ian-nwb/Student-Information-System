use futures_util::try_join;
use sqlx::PgPool;

use crate::{dto::AuditQuery, models::AuditLog};

pub async fn insert(db: &PgPool, actor_id: i64, action: &str, detail: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO audit_logs (actor_id, action, detail) VALUES ($1, $2, $3)")
        .bind(actor_id)
        .bind(action)
        .bind(detail)
        .execute(db)
        .await?;
    Ok(())
}

/// An action taken by the system itself, such as dropping overdue registrations.
pub async fn system(db: &PgPool, action: &str, detail: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO audit_logs (action, detail) VALUES ($1, $2)")
        .bind(action)
        .bind(detail)
        .execute(db)
        .await?;
    Ok(())
}

/// `area` is the first part of the action; "changes" is everything but sign-ins.
pub async fn page(
    db: &PgPool,
    q: &AuditQuery,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<AuditLog>, i64)> {
    const MATCHING: &str = "FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_id \
         WHERE ($1 = '' OR ($1 = 'changes' AND split_part(a.action, '.', 1) <> 'sign_in') OR split_part(a.action, '.', 1) = $1) \
         AND ($2 = '' OR position(lower($2) IN lower(coalesce(u.full_name, 'System') || ' ' || a.action || ' ' || a.detail)) > 0) \
         AND ($3::date IS NULL OR a.created_at >= $3::date::timestamp AT TIME ZONE 'Asia/Manila') \
         AND ($4::date IS NULL OR a.created_at < ($4::date + 1)::timestamp AT TIME ZONE 'Asia/Manila')";
    let order = super::order_by(
        &q.sort,
        &[
            ("when", "a.id"),
            ("who", "coalesce(u.full_name, 'System')"),
            ("action", "a.action"),
        ],
        "a.id DESC",
        "a.id DESC",
    );
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT a.id, u.full_name AS actor, a.action, a.detail, a.created_at {MATCHING} ORDER BY {order} LIMIT $5 OFFSET $6"
    )))
    .bind(&q.area)
    .bind(q.q.trim())
    .bind(q.from)
    .bind(q.to)
    .bind(limit)
    .bind(offset)
    .fetch_all(db);
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {MATCHING}")))
        .bind(&q.area)
        .bind(q.q.trim())
        .bind(q.from)
        .bind(q.to)
        .fetch_one(db);
    try_join!(rows, total)
}

/// Sign-ins hold network addresses, so they are kept for a year only.
pub async fn purge_sign_ins(db: &PgPool) -> sqlx::Result<u64> {
    sqlx::query(
        "DELETE FROM audit_logs WHERE action LIKE 'sign\\_in.%' AND created_at < now() - interval '1 year'",
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected())
}
