use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct ClassRow {
    pub offering_id: i64,
    pub subject_code: String,
    pub subject_name: String,
    pub section: String,
    pub grade_level: String,
    pub semester: Option<i16>,
    pub teacher: Option<String>,
    pub posts: i64,
    pub last_post_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Post {
    pub id: i64,
    pub offering_id: Option<i64>,
    pub author_id: i64,
    pub author: String,
    pub title: String,
    pub body: String,
    pub link: String,
    #[serde(skip)]
    pub file_id: Option<i64>,
    pub file_name: String,
    pub created_at: DateTime<Utc>,
    pub edited_at: Option<DateTime<Utc>>,
    pub email_to: Vec<String>,
    pub email_grades: Vec<i32>,
    pub email_total: i32,
    pub email_sent: i32,
    /// False while the emails are still going out.
    pub email_done: bool,
}
