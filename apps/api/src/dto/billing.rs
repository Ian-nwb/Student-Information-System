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

/// What the Cashier actually received, when it differs from what the family reported.
#[derive(Deserialize, Default)]
pub struct Post {
    pub amount_centavos: Option<i64>,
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
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub status: String,
    pub page: Option<i64>,
}

#[derive(Deserialize)]
pub struct StatementFilter {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    pub school_year_id: Option<i64>,
    #[serde(default)]
    pub q: String,
    /// Only statements with an unpaid balance.
    #[serde(default)]
    pub unpaid: bool,
    pub page: Option<i64>,
}

#[derive(Deserialize, Validate)]
pub struct ReceiptSettings {
    #[validate(length(min = 1, max = 60, message = "Enter the receipt title"))]
    pub receipt_title: String,
    #[validate(length(max = 30, message = "The TIN is too long"))]
    pub receipt_tin: String,
    #[validate(length(max = 500, message = "The header is too long"))]
    pub receipt_header: String,
    #[validate(length(max = 500, message = "The footer is too long"))]
    pub receipt_footer: String,
    #[validate(range(
        min = 1,
        max = 999_999_999,
        message = "Enter a receipt number from 1 to 999999999"
    ))]
    pub next_receipt_number: i64,
}

#[derive(Deserialize, Validate)]
pub struct NewDiscount {
    #[validate(length(min = 2, max = 120, message = "Name the scholarship or discount"))]
    pub name: String,
    pub amount_centavos: i64,
}

#[derive(Deserialize, Validate)]
pub struct NewRefund {
    pub amount_centavos: i64,
    #[validate(length(min = 5, max = 300, message = "Give the reason for the refund"))]
    pub reason: String,
}

#[derive(Deserialize, Validate)]
pub struct RefundPolicy {
    #[validate(range(min = 0, max = 100, message = "Enter a percentage from 0 to 100"))]
    pub before_pct: i16,
    #[validate(range(min = 0, max = 100, message = "Enter a percentage from 0 to 100"))]
    pub week1_pct: i16,
    #[validate(range(min = 0, max = 100, message = "Enter a percentage from 0 to 100"))]
    pub week2_pct: i16,
}

#[derive(Deserialize, Validate)]
pub struct Withdraw {
    pub withdrawn_on: chrono::NaiveDate,
    #[validate(length(min = 5, max = 300, message = "Give the reason for withdrawing"))]
    pub reason: String,
}
