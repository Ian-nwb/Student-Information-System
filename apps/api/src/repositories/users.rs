use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};

use crate::models::{Role, User};

macro_rules! select_user {
    ($tail:literal) => {
        concat!(
            "SELECT u.id, u.email, u.full_name, u.password_hash, u.active, u.token_version, ",
            "u.locked_until, u.created_at, ",
            "ARRAY(SELECT r.key FROM user_roles ur JOIN roles r ON r.id = ur.role_id ",
            "WHERE ur.user_id = u.id ORDER BY r.id) AS roles, ",
            "ARRAY(SELECT r.name FROM user_roles ur JOIN roles r ON r.id = ur.role_id ",
            "WHERE ur.user_id = u.id ORDER BY r.id) AS role_names FROM users u ",
            $tail
        )
    };
}

pub async fn by_id(db: &PgPool, id: i64) -> sqlx::Result<Option<User>> {
    sqlx::query_as(select_user!("WHERE u.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn by_email(db: &PgPool, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(select_user!("WHERE u.email = $1"))
        .bind(email)
        .fetch_optional(db)
        .await
}

pub async fn by_student_number(db: &PgPool, number: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(select_user!(
        "JOIN students s ON s.user_id = u.id WHERE s.student_number = $1"
    ))
    .bind(number)
    .fetch_optional(db)
    .await
}

pub async fn demo_by_role(db: &PgPool, role: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(select_user!(
        "WHERE u.is_demo AND u.active AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r \
         ON r.id = ur.role_id WHERE ur.user_id = u.id AND r.key = $1) ORDER BY u.id LIMIT 1"
    ))
    .bind(role)
    .fetch_optional(db)
    .await
}

const FILTER: &str = "WHERE ($1 = '' OR u.full_name ILIKE '%' || $1 || '%' OR u.email ILIKE '%' || $1 || '%') \
     AND ($2 = '' OR EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id \
     WHERE ur.user_id = u.id AND r.key = $2))";

pub async fn search(
    db: &PgPool,
    q: &str,
    role: &str,
    sort: &str,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<User>, i64)> {
    let order = super::order_by(
        sort,
        &[
            ("name", "u.full_name"),
            ("email", "u.email"),
            ("status", "u.active"),
        ],
        "u.full_name, u.id",
        "u.id",
    );
    // Both statements are built from constants only; user input is always bound.
    let list = format!(
        "{} {FILTER} ORDER BY {order} LIMIT $3 OFFSET $4",
        select_user!("")
    );
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(list))
        .bind(q)
        .bind(role)
        .bind(limit)
        .bind(offset)
        .fetch_all(db)
        .await?;
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM users u {FILTER}"
    )))
    .bind(q)
    .bind(role)
    .fetch_one(db)
    .await?;
    Ok((rows, total))
}

pub async fn roles(db: &PgPool) -> sqlx::Result<Vec<Role>> {
    sqlx::query_as("SELECT key, name FROM roles ORDER BY id")
        .fetch_all(db)
        .await
}

pub async fn permissions(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT DISTINCT rp.permission_key FROM user_roles ur \
         JOIN role_permissions rp ON rp.role_id = ur.role_id WHERE ur.user_id = $1",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn superadmin_exists(db: &PgPool) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE r.key = 'superadmin' \
         AND EXISTS (SELECT 1 FROM users u WHERE u.id = ur.user_id AND NOT u.is_demo))",
    )
    .fetch_one(db)
    .await
}

pub async fn insert(
    tx: &mut PgConnection,
    email: Option<&str>,
    full_name: &str,
    password_hash: Option<&str>,
    is_demo: bool,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO users (email, full_name, password_hash, is_demo) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(email)
    .bind(full_name)
    .bind(password_hash)
    .bind(is_demo)
    .fetch_one(tx)
    .await
}

pub async fn add_role(tx: &mut PgConnection, user_id: i64, key: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM roles WHERE key = $2 ON CONFLICT DO NOTHING")
        .bind(user_id)
        .bind(key)
        .execute(tx)
        .await?;
    Ok(())
}

/// Replaces the user's roles. Returns how many of the given keys exist.
pub async fn set_roles(tx: &mut PgConnection, user_id: i64, keys: &[String]) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let done = sqlx::query(
        "INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM roles WHERE key = ANY($2)",
    )
    .bind(user_id)
    .bind(keys)
    .execute(tx)
    .await?;
    Ok(done.rows_affected())
}

pub async fn update(
    tx: &mut PgConnection,
    id: i64,
    full_name: &str,
    active: bool,
) -> sqlx::Result<()> {
    // Deactivating also ends existing sessions.
    sqlx::query(
        "UPDATE users SET full_name = $2, active = $3, \
         token_version = token_version + CASE WHEN active AND NOT $3 THEN 1 ELSE 0 END WHERE id = $1",
    )
    .bind(id)
    .bind(full_name)
    .bind(active)
    .execute(tx)
    .await?;
    Ok(())
}

/// Changes the name and email an account goes by.
pub async fn set_identity(
    tx: &mut PgConnection,
    id: i64,
    email: Option<&str>,
    full_name: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET email = $2, full_name = $3 WHERE id = $1")
        .bind(id)
        .bind(email)
        .bind(full_name)
        .execute(tx)
        .await?;
    Ok(())
}

/// Changes an account's email, on the student or family records that repeat it too.
pub async fn move_email(
    tx: &mut PgConnection,
    id: i64,
    old: Option<&str>,
    new: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
        .bind(id)
        .bind(new)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE students SET email = $2 WHERE user_id = $1")
        .bind(id)
        .bind(new)
        .execute(&mut *tx)
        .await?;
    if let Some(old) = old {
        super::enrollment::move_guardian_email(tx, id, old, new).await?;
    }
    Ok(())
}

/// Sets (or clears) the password, ends sessions, lifts any lockout, and voids links sent before.
pub async fn set_password(tx: &mut PgConnection, id: i64, hash: Option<&str>) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET password_hash = $2, token_version = token_version + 1, \
         failed_logins = 0, locked_until = NULL WHERE id = $1",
    )
    .bind(id)
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM password_tokens WHERE user_id = $1")
        .bind(id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Returns whether this attempt locked the account.
pub async fn record_failed_login(db: &PgPool, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "UPDATE users SET failed_logins = CASE WHEN failed_logins >= 4 THEN 0 ELSE failed_logins + 1 END, \
         locked_until = CASE WHEN failed_logins >= 4 THEN now() + interval '15 minutes' ELSE locked_until END \
         WHERE id = $1 RETURNING coalesce(locked_until > now(), false)",
    )
    .bind(id)
    .fetch_one(db)
    .await
}

pub async fn reset_failed_logins(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET failed_logins = 0, locked_until = NULL WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn replace_password_token(
    tx: &mut PgConnection,
    user_id: i64,
    token_hash: &str,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM password_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO password_tokens (token_hash, user_id, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(expires_at)
    .execute(tx)
    .await?;
    Ok(())
}

/// Where a password link for this account can go: its own email, or the
/// guardians' for a student without one.
pub async fn link_addresses(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT email FROM users WHERE id = $1 AND email IS NOT NULL \
         UNION SELECT g.email FROM users u JOIN students s ON s.user_id = u.id \
         JOIN student_guardians sg ON sg.student_id = s.id JOIN users g ON g.id = sg.user_id \
         WHERE u.id = $1 AND u.email IS NULL AND g.email IS NOT NULL AND g.active",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Deletes the token and returns its owner, so a link works exactly once.
pub async fn take_password_token(
    tx: &mut PgConnection,
    token_hash: &str,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "DELETE FROM password_tokens t USING users u WHERE t.token_hash = $1 AND t.expires_at > now() \
         AND u.id = t.user_id AND u.active RETURNING t.user_id",
    )
    .bind(token_hash)
    .fetch_optional(tx)
    .await
}
