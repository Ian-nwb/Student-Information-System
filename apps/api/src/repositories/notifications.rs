use sqlx::PgPool;

use crate::models::Notification;

pub async fn insert(db: &PgPool, user_id: i64, title: &str, body: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO notifications (user_id, title, body) VALUES ($1, $2, $3)")
        .bind(user_id)
        .bind(title)
        .bind(body)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn recent(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Notification>> {
    sqlx::query_as(
        "SELECT id, title, body, read_at, created_at FROM notifications WHERE user_id = $1 \
         ORDER BY created_at DESC LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn mark_all_read(db: &PgPool, user_id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE notifications SET read_at = now() WHERE user_id = $1 AND read_at IS NULL")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}
