use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize, Clone)]
pub struct Employee {
    pub id: i64,
    pub user_id: i64,
    pub full_name: String,
    pub email: Option<String>,
    pub employee_number: String,
    pub position: String,
    pub department: String,
    pub employment_type: String,
    pub pay_basis: String,
    pub rate_centavos: i64,
    pub allowance_centavos: i64,
    /// Allowances per month that are tax-free up to a limit.
    pub rice_centavos: i64,
    pub clothing_centavos: i64,
    pub laundry_centavos: i64,
    pub medical_centavos: i64,
    pub sss_number: String,
    pub philhealth_number: String,
    pub pagibig_number: String,
    pub tin: String,
    pub bank_account: String,
    pub hired_on: NaiveDate,
    pub separated_on: Option<NaiveDate>,
    pub break_starts_at: Option<NaiveTime>,
    pub break_ends_at: Option<NaiveTime>,
    /// The schedule in effect today.
    #[sqlx(skip)]
    pub shifts: Vec<Shift>,
    /// Every schedule with the day it starts, the earliest first.
    #[sqlx(skip)]
    pub schedules: Vec<Schedule>,
}

#[derive(Serialize, Clone)]
pub struct Schedule {
    pub starts_on: NaiveDate,
    pub shifts: Vec<Shift>,
}

impl Employee {
    /// The working hours of the schedule in effect on `day`: the latest that started by
    /// then, or the first one for days before it.
    pub fn shifts_on(&self, day: NaiveDate) -> &[Shift] {
        self.schedules
            .iter()
            .rev()
            .find(|s| s.starts_on <= day)
            .or(self.schedules.first())
            .map_or(&self.shifts, |s| &s.shifts)
    }
}

#[derive(sqlx::FromRow, Serialize, Clone)]
pub struct Shift {
    /// 1 is Monday, 7 is Sunday.
    pub day: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
}

/// A staff account that has no employee record yet.
#[derive(sqlx::FromRow, Serialize)]
pub struct Candidate {
    pub user_id: i64,
    pub full_name: String,
    pub email: Option<String>,
    pub roles: String,
}

#[derive(sqlx::FromRow, Serialize, Clone)]
pub struct TimeEntry {
    pub id: i64,
    #[serde(skip)]
    pub employee_id: i64,
    pub day: NaiveDate,
    pub time_in: NaiveTime,
    pub time_out: Option<NaiveTime>,
    pub has_in_photo: bool,
    pub has_out_photo: bool,
    pub void: bool,
    pub edited_by: Option<String>,
    pub edited_at: Option<DateTime<Utc>>,
    pub edit_reason: String,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Holiday {
    pub day: NaiveDate,
    pub name: String,
    /// A regular holiday, or else a special non-working day.
    pub regular: bool,
}

#[derive(Serialize, Clone)]
pub struct DayLeave {
    pub name: String,
    /// "morning" or "afternoon" for a half day.
    pub half: Option<String>,
    /// 1 or 0.5, and how much of it is paid.
    pub length: f64,
    pub paid: f64,
}

/// One calendar day of an employee's time record. Minutes are against the work schedule.
#[derive(Serialize)]
pub struct Day {
    pub day: NaiveDate,
    pub starts_at: Option<NaiveTime>,
    pub ends_at: Option<NaiveTime>,
    pub holiday: Option<String>,
    /// Approved leave on a working day.
    pub leave: Option<DayLeave>,
    pub entries: Vec<TimeEntry>,
    /// 1, or 0.5 when the other half of the day was leave.
    pub absent: f64,
    /// A past day with a time in but no time out, for HR to complete.
    pub incomplete: bool,
    pub late: i32,
    pub undertime: i32,
    pub overtime: i32,
    /// Overtime minutes HR approved for pay. None until HR decides.
    pub overtime_approved: Option<i32>,
}

#[derive(Serialize, Default)]
pub struct Totals {
    pub present: i32,
    pub absent: f64,
    /// Days of paid leave, and days of leave without pay.
    pub leave: f64,
    pub unpaid_leave: f64,
    pub incomplete: i32,
    pub late: i32,
    pub undertime: i32,
    pub overtime: i32,
    pub overtime_approved: i32,
}

/// An employee's time record for a date range, without pay details.
#[derive(Serialize)]
pub struct TimeRecord {
    pub employee_id: i64,
    pub full_name: String,
    pub employee_number: String,
    pub position: String,
    pub department: String,
    pub has_schedule: bool,
    pub totals: Totals,
    pub days: Vec<Day>,
}
