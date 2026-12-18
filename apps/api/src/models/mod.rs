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
    /// Photos of the campus for the public pages, in order.
    pub cover_urls: Vec<String>,
    /// The Senior High strands the school offers.
    pub strands: Vec<String>,
    pub maintenance_on: bool,
    pub maintenance_message: String,
}

/// Empty and without a date until the school approves one.
#[derive(sqlx::FromRow, Serialize)]
pub struct PrivacyNotice {
    pub notice: String,
    pub approved_on: Option<chrono::NaiveDate>,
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

/// What a school has filled in so far. Nothing here is the value itself.
#[derive(sqlx::FromRow, Serialize)]
pub struct SetupStatus {
    pub school_name: bool,
    pub address: bool,
    pub contact: bool,
    pub logo: bool,
    pub cover: bool,
    pub signatories: bool,
    pub deped_school_id: bool,
    pub privacy_notice: bool,
    pub payment_channel: bool,
    pub receipt: bool,
    /// The current school year, which the rest of the list is about.
    pub school_year: Option<String>,
    pub sections: bool,
    /// Grade levels the school offers but has no section for, in order.
    pub grades_without_sections: Vec<String>,
    /// Grade levels that have a section but no fees, in order.
    pub grades_without_fees: Vec<String>,
    pub due_dates: bool,
    pub enrollment_period: bool,
    pub holidays: bool,
    /// False while the year follows rules nobody compared with the official text.
    pub grading_rules: bool,
    /// When someone last saved the contribution and tax tables.
    pub tax_tables_saved_at: Option<DateTime<Utc>>,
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
pub mod checklist;
pub mod documents;
pub mod enrollment;
pub mod evaluation;
pub mod hr;
pub mod leave;
pub mod library;
pub mod lms;
pub mod payroll;
pub mod prior;
pub mod reports;
pub mod setup;
pub mod site;
pub mod tickets;
