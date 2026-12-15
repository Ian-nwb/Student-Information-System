use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

use super::setup::MAX_CENTAVOS;

#[derive(Deserialize, Validate)]
pub struct DocumentType {
    /// None stops offering the document.
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a fee of zero or more"))]
    pub fee_centavos: Option<i64>,
    #[validate(range(min = 0, max = 60, message = "Enter 0 to 60 processing days"))]
    pub processing_days: i32,
}

#[derive(Deserialize, Validate)]
pub struct NewRequest {
    #[validate(length(min = 1, max = 20, message = "Choose at least one document"))]
    pub document_type_ids: Vec<i64>,
    #[validate(length(min = 3, max = 200, message = "Say what the document is for"))]
    pub purpose: String,
}

#[derive(Deserialize, Validate)]
pub struct GraduateRequest {
    #[validate(length(min = 1, max = 20, message = "Choose at least one document"))]
    pub document_type_ids: Vec<i64>,
    #[validate(length(min = 3, max = 200, message = "Say what the document is for"))]
    pub purpose: String,
    #[validate(length(min = 2, max = 120, message = "Enter your full name"))]
    pub full_name: String,
    #[validate(length(min = 1, max = 30, message = "Enter your student number or LRN"))]
    pub student_number: String,
    pub birthdate: NaiveDate,
    #[validate(email(message = "Enter a valid email"))]
    pub email: String,
    pub phone: String,
    pub consent: bool,
}

#[derive(Deserialize)]
pub struct Approve {
    /// The matching student record. Needed for a graduate's request.
    pub student_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct Advance {
    pub status: String,
}

#[derive(Deserialize, Validate)]
pub struct Cash {
    #[validate(length(max = 60, message = "The note is too long"))]
    #[serde(default)]
    pub reference: String,
    /// Other requests of the same student paid with this one.
    #[serde(default)]
    pub with: Vec<i64>,
}

#[derive(Deserialize)]
pub struct Filter {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub q: String,
    pub page: Option<i64>,
}
