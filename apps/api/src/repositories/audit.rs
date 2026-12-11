use sqlx::PgPool;

use crate::models::AuditLog;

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

pub async fn page(db: &PgPool, limit: i64, offset: i64) -> sqlx::Result<(Vec<AuditLog>, i64)> {
    let rows = sqlx::query_as(
        "SELECT a.id, u.full_name AS actor, a.action, a.detail, a.created_at FROM audit_logs a \
         LEFT JOIN users u ON u.id = a.actor_id ORDER BY a.id DESC LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar("SELECT count(*) FROM audit_logs")
        .fetch_one(db)
        .await?;
    Ok((rows, total))
}
