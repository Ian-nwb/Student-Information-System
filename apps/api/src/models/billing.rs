use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct DueDate {
    pub id: i64,
    pub school_year_id: i64,
    pub due_on: NaiveDate,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct FeeLine {
    pub name: String,
    pub amount_centavos: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Payment {
    pub id: i64,
    /// A payment is for school fees (an enrollment) or for one document request.
    pub enrollment_id: Option<i64>,
    pub document_request_id: Option<i64>,
    pub document: Option<String>,
    pub student_name: String,
    pub student_number: Option<String>,
    pub grade_level: Option<String>,
    pub school_year: Option<String>,
    pub method: String,
    pub amount_centavos: i64,
    pub reference: String,
    pub has_file: bool,
    pub status: String,
    pub rejection_reason: String,
    pub submitted_by: Option<String>,
    pub submitted_at: DateTime<Utc>,
    pub decided_by: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub receipt_number: Option<i64>,
    /// Several document requests paid at once share the batch of the first.
    pub batch_id: Option<i64>,
    /// Payments in the batch (1 when alone) and their total.
    pub batch_size: i64,
    pub batch_total_centavos: i64,
    /// The requests of the batch, on the receipt and the Cashier's review.
    #[sqlx(skip)]
    pub batch: Vec<BatchItem>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct BatchItem {
    pub payment_id: i64,
    pub document_request_id: i64,
    pub document: String,
    pub student_name: String,
    pub amount_centavos: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct StatementRow {
    pub enrollment_id: i64,
    pub student_name: String,
    pub student_number: Option<String>,
    pub grade_level: String,
    pub section: Option<String>,
    pub status: String,
    pub total_centavos: i64,
    pub paid_centavos: i64,
    pub pending_centavos: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Installment {
    pub label: String,
    pub due_on: Option<NaiveDate>,
    pub amount_centavos: i64,
    pub paid_centavos: i64,
    pub past_due: bool,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Statement {
    pub enrollment_id: i64,
    pub student_id: i64,
    pub student_name: String,
    pub student_number: Option<String>,
    pub school_year: String,
    pub grade_level: String,
    pub strand: Option<String>,
    pub section: Option<String>,
    pub status: String,
    pub guardian_name: String,
    pub guardian_email: String,
    pub downpayment_centavos: i64,
    /// Paid for this school year before the school used this system.
    pub paid_before_centavos: i64,
    pub withdrawn_on: Option<NaiveDate>,
    pub withdrawal_reason: String,
    /// The downpayment is due when the enrollment period closes.
    pub enrollment_closes_on: Option<NaiveDate>,
    #[sqlx(skip)]
    pub fees: Vec<FeeLine>,
    #[sqlx(skip)]
    pub discounts: Vec<Discount>,
    #[sqlx(skip)]
    pub refunds: Vec<Refund>,
    #[sqlx(skip)]
    pub fees_centavos: i64,
    #[sqlx(skip)]
    pub discount_centavos: i64,
    #[sqlx(skip)]
    pub refunded_centavos: i64,
    /// Fees less discounts: what the student owes in all.
    #[sqlx(skip)]
    pub total_centavos: i64,
    /// Posted payments less refunds.
    #[sqlx(skip)]
    pub paid_centavos: i64,
    #[sqlx(skip)]
    pub pending_centavos: i64,
    #[sqlx(skip)]
    pub balance_centavos: i64,
    #[sqlx(skip)]
    pub past_due_centavos: i64,
    #[sqlx(skip)]
    pub installments: Vec<Installment>,
    #[sqlx(skip)]
    pub payments: Vec<Payment>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct PaymentDetails {
    pub bank_name: String,
    pub bank_account_name: String,
    pub bank_account_number: String,
    pub has_qr: bool,
    pub receipt_title: String,
    pub receipt_tin: String,
    pub receipt_header: String,
    pub receipt_footer: String,
    pub next_receipt_number: i64,
    pub refund_charge_before_pct: i16,
    pub refund_charge_week1_pct: i16,
    pub refund_charge_week2_pct: i16,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Discount {
    pub id: i64,
    pub name: String,
    pub amount_centavos: i64,
    pub granted_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Refund {
    pub id: i64,
    pub amount_centavos: i64,
    pub reason: String,
    pub created_by: Option<String>,
    pub created_at: DateTime<Utc>,
}
