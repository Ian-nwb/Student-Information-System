use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// Contribution rules: percentages, and limits in centavos.
#[derive(sqlx::FromRow, Serialize, Deserialize, Clone)]
pub struct Rates {
    pub sss_employee: f64,
    pub sss_employer: f64,
    pub sss_min_credit: i64,
    pub sss_max_credit: i64,
    pub sss_ec_low: i64,
    pub sss_ec_high: i64,
    pub sss_ec_from: i64,
    pub philhealth: f64,
    pub philhealth_min_salary: i64,
    pub philhealth_max_salary: i64,
    pub pagibig_employee: f64,
    pub pagibig_employer: f64,
    pub pagibig_max_salary: i64,
    /// Percent added from 10 PM to 6 AM.
    pub night_rate: f64,
    /// What is tax-free: allowances per month, then 13th month pay and other benefits per year.
    pub rice_limit: i64,
    pub clothing_limit: i64,
    pub laundry_limit: i64,
    pub medical_limit: i64,
    pub benefits_limit: i64,
}

#[derive(sqlx::FromRow, Serialize, Deserialize, Clone)]
pub struct Bracket {
    pub over_centavos: i64,
    pub base_centavos: i64,
    pub rate: f64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Run {
    pub id: i64,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub status: String,
    pub prepared_by: String,
    pub approved_by: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    pub released_at: Option<DateTime<Utc>>,
    pub note: String,
    /// Whether 13th month pay is included, and the bonus for everyone.
    pub thirteenth: bool,
    pub bonus_label: String,
    pub bonus_percent: f64,
    pub bonus_centavos: i64,
    pub employees: i64,
    pub gross_centavos: i64,
    pub deductions_centavos: i64,
    pub net_centavos: i64,
    /// Payslips with something to fix before approval.
    pub problems: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Payslip {
    pub id: i64,
    pub run_id: i64,
    pub employee_id: i64,
    #[serde(skip)]
    pub user_id: i64,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub status: String,
    pub full_name: String,
    pub employee_number: String,
    pub position: String,
    pub department: String,
    pub bank_account: String,
    pub pay_basis: String,
    pub rate_centavos: i64,
    pub gross_centavos: i64,
    pub deductions_centavos: i64,
    pub net_centavos: i64,
    pub problem: String,
    pub note: String,
    #[sqlx(skip)]
    pub lines: Vec<Line>,
}

#[derive(sqlx::FromRow, Serialize, Clone, Debug, Default)]
pub struct Line {
    pub id: i64,
    #[serde(skip)]
    pub payslip_id: i64,
    pub kind: String,
    pub code: String,
    pub label: String,
    pub detail: String,
    pub amount_centavos: i64,
    pub taxable: bool,
    #[serde(skip)]
    pub loan_id: Option<i64>,
    pub manual: bool,
}

#[derive(sqlx::FromRow, Serialize, Clone)]
pub struct Loan {
    pub id: i64,
    pub employee_id: i64,
    pub full_name: String,
    pub name: String,
    pub total_centavos: i64,
    pub per_cutoff_centavos: i64,
    pub paid_centavos: i64,
    pub stopped: bool,
}
