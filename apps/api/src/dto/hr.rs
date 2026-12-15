use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

use super::setup::MAX_CENTAVOS;

#[derive(Deserialize, Validate)]
pub struct NewEmployee {
    pub user_id: i64,
    #[validate(nested)]
    #[serde(flatten)]
    pub details: EmployeeDetails,
}

#[derive(Deserialize, Validate)]
pub struct EmployeeDetails {
    #[validate(length(min = 1, max = 20, message = "Enter the employee number"))]
    pub employee_number: String,
    #[validate(length(min = 2, max = 80, message = "Enter the position"))]
    pub position: String,
    #[validate(length(min = 2, max = 80, message = "Enter the department"))]
    pub department: String,
    pub employment_type: String,
    pub pay_basis: String,
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid rate"))]
    pub rate_centavos: i64,
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid allowance"))]
    pub allowance_centavos: i64,
    #[serde(default)]
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid rice allowance"))]
    pub rice_centavos: i64,
    #[serde(default)]
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid clothing allowance"))]
    pub clothing_centavos: i64,
    #[serde(default)]
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid laundry allowance"))]
    pub laundry_centavos: i64,
    #[serde(default)]
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid medical allowance"))]
    pub medical_centavos: i64,
    #[validate(length(max = 30, message = "The SSS number is too long"))]
    pub sss_number: String,
    #[validate(length(max = 30, message = "The PhilHealth number is too long"))]
    pub philhealth_number: String,
    #[validate(length(max = 30, message = "The Pag-IBIG number is too long"))]
    pub pagibig_number: String,
    #[validate(length(max = 30, message = "The TIN is too long"))]
    pub tin: String,
    #[validate(length(max = 80, message = "The bank account is too long"))]
    pub bank_account: String,
    pub hired_on: NaiveDate,
    pub separated_on: Option<NaiveDate>,
    /// "HH:MM", as sent by a time input. Both or neither.
    pub break_starts_at: Option<String>,
    pub break_ends_at: Option<String>,
    pub shifts: Vec<Shift>,
    /// When a changed schedule takes effect; today if left out. Earlier days keep the old one.
    #[serde(default)]
    pub schedule_from: Option<NaiveDate>,
}

#[derive(Deserialize)]
pub struct Shift {
    pub day: i16,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Deserialize)]
pub struct Range {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

#[derive(Deserialize, Validate)]
pub struct NewEntry {
    pub day: NaiveDate,
    #[validate(nested)]
    #[serde(flatten)]
    pub times: EntryTimes,
}

#[derive(Deserialize, Validate)]
pub struct EntryTimes {
    pub time_in: String,
    pub time_out: Option<String>,
    #[serde(default)]
    pub void: bool,
    #[validate(length(min = 5, max = 300, message = "Give the reason for the change"))]
    pub reason: String,
}

// Serialize is for the validator, which reports the list it is in.
#[derive(Deserialize, serde::Serialize, Validate)]
pub struct Holiday {
    pub day: NaiveDate,
    #[validate(length(min = 2, max = 80, message = "Enter the name of the holiday"))]
    pub name: String,
    /// A regular holiday, or else a special non-working day.
    #[serde(default)]
    pub regular: bool,
}

#[derive(Deserialize, Validate)]
pub struct Holidays {
    #[validate(
        length(min = 1, max = 60, message = "Choose the holidays to add"),
        nested
    )]
    pub holidays: Vec<Holiday>,
}

#[derive(Deserialize, Validate)]
pub struct PhotoRetention {
    #[validate(range(min = 30, max = 365, message = "Enter 30 to 365 days"))]
    pub days: i32,
}
