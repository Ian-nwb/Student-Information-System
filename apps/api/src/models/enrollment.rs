use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct Period {
    pub id: i64,
    pub name: String,
    pub is_current: bool,
    pub enrollment_opens_on: Option<NaiveDate>,
    pub enrollment_closes_on: Option<NaiveDate>,
    pub document_mode: String,
    pub is_open: bool,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ApplicationRow {
    pub id: i64,
    pub school_year: String,
    pub student_name: String,
    pub lrn: Option<String>,
    pub grade_level: String,
    pub strand: Option<String>,
    pub kind: String,
    pub status: String,
    pub section: Option<String>,
    pub submitted_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Application {
    pub id: i64,
    pub school_year_id: i64,
    pub school_year: String,
    pub document_mode: String,
    pub student_id: i64,
    pub student_number: Option<String>,
    pub lrn: Option<String>,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: String,
    pub suffix: String,
    pub sex: String,
    pub birthdate: NaiveDate,
    pub address: String,
    pub student_email: Option<String>,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub strand: Option<String>,
    pub kind: String,
    pub status: String,
    pub section_id: Option<i64>,
    pub section: Option<String>,
    pub previous_school: String,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_email: String,
    pub guardian_phone: String,
    pub consent_at: DateTime<Utc>,
    pub rejection_reason: String,
    pub submitted_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub decided_by: Option<String>,
    #[sqlx(skip)]
    pub documents: Vec<Document>,
    #[sqlx(skip)]
    pub possible_duplicates: Vec<Duplicate>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Document {
    pub kind: String,
    pub uploaded: bool,
    pub bring_onsite: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub completed_by: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Duplicate {
    pub student_id: i64,
    pub name: String,
    pub student_number: Option<String>,
    pub lrn: Option<String>,
    pub birthdate: NaiveDate,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct SectionOption {
    pub id: i64,
    pub name: String,
    pub strand: Option<String>,
    pub capacity: i32,
    pub filled: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ClassListRow {
    pub enrollment_id: i64,
    pub student_number: Option<String>,
    pub lrn: Option<String>,
    pub name: String,
    pub sex: String,
    pub status: String,
}

/// What an applicant sees on the document upload page.
#[derive(sqlx::FromRow, Serialize)]
pub struct ApplicantView {
    pub id: i64,
    pub student_name: String,
    pub school_year: String,
    pub grade_level: String,
    pub status: String,
    pub document_mode: String,
    #[sqlx(skip)]
    pub documents: Vec<Document>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct MyEnrollment {
    pub id: i64,
    #[serde(skip)]
    pub student_id: i64,
    #[serde(skip)]
    pub school_year_id: i64,
    #[serde(skip)]
    pub grade_level_id: i32,
    pub school_year: String,
    pub grade_level: String,
    pub strand: Option<String>,
    pub section: Option<String>,
    pub status: String,
    pub rejection_reason: String,
    /// Set for registered and enrolled students.
    #[sqlx(skip)]
    pub balance_centavos: Option<i64>,
    #[sqlx(skip)]
    pub past_due_centavos: Option<i64>,
}

#[derive(Serialize)]
pub struct MyStudent {
    pub id: i64,
    pub name: String,
    pub student_number: Option<String>,
    pub enrollments: Vec<MyEnrollment>,
    /// Set when the student can apply for the open enrollment period.
    pub can_enroll: Option<NextEnrollment>,
}

#[derive(Serialize)]
pub struct NextEnrollment {
    pub school_year: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    /// Moving up to Grade 11 needs a strand chosen.
    pub needs_strand: bool,
}
