use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct NewLeave {
    pub leave_type: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// "morning" or "afternoon", for one day only.
    pub half: Option<String>,
    #[validate(length(min = 3, max = 300, message = "Give the reason for the leave"))]
    pub reason: String,
}

#[derive(Deserialize, Validate)]
pub struct Decision {
    /// "approved" or "rejected" for a pending request, "cancelled" for an approved one.
    pub status: String,
    #[serde(default)]
    #[validate(length(max = 300, message = "The note is too long"))]
    pub note: String,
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

#[derive(Deserialize)]
pub struct Year {
    pub year: i32,
}

#[derive(Deserialize, Validate)]
pub struct TypeDays {
    #[validate(range(min = 0.0, max = 366.0, message = "Enter 0 to 366 days"))]
    pub days: f64,
    #[validate(range(min = 0.0, max = 366.0, message = "Enter 0 to 366 days"))]
    pub carry_over: f64,
}

#[derive(Deserialize, Validate)]
pub struct CreditDays {
    #[validate(range(min = 2000, max = 2100, message = "Choose a valid year"))]
    pub year: i32,
    /// None goes back to the usual number.
    #[validate(range(min = 0.0, max = 366.0, message = "Enter 0 to 366 days"))]
    pub days: Option<f64>,
    #[validate(range(min = 0.0, max = 366.0, message = "Enter 0 to 366 days"))]
    pub carried: f64,
}
