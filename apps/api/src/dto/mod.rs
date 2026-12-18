use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct Login {
    /// An email address, or a student number for students.
    #[validate(length(min = 1, max = 254, message = "Enter your email or student number"))]
    pub login: String,
    #[validate(length(min = 1, max = 72, message = "Enter your password"))]
    pub password: String,
}

#[derive(Deserialize, Validate)]
pub struct SetPassword {
    #[validate(length(equal = 64, message = "This link is not valid"))]
    pub token: String,
    // bcrypt ignores everything past 72 bytes.
    #[validate(length(min = 10, max = 72, message = "Use 10 to 72 characters"))]
    pub password: String,
}

#[derive(Deserialize, Validate)]
pub struct ForgotPassword {
    #[validate(length(min = 1, max = 254, message = "Enter your email or student number"))]
    pub login: String,
}

#[derive(Deserialize, Validate)]
pub struct ChangePassword {
    #[validate(length(min = 1, max = 72, message = "Enter your current password"))]
    pub current: String,
    #[validate(length(min = 10, max = 72, message = "Use 10 to 72 characters"))]
    pub password: String,
}

#[derive(Deserialize, Validate)]
pub struct NewUser {
    #[validate(email(message = "Enter a valid email"))]
    pub email: String,
    #[validate(length(min = 2, max = 120, message = "Enter the full name"))]
    pub full_name: String,
    #[validate(length(min = 1, message = "Choose at least one role"))]
    pub roles: Vec<String>,
}

#[derive(Deserialize, Validate)]
pub struct UpdateUser {
    /// Left out when it stays the same.
    #[validate(email(message = "Enter a valid email address"))]
    pub email: Option<String>,
    #[validate(length(min = 2, max = 120, message = "Enter the full name"))]
    pub full_name: String,
    #[validate(length(min = 1, message = "Choose at least one role"))]
    pub roles: Vec<String>,
    pub active: bool,
}

#[derive(Deserialize)]
pub struct UserQuery {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub role: String,
    pub page: Option<i64>,
}

#[derive(Deserialize)]
pub struct AuditQuery {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    pub page: Option<i64>,
    #[serde(default)]
    pub area: String,
    #[serde(default)]
    pub q: String,
    pub from: Option<chrono::NaiveDate>,
    pub to: Option<chrono::NaiveDate>,
}

#[derive(Deserialize, Validate)]
pub struct Branding {
    #[validate(length(min = 2, max = 120, message = "Enter the school name"))]
    pub school_name: String,
    #[validate(length(max = 200, message = "Address is too long"))]
    pub address: String,
    #[validate(length(max = 254, message = "Contact email is too long"))]
    pub contact_email: String,
    #[validate(length(max = 40, message = "Contact number is too long"))]
    pub contact_phone: String,
    pub accent_color: String,
    #[serde(default = "gold")]
    pub second_color: String,
}

fn gold() -> String {
    "#f2b632".into()
}

#[derive(Deserialize, Validate)]
pub struct PrivacyNotice {
    #[validate(length(
        min = 100,
        max = 20000,
        message = "Write a notice of 100 to 20,000 characters"
    ))]
    pub notice: String,
}

/// What printed records carry besides the school's name and address.
#[derive(Deserialize, Validate)]
pub struct Records {
    #[validate(length(max = 20, message = "The School ID is too long"))]
    pub deped_school_id: String,
    #[validate(length(max = 60, message = "The region is too long"))]
    pub deped_region: String,
    #[validate(length(max = 80, message = "The division is too long"))]
    pub deped_division: String,
    #[validate(length(max = 80, message = "The district is too long"))]
    pub deped_district: String,
    #[validate(length(max = 120, message = "The school head's name is too long"))]
    pub head_name: String,
    #[validate(length(max = 80, message = "The school head's title is too long"))]
    pub head_title: String,
    #[validate(length(max = 120, message = "The Registrar's name is too long"))]
    pub registrar_name: String,
}

#[derive(Deserialize, Validate)]
pub struct Maintenance {
    pub on: bool,
    #[validate(length(max = 300, message = "Keep the message under 300 characters"))]
    pub message: String,
}

#[derive(Deserialize)]
pub struct LoginAs {
    pub role: String,
}

pub mod academics;
pub mod billing;
pub mod checklist;
pub mod documents;
pub mod enrollment;
pub mod evaluation;
pub mod hr;
pub mod import;
pub mod leave;
pub mod library;
pub mod lms;
pub mod payroll;
pub mod prior;
pub mod reports;
pub mod setup;
pub mod site;
pub mod tickets;
