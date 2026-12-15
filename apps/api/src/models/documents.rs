use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

use super::billing::Payment;

#[derive(sqlx::FromRow, Serialize)]
pub struct DocumentType {
    pub id: i64,
    pub name: String,
    /// None until the Registrar sets it; the document is not offered before that.
    pub fee_centavos: Option<i64>,
    pub processing_days: i32,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct DocumentRequest {
    pub id: i64,
    pub document: String,
    pub document_key: String,
    pub fee_centavos: i64,
    pub processing_days: i32,
    pub purpose: String,
    pub status: String,
    pub rejection_reason: String,
    /// Sent from a student or parent account, not from the public graduate form.
    pub portal: bool,
    pub student_id: Option<i64>,
    pub student_name: Option<String>,
    pub student_number: Option<String>,
    pub requester: String,
    pub contact_email: Option<String>,
    pub graduate_number: Option<String>,
    pub graduate_birthdate: Option<NaiveDate>,
    pub graduate_phone: Option<String>,
    pub requested_at: DateTime<Utc>,
    pub ready_on: Option<NaiveDate>,
    pub released_at: Option<DateTime<Utc>>,
    pub released_by: Option<String>,
    /// The fee is posted, or there is none.
    pub paid: bool,
    pub payment_pending: bool,
    #[sqlx(skip)]
    pub payments: Vec<Payment>,
    /// Student records that may belong to the graduate, for the Registrar to pick from.
    #[sqlx(skip)]
    pub candidates: Vec<Candidate>,
    /// Other unpaid requests of the same student, for the Cashier to take in one payment.
    #[sqlx(skip)]
    pub payable_with: Vec<Payable>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Payable {
    pub id: i64,
    pub document: String,
    pub fee_centavos: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Candidate {
    pub id: i64,
    pub name: String,
    pub student_number: String,
    pub birthdate: NaiveDate,
    pub last_enrolled: Option<String>,
}
