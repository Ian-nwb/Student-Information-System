use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct Apply {
    #[validate(length(min = 1, max = 60, message = "Enter the student's last name"))]
    pub last_name: String,
    #[validate(length(min = 1, max = 60, message = "Enter the student's first name"))]
    pub first_name: String,
    #[validate(length(max = 60, message = "The middle name is too long"))]
    #[serde(default)]
    pub middle_name: String,
    #[validate(length(max = 10, message = "The suffix is too long"))]
    #[serde(default)]
    pub suffix: String,
    pub sex: String,
    pub birthdate: NaiveDate,
    pub lrn: Option<String>,
    #[validate(length(min = 5, max = 200, message = "Enter the home address"))]
    pub address: String,
    #[validate(email(message = "Enter a valid student email, or leave it blank"))]
    pub student_email: Option<String>,
    #[validate(range(min = -2, max = 12, message = "Choose a grade level"))]
    pub grade_level_id: i32,
    pub strand: Option<String>,
    pub kind: String,
    #[validate(length(max = 120, message = "The previous school name is too long"))]
    #[serde(default)]
    pub previous_school: String,
    #[validate(length(
        min = 2,
        max = 120,
        message = "Enter the parent or guardian's full name"
    ))]
    pub guardian_name: String,
    #[validate(length(min = 2, max = 40, message = "Enter the relationship to the student"))]
    pub guardian_relationship: String,
    #[validate(email(message = "Enter a valid parent or guardian email"))]
    pub guardian_email: String,
    pub guardian_phone: String,
    pub consent: bool,
}

/// Corrected details of a student, with the rules of the application form.
#[derive(Deserialize, Validate)]
pub struct Correct {
    #[validate(length(min = 1, max = 60, message = "Enter the student's last name"))]
    pub last_name: String,
    #[validate(length(min = 1, max = 60, message = "Enter the student's first name"))]
    pub first_name: String,
    #[validate(length(max = 60, message = "The middle name is too long"))]
    #[serde(default)]
    pub middle_name: String,
    #[validate(length(max = 10, message = "The suffix is too long"))]
    #[serde(default)]
    pub suffix: String,
    pub sex: String,
    pub birthdate: NaiveDate,
    pub lrn: Option<String>,
    #[validate(length(min = 5, max = 200, message = "Enter the home address"))]
    pub address: String,
    #[validate(email(message = "Enter a valid student email, or leave it blank"))]
    pub student_email: Option<String>,
    #[validate(length(max = 120, message = "The previous school name is too long"))]
    #[serde(default)]
    pub previous_school: String,
    #[validate(length(
        min = 2,
        max = 120,
        message = "Enter the parent or guardian's full name"
    ))]
    pub guardian_name: String,
    #[validate(length(min = 2, max = 40, message = "Enter the relationship to the student"))]
    pub guardian_relationship: String,
    #[validate(email(message = "Enter a valid parent or guardian email"))]
    pub guardian_email: String,
    pub guardian_phone: String,
    #[validate(length(min = 5, max = 300, message = "Say why the details are corrected"))]
    pub reason: String,
}

#[derive(Deserialize)]
pub struct Reenroll {
    pub strand: Option<String>,
    pub consent: bool,
}

#[derive(Deserialize, Validate)]
pub struct Period {
    pub opens_on: Option<NaiveDate>,
    pub closes_on: Option<NaiveDate>,
    pub document_mode: String,
}

#[derive(Deserialize)]
pub struct Register {
    pub section_id: i64,
}

/// Several students of one section, moved together.
#[derive(Deserialize, Validate)]
pub struct TransferMany {
    #[validate(length(min = 1, max = 100, message = "Choose the students to move"))]
    pub enrollment_ids: Vec<i64>,
    #[serde(flatten)]
    #[validate(nested)]
    pub to: Transfer,
}

#[derive(Deserialize, Validate)]
pub struct Transfer {
    pub section_id: i64,
    #[validate(length(min = 5, max = 300, message = "Say why the student is moved"))]
    pub reason: String,
}

#[derive(Deserialize, Validate)]
pub struct Reject {
    #[validate(length(
        min = 5,
        max = 500,
        message = "Give a reason the family will understand"
    ))]
    pub reason: String,
}

#[derive(Deserialize)]
pub struct CompleteDocument {
    pub complete: bool,
}

#[derive(Deserialize)]
pub struct Filter {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    pub school_year_id: Option<i64>,
    #[serde(default)]
    pub status: String,
    pub grade_level_id: Option<i32>,
    #[serde(default)]
    pub q: String,
    pub page: Option<i64>,
}
