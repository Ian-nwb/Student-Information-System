use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct LeaveType {
    pub key: String,
    pub name: String,
    pub days_per_year: f64,
    pub carry_over: f64,
    pub every_day: bool,
}

/// An employee's days of one kind of leave in one year.
#[derive(sqlx::FromRow, Serialize)]
pub struct Credit {
    pub key: String,
    pub name: String,
    pub every_day: bool,
    pub days: f64,
    /// Unused days from the year before.
    pub carried: f64,
    /// `days` was set for this employee, not the usual number.
    pub custom: bool,
    pub used: f64,
    /// Days in requests still waiting for a decision.
    pub pending: f64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct LeaveRequest {
    pub id: i64,
    pub employee_id: i64,
    pub user_id: i64,
    pub full_name: String,
    pub employee_number: String,
    pub leave_type: String,
    pub type_name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// "morning" or "afternoon" for a half day.
    pub half: Option<String>,
    pub reason: String,
    pub has_proof: bool,
    pub status: String,
    pub days: f64,
    pub paid_days: f64,
    pub filed_at: DateTime<Utc>,
    pub decided_by: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub note: String,
    /// HR's own leave is decided by the Owner.
    pub for_owner: bool,
}

/// Unused days an employee can take into this year.
#[derive(sqlx::FromRow, Serialize)]
pub struct CarryOver {
    pub employee_id: i64,
    pub full_name: String,
    pub leave_type: String,
    pub type_name: String,
    pub unused: f64,
    pub carried: f64,
}
