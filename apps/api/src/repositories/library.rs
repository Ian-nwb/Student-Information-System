use sqlx::PgPool;

use crate::{dto::library as dto, models::library::Entry};

const ENTRY: &str = "SELECT l.id, l.title, l.authors, l.abstract AS abstract_text, l.keywords, l.strand, l.school_year, \
     l.file_id, l.status, l.reason, l.submitted_by AS submitted_by_id, u.full_name AS submitted_by, l.submitted_at, l.decided_at \
     FROM library_entries l JOIN users u ON u.id = l.submitted_by";
const MATCHES: &str = "($1 = '' OR l.status = $1) AND ($2 = '' OR l.strand = $2) AND ($3 = '' OR l.school_year = $3) \
     AND ($4 = '%%' OR l.title ILIKE $4 OR l.authors ILIKE $4 OR l.keywords ILIKE $4)";

pub async fn list(
    db: &PgPool,
    f: &dto::Filter,
    size: i64,
    offset: i64,
) -> sqlx::Result<(Vec<Entry>, i64)> {
    let q = format!("%{}%", f.q.trim().replace(['%', '_', '\\'], " "));
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM library_entries l WHERE {MATCHES}"
    )))
    .bind(&f.status)
    .bind(&f.strand)
    .bind(&f.school_year)
    .bind(&q)
    .fetch_one(db)
    .await?;
    let order = super::order_by(
        &f.sort,
        &[
            ("title", "l.title"),
            ("strand", "l.strand"),
            ("school_year", "l.school_year"),
            ("status", "l.status"),
        ],
        "l.school_year DESC, l.title",
        "l.id",
    );
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ENTRY} WHERE {MATCHES} ORDER BY {order} LIMIT $5 OFFSET $6"
    )))
    .bind(&f.status)
    .bind(&f.strand)
    .bind(&f.school_year)
    .bind(&q)
    .bind(size)
    .bind(offset)
    .fetch_all(db)
    .await?;
    Ok((rows, total))
}

/// School years with published entries, for the filter.
pub async fn years(db: &PgPool) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT DISTINCT school_year FROM library_entries WHERE status = 'published' ORDER BY 1 DESC",
    )
    .fetch_all(db)
    .await
}

pub async fn submitted_by(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ENTRY} WHERE l.submitted_by = $1 ORDER BY l.submitted_at DESC"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn entry(db: &PgPool, id: i64) -> sqlx::Result<Option<Entry>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{ENTRY} WHERE l.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn insert(db: &PgPool, e: &dto::Entry, file_id: i64, by: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO library_entries (title, authors, abstract, keywords, strand, school_year, file_id, submitted_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(e.title.trim())
    .bind(e.authors.trim())
    .bind(e.abstract_text.trim())
    .bind(e.keywords.trim())
    .bind(&e.strand)
    .bind(&e.school_year)
    .bind(file_id)
    .bind(by)
    .fetch_one(db)
    .await
}

/// Saves changes. A submitter's correction goes back to the queue. False when
/// the entry is no longer in the status it was read with.
pub async fn update(
    db: &PgPool,
    id: i64,
    e: &dto::Entry,
    file_id: i64,
    from: &str,
    to: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE library_entries SET title = $2, authors = $3, abstract = $4, keywords = $5, strand = $6, school_year = $7, \
         file_id = $8, status = $10, reason = CASE WHEN $10 = $9 THEN reason ELSE '' END, \
         submitted_at = CASE WHEN $10 = $9 THEN submitted_at ELSE now() END WHERE id = $1 AND status = $9",
    )
    .bind(id)
    .bind(e.title.trim())
    .bind(e.authors.trim())
    .bind(e.abstract_text.trim())
    .bind(e.keywords.trim())
    .bind(&e.strand)
    .bind(&e.school_year)
    .bind(file_id)
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn decide(
    db: &PgPool,
    id: i64,
    from: &str,
    to: &str,
    reason: &str,
    by: i64,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE library_entries SET status = $3, reason = $4, decided_by = $5, decided_at = now() WHERE id = $1 AND status = $2",
    )
    .bind(id)
    .bind(from)
    .bind(to)
    .bind(reason)
    .bind(by)
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM library_entries WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
