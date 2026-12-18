//! The whole database in one file, and back. Built here rather than on pg_dump,
//! which the server image does not have and which must match the database's version.
//!
//! The file is gzip-compressed text: a first line naming the format, a line of JSON
//! with the update the database was at and each table's columns, then each table's
//! rows in PostgreSQL's COPY text format, each table ending with `\.`, and `END`.
//
// shortcut: compressing and reading the file run on the request's own worker thread,
// so a very large school's backup slows other requests on that worker for its length.

use std::{
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
    path::PathBuf,
};

use chrono::{DateTime, Utc};
use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use sqlx::{Acquire, PgConnection};

use crate::{
    App,
    error::{AppError, Result},
    models::User,
    repositories::{audit, settings},
};

const FORMAT: &str = "SIS-BACKUP 1";
/// Far above a school's database, and still within what one upload should be.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Header {
    /// The last database update applied. A backup goes back only into the same one.
    migration: i64,
    school: String,
    created_at: DateTime<Utc>,
    tables: Vec<Table>,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Table {
    name: String,
    columns: Vec<String>,
}

/// A file in the temporary folder, deleted when dropped.
pub struct TempFile(pub PathBuf);

impl TempFile {
    pub fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "sis-backup-{}.gz",
            hex::encode(rand::random::<[u8; 12]>())
        )))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn io(e: std::io::Error) -> AppError {
    AppError::Internal(format!("backup file: {e}"))
}

fn damaged() -> AppError {
    AppError::BadRequest(
        "The file is damaged or is not a backup from this system. Nothing was changed.".into(),
    )
}

/// A name as SQL, in double quotes.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Every table with its columns, each after the tables it refers to, so rows load in order.
async fn tables(conn: &mut PgConnection) -> Result<Vec<Table>> {
    let all: Vec<(String, Vec<String>)> = sqlx::query_as(
        "SELECT c.relname::text, array_agg(a.attname::text ORDER BY a.attnum) \
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
         JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped AND a.attgenerated = '' \
         WHERE n.nspname = 'public' AND c.relkind = 'r' AND c.relname <> '_sqlx_migrations' \
         GROUP BY c.relname ORDER BY c.relname",
    )
    .fetch_all(&mut *conn)
    .await?;
    let refers: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::text, p.relname::text FROM pg_constraint k \
         JOIN pg_class c ON c.oid = k.conrelid JOIN pg_class p ON p.oid = k.confrelid \
         JOIN pg_namespace n ON n.oid = k.connamespace \
         WHERE k.contype = 'f' AND n.nspname = 'public' AND k.conrelid <> k.confrelid",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut left = all;
    let mut ordered: Vec<Table> = Vec::new();
    while !left.is_empty() {
        let ready = left.iter().position(|(name, _)| {
            refers
                .iter()
                .filter(|(child, _)| child == name)
                .all(|(_, parent)| ordered.iter().any(|t| &t.name == parent))
        });
        let Some(i) = ready else {
            return Err(AppError::Internal(
                "tables refer to each other in a loop".into(),
            ));
        };
        let (name, columns) = left.remove(i);
        ordered.push(Table { name, columns });
    }
    Ok(ordered)
}

async fn migration(conn: &mut PgConnection) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(max(version), 0) FROM _sqlx_migrations WHERE success")
            .fetch_one(conn)
            .await?,
    )
}

/// Writes the whole database, as it was at one moment, to a temporary file.
/// Returns the file and the name to save it under.
pub async fn export(app: &App, actor: &User) -> Result<(TempFile, String)> {
    let file = TempFile::new();
    let mut out = GzEncoder::new(
        BufWriter::new(File::create(&file.0).map_err(io)?),
        Compression::fast(),
    );
    let mut conn = app.db.acquire().await?;
    let mut tx = conn.begin().await?;
    // Every table as of the same moment, even while people keep working.
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let header = Header {
        migration: migration(&mut tx).await?,
        school: sqlx::query_scalar("SELECT school_name FROM settings")
            .fetch_one(&mut *tx)
            .await?,
        created_at: Utc::now(),
        tables: tables(&mut tx).await?,
    };
    writeln!(out, "{FORMAT}").map_err(io)?;
    serde_json::to_writer(&mut out, &header).map_err(|e| AppError::Internal(e.to_string()))?;
    out.write_all(b"\n").map_err(io)?;
    for table in &header.tables {
        let columns: Vec<String> = table.columns.iter().map(|c| quoted(c)).collect();
        let sql = format!(
            "COPY {} ({}) TO STDOUT",
            quoted(&table.name),
            columns.join(", ")
        );
        let mut rows = tx.copy_out_raw(&sql).await?;
        let mut last = b'\n';
        while let Some(chunk) = rows.try_next().await? {
            if let Some(&b) = chunk.last() {
                last = b;
            }
            out.write_all(&chunk).map_err(io)?;
        }
        if last != b'\n' {
            out.write_all(b"\n").map_err(io)?;
        }
        out.write_all(b"\\.\n").map_err(io)?;
    }
    out.write_all(b"END\n").map_err(io)?;
    out.finish().map_err(io)?.flush().map_err(io)?;
    tx.commit().await?;
    drop(conn);
    audit::insert(&app.db, actor.id, "database.export", &header.school).await?;
    let name = format!(
        "sis-backup-{}.gz",
        chrono::Utc::now()
            .with_timezone(&manila())
            .format("%Y-%m-%d-%H%M")
    );
    Ok((file, name))
}

/// Philippine time, which has no daylight saving.
fn manila() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(8 * 3600).expect("UTC+8")
}

/// One line, or None at the end of the file.
fn line(reader: &mut impl BufRead, buf: &mut Vec<u8>) -> Result<Option<()>> {
    buf.clear();
    match reader.read_until(b'\n', buf) {
        Ok(0) => Ok(None),
        Ok(_) => Ok(Some(())),
        Err(_) => Err(damaged()),
    }
}

fn open(path: &PathBuf) -> Result<(BufReader<MultiGzDecoder<File>>, Header)> {
    let mut reader =
        BufReader::with_capacity(1 << 20, MultiGzDecoder::new(File::open(path).map_err(io)?));
    let mut buf = Vec::new();
    line(&mut reader, &mut buf)?.ok_or_else(damaged)?;
    if buf.strip_suffix(b"\n") != Some(FORMAT.as_bytes()) {
        return Err(damaged());
    }
    line(&mut reader, &mut buf)?.ok_or_else(damaged)?;
    let header: Header = serde_json::from_slice(&buf).map_err(|_| damaged())?;
    Ok((reader, header))
}

/// Reads the whole file once, so a cut-off or damaged one is refused before anything is touched.
fn check(path: &PathBuf, migration: i64, tables: &[Table]) -> Result<Header> {
    let (mut reader, header) = open(path)?;
    if header.migration != migration {
        return Err(AppError::BadRequest(format!(
            "This backup is from a different version of the system (database update {}, and this one is at {migration}). \
             Restore it on the same version it was made on. Nothing was changed.",
            header.migration
        )));
    }
    if header.tables != tables {
        return Err(damaged());
    }
    let mut buf = Vec::new();
    for _ in &header.tables {
        loop {
            line(&mut reader, &mut buf)?.ok_or_else(damaged)?;
            if buf == b"\\.\n" {
                break;
            }
        }
    }
    line(&mut reader, &mut buf)?.ok_or_else(damaged)?;
    if buf != b"END\n" || line(&mut reader, &mut buf)?.is_some() {
        return Err(damaged());
    }
    Ok(header)
}

/// Clears what is shown during a restore, however the restore ends.
struct Restoring<'a>(&'a App);

impl Drop for Restoring<'_> {
    fn drop(&mut self) {
        *self.0.restoring.lock().expect("restoring lock") = None;
    }
}

/// Replaces every record with the backup's, all at once or not at all, and leaves
/// maintenance mode on so the Superadmin can check the school before others come back.
/// `during` is what the public settings show while it runs.
pub async fn restore(
    app: &App,
    actor: &User,
    path: &PathBuf,
    during: serde_json::Value,
) -> Result<DateTime<Utc>> {
    let mut conn = app.db.acquire().await?;
    let current = migration(&mut conn).await?;
    let tables = tables(&mut conn).await?;
    let header = check(path, current, &tables)?;

    {
        let mut slot = app.restoring.lock().expect("restoring lock");
        if slot.is_some() {
            return Err(AppError::Conflict("A backup is already being restored"));
        }
        *slot = Some(during);
    }
    let _restoring = Restoring(app);

    let failed = |e: sqlx::Error| {
        AppError::BadRequest(format!(
            "The backup could not be restored, so nothing was changed: {e}"
        ))
    };
    let mut tx = conn.begin().await?;
    let names: Vec<String> = tables.iter().map(|t| quoted(&t.name)).collect();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "TRUNCATE {} RESTART IDENTITY",
        names.join(", ")
    )))
    .execute(&mut *tx)
    .await
    .map_err(failed)?;

    let (mut reader, _) = open(path)?;
    let mut buf = Vec::new();
    let mut batch: Vec<u8> = Vec::with_capacity(1 << 20);
    for table in &header.tables {
        let columns: Vec<String> = table.columns.iter().map(|c| quoted(c)).collect();
        let sql = format!(
            "COPY {} ({}) FROM STDIN",
            quoted(&table.name),
            columns.join(", ")
        );
        let mut copy = tx.copy_in_raw(&sql).await.map_err(failed)?;
        loop {
            line(&mut reader, &mut buf)?.ok_or_else(damaged)?;
            if buf == b"\\.\n" {
                break;
            }
            batch.extend_from_slice(&buf);
            if batch.len() >= 1 << 20 {
                copy.send(batch.as_slice()).await.map_err(failed)?;
                batch.clear();
            }
        }
        if !batch.is_empty() {
            copy.send(batch.as_slice()).await.map_err(failed)?;
            batch.clear();
        }
        copy.finish().await.map_err(failed)?;
    }

    // New records continue after the restored ones.
    let counters: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT s, c.relname::text, a.attname::text FROM pg_class c \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped \
         CROSS JOIN LATERAL pg_get_serial_sequence(quote_ident(c.relname), a.attname) s \
         WHERE n.nspname = 'public' AND c.relkind = 'r' AND s IS NOT NULL",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (sequence, table, column) in counters {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT setval($1, COALESCE((SELECT max({}) FROM {}), 0) + 1, false)",
            quoted(&column),
            quoted(&table)
        )))
        .bind(sequence)
        .execute(&mut *tx)
        .await?;
    }
    settings::set_maintenance(
        &mut *tx,
        true,
        "The school's records were just restored from a backup. Please check back later.",
    )
    .await?;
    tx.commit().await.map_err(failed)?;
    drop(conn);

    // The accounts are now the backup's, so the log names who restored it in words.
    let detail = format!(
        "Restored the backup of {} from {} by {}",
        header.school,
        header
            .created_at
            .with_timezone(&manila())
            .format("%Y-%m-%d %H:%M"),
        actor.email.as_deref().unwrap_or(&actor.full_name)
    );
    audit::system(&app.db, "database.restore", &detail).await?;
    Ok(header.created_at)
}
