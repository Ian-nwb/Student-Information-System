use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct Ticket {
    pub id: i64,
    pub department: String,
    pub category: String,
    pub location: String,
    pub priority: String,
    pub description: String,
    #[serde(skip)]
    pub file_id: Option<i64>,
    pub has_photo: bool,
    pub status: String,
    pub filed_by_id: i64,
    pub filed_by: String,
    pub assigned_to_id: Option<i64>,
    pub assigned_to: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub closed_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Comment {
    pub author: String,
    pub event: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Staff {
    pub id: i64,
    pub full_name: String,
}
