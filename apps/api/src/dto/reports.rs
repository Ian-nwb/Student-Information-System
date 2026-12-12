use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Enrollment {
    pub school_year_id: i64,
}

#[derive(Deserialize)]
pub struct Range {
    pub from: NaiveDate,
    pub to: NaiveDate,
}
