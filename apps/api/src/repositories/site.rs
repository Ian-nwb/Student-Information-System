use sqlx::{PgPool, types::Json};

use crate::{
    dto::site::Page as Input,
    models::site::{Block, Entry, Link, Page},
};

/// The columns of an `Entry`, as a literal so the queries stay static.
macro_rules! entry {
    () => {
        "id, kind, slug, title, summary, published, in_menu, on_front, published_on, updated_at, \
     (SELECT b->>'url' FROM jsonb_array_elements(blocks) WITH ORDINALITY e(b, n) \
      WHERE b->>'type' = 'image' ORDER BY n LIMIT 1) AS image"
    };
}

/// Everything, for the people who edit the site: the front page, pages in menu order, then news.
pub async fn all(db: &PgPool) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as(concat!(
        "SELECT ", entry!(), " FROM site_pages \
         ORDER BY kind = 'home' DESC, kind = 'page' DESC, CASE WHEN kind = 'page' THEN position END, \
         published_on DESC NULLS FIRST, id DESC"))
    .fetch_all(db)
    .await
}

pub async fn get(db: &PgPool, id: i64) -> sqlx::Result<Option<Page>> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry!(),
        ", blocks FROM site_pages WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// A published page or news post.
pub async fn public(db: &PgPool, slug: &str) -> sqlx::Result<Option<Page>> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry!(),
        ", blocks FROM site_pages WHERE slug = $1 AND published AND kind <> 'home'"
    ))
    .bind(slug)
    .fetch_optional(db)
    .await
}

pub async fn home(db: &PgPool) -> sqlx::Result<Page> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry!(),
        ", blocks FROM site_pages WHERE kind = 'home'"
    ))
    .fetch_one(db)
    .await
}

pub async fn menu(db: &PgPool) -> sqlx::Result<Vec<Link>> {
    sqlx::query_as(
        "SELECT slug, title FROM site_pages WHERE kind = 'page' AND published AND in_menu ORDER BY position, id",
    )
    .fetch_all(db)
    .await
}

/// Pages shown on the front page, in menu order.
pub async fn featured(db: &PgPool) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry!(),
        " FROM site_pages WHERE kind = 'page' AND published AND on_front ORDER BY position, id"
    ))
    .fetch_all(db)
    .await
}

pub async fn news(db: &PgPool, limit: i64) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry!(),
        " FROM site_pages WHERE kind = 'news' AND published \
         ORDER BY published_on DESC, id DESC LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(db)
    .await
}

/// The slugs that start like this one, to find one not yet taken.
pub async fn slugs_like(db: &PgPool, base: &str) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar("SELECT slug FROM site_pages WHERE slug = $1 OR slug LIKE $1 || '-%'")
        .bind(base)
        .fetch_all(db)
        .await
}

pub async fn insert(db: &PgPool, kind: &str, slug: &str, p: &Input) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO site_pages (kind, slug, title, summary, blocks, published, in_menu, on_front, published_on, position) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, \
                 CASE WHEN $6 THEN COALESCE($9, (now() AT TIME ZONE 'Asia/Manila')::date) ELSE $9 END, \
                 (SELECT COALESCE(max(position), 0) + 1 FROM site_pages)) \
         RETURNING id",
    )
    .bind(kind)
    .bind(slug)
    .bind(p.title.trim())
    .bind(p.summary.trim())
    .bind(Json(&p.blocks))
    .bind(p.published)
    .bind(p.in_menu && kind == "page")
    .bind(p.on_front && kind == "page")
    .bind(p.published_on)
    .fetch_one(db)
    .await
}

/// Saves the page and returns the blocks it had, or None when there is no such page.
pub async fn update(db: &PgPool, id: i64, p: &Input) -> sqlx::Result<Option<Vec<Block>>> {
    let before: Option<Json<Vec<Block>>> = sqlx::query_scalar(
        "UPDATE site_pages n SET title = $2, summary = $3, blocks = $4, published = $5, \
         in_menu = $6 AND n.kind = 'page', on_front = $7 AND n.kind = 'page', \
         published_on = CASE WHEN $5 THEN COALESCE($8, o.published_on, (now() AT TIME ZONE 'Asia/Manila')::date) \
                        ELSE COALESCE($8, o.published_on) END, \
         updated_at = now() \
         FROM site_pages o WHERE n.id = $1 AND o.id = n.id RETURNING o.blocks",
    )
    .bind(id)
    .bind(p.title.trim())
    .bind(p.summary.trim())
    .bind(Json(&p.blocks))
    .bind(p.published)
    .bind(p.in_menu)
    .bind(p.on_front)
    .bind(p.published_on)
    .fetch_optional(db)
    .await?;
    Ok(before.map(|b| b.0))
}

/// Deletes a page or news post and returns its blocks. The front page stays.
pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<Option<(String, Vec<Block>)>> {
    let gone: Option<(String, Json<Vec<Block>>)> = sqlx::query_as(
        "DELETE FROM site_pages WHERE id = $1 AND kind <> 'home' RETURNING title, blocks",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(gone.map(|(title, blocks)| (title, blocks.0)))
}

/// Puts pages in this order. False unless `ids` are exactly the pages there are.
pub async fn order(db: &PgPool, ids: &[i64]) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let pages: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM site_pages WHERE kind = 'page' ORDER BY id FOR UPDATE")
            .fetch_all(&mut *tx)
            .await?;
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    if sorted != pages {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE site_pages p SET position = o.n FROM unnest($1::bigint[]) WITH ORDINALITY o(id, n) WHERE p.id = o.id",
    )
    .bind(ids)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}
