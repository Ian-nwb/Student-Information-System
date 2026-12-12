use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

use super::setup::MAX_CENTAVOS;
use crate::models::payroll::{Bracket, Rates};

#[derive(Deserialize)]
pub struct NewRun {
    /// The 1st or the 16th of a month.
    pub starts_on: NaiveDate,
}

#[derive(Deserialize, Validate)]
pub struct Step {
    /// The status to move to. "draft" sends a submitted payroll back.
    pub status: String,
    #[serde(default)]
    #[validate(length(max = 300, message = "The note is too long"))]
    pub note: String,
}

#[derive(Deserialize, Validate)]
pub struct Adjustment {
    pub earning: bool,
    #[validate(length(min = 3, max = 80, message = "Say what the adjustment is for"))]
    pub label: String,
    #[validate(range(min = 1, max = MAX_CENTAVOS, message = "Enter a valid amount"))]
    pub amount_centavos: i64,
    #[serde(default)]
    pub taxable: bool,
    /// Counts toward the yearly tax-free limit, with 13th month pay.
    #[serde(default)]
    pub bonus: bool,
}

/// Extra pay for everyone in a run. All blank removes it.
#[derive(Deserialize, Validate)]
pub struct Extras {
    pub thirteenth: bool,
    #[validate(length(max = 80, message = "The name of the bonus is too long"))]
    pub bonus_label: String,
    /// Percent of a month's pay.
    #[validate(range(min = 0.0, max = 500.0, message = "Enter 0 to 500 percent"))]
    pub bonus_percent: f64,
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid amount"))]
    pub bonus_centavos: i64,
}

#[derive(Deserialize, Validate)]
pub struct NewLoan {
    pub employee_id: i64,
    #[validate(length(min = 3, max = 80, message = "Enter the name of the loan"))]
    pub name: String,
    #[validate(range(min = 1, max = MAX_CENTAVOS, message = "Enter a valid total"))]
    pub total_centavos: i64,
    #[validate(range(min = 1, max = MAX_CENTAVOS, message = "Enter a valid amount per payroll"))]
    pub per_cutoff_centavos: i64,
}

#[derive(Deserialize)]
pub struct AllRates {
    #[serde(flatten)]
    pub rates: Rates,
    pub brackets: Vec<Bracket>,
}

#[derive(Deserialize)]
pub struct Overtime {
    pub day: NaiveDate,
    pub minutes: i32,
}

#[derive(Deserialize)]
pub struct Remittance {
    /// Any day of the month.
    pub month: NaiveDate,
    pub agency: String,
}
