use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct Entry {
    pub id: i64,
    pub title: String,
    pub authors: String,
    #[serde(rename = "abstract")]
    pub abstract_text: String,
    pub keywords: String,
    pub strand: String,
    pub school_year: String,
    #[serde(skip)]
    pub file_id: i64,
    pub status: String,
    pub reason: String,
    pub submitted_by_id: i64,
    pub submitted_by: String,
    pub submitted_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}
