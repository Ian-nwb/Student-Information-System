use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

/// Applications and seats of one grade level, or of one strand in Senior High.
#[derive(sqlx::FromRow, Serialize)]
pub struct GradeEnrollment {
    pub grade_level: String,
    pub strand: Option<String>,
    pub sections: i64,
    pub capacity: i64,
    /// Submitted or under review.
    pub applied: i64,
    /// In a section, waiting for the downpayment.
    pub registered: i64,
    pub enrolled: i64,
    pub male: i64,
    pub female: i64,
    /// Dropped or withdrawn.
    pub dropped: i64,
}

/// Money in (a posted payment) or out (a refund, below zero).
#[derive(sqlx::FromRow, Serialize)]
pub struct CollectionRow {
    pub day: NaiveDate,
    pub at: DateTime<Utc>,
    pub receipt_number: Option<i64>,
    pub student_name: String,
    pub student_number: Option<String>,
    /// School fees, the name of a document, or the reason of a refund.
    pub paid_for: String,
    pub method: String,
    pub reference: String,
    pub amount_centavos: i64,
    pub handled_by: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct TicketSummary {
    pub department: String,
    pub category: String,
    pub filed: i64,
    pub unresolved: i64,
    pub resolved: i64,
    /// From filing to resolved, on average.
    pub hours: Option<f64>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Receivables {
    /// Fees less discounts.
    pub billed_centavos: i64,
    /// Payments less refunds.
    pub collected_centavos: i64,
    /// Only what students still owe, not reduced by those who paid ahead.
    pub balance_centavos: i64,
    pub with_balance: i64,
    pub pending_centavos: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Month {
    pub month: NaiveDate,
    pub amount_centavos: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct OpenTickets {
    pub department: String,
    pub unassigned: i64,
    pub being_handled: i64,
    pub urgent: i64,
}
