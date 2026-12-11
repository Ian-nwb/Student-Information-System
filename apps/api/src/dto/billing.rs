use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize)]
pub struct NewDueDate {
    pub school_year_id: i64,
    pub due_on: NaiveDate,
}

#[derive(Deserialize)]
pub struct DueDate {
    pub due_on: NaiveDate,
}

#[derive(Deserialize, Validate)]
pub struct Onsite {
    pub amount_centavos: i64,
    #[validate(length(max = 60, message = "The note is too long"))]
    #[serde(default)]
    pub reference: String,
}

#[derive(Deserialize, Validate)]
pub struct Reject {
    #[validate(length(
        min = 5,
        max = 300,
        message = "Give a reason the family will understand"
    ))]
    pub reason: String,
}

#[derive(Deserialize, Validate)]
pub struct PaymentDetails {
    #[validate(length(max = 80, message = "The bank name is too long"))]
    pub bank_name: String,
    #[validate(length(max = 120, message = "The account name is too long"))]
    pub bank_account_name: String,
    #[validate(length(max = 40, message = "The account number is too long"))]
    pub bank_account_number: String,
}

#[derive(Deserialize)]
pub struct PaymentFilter {
    #[serde(default)]
    pub status: String,
    pub page: Option<i64>,
}

#[derive(Deserialize)]
pub struct StatementFilter {
    pub school_year_id: Option<i64>,
    #[serde(default)]
    pub q: String,
    /// Only statements with an unpaid balance.
    #[serde(default)]
    pub unpaid: bool,
    pub page: Option<i64>,
}
