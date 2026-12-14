use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct User {
    pub id: i64,
    pub email: Option<String>,
    pub full_name: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
    pub active: bool,
    #[serde(skip)]
    pub token_version: i32,
    #[serde(skip)]
    pub locked_until: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub roles: Vec<String>,
    pub role_names: Vec<String>,
}

impl User {
    pub fn has_role(&self, key: &str) -> bool {
        self.roles.iter().any(|r| r == key)
    }
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Role {
    pub key: String,
    pub name: String,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Settings {
    pub school_name: String,
    pub address: String,
    pub contact_email: String,
    pub contact_phone: String,
    pub accent_color: String,
    pub second_color: String,
    pub logo_url: Option<String>,
    /// A photo of the campus for the public pages.
    pub cover_url: Option<String>,
    pub maintenance_on: bool,
    pub maintenance_message: String,
}

/// What printed records carry besides the school's name and address.
#[derive(sqlx::FromRow, Serialize)]
pub struct RecordSettings {
    pub deped_school_id: String,
    pub deped_region: String,
    pub deped_division: String,
    pub deped_district: String,
    pub head_name: String,
    pub head_title: String,
    pub registrar_name: String,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct AuditLog {
    pub id: i64,
    pub actor: Option<String>,
    pub action: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Notification {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub mod academics;
pub mod billing;
pub mod documents;
pub mod enrollment;
pub mod evaluation;
pub mod hr;
pub mod leave;
pub mod library;
pub mod lms;
pub mod payroll;
pub mod reports;
pub mod setup;
pub mod tickets;
