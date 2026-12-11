use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, serde::Serialize)]
pub struct Entry {
    pub enrollment_id: i64,
    pub ww: Option<i32>,
    pub pt: Option<i32>,
    pub qa: Option<i32>,
}

#[derive(Deserialize, Validate)]
pub struct SaveSheet {
    #[validate(range(
        min = 0,
        max = 10000,
        message = "Highest possible scores are 0 to 10000"
    ))]
    pub ww_max: i32,
    #[validate(range(
        min = 0,
        max = 10000,
        message = "Highest possible scores are 0 to 10000"
    ))]
    pub pt_max: i32,
    #[validate(range(
        min = 0,
        max = 10000,
        message = "Highest possible scores are 0 to 10000"
    ))]
    pub qa_max: i32,
    #[validate(length(max = 200, message = "Too many rows"))]
    pub entries: Vec<Entry>,
}

#[derive(Deserialize)]
pub struct SheetFilter {
    pub school_year_id: i64,
    pub quarter: i16,
    pub status: Option<String>,
}

#[derive(Deserialize, Validate)]
pub struct Return {
    #[validate(length(min = 5, max = 300, message = "Say what needs to change"))]
    pub reason: String,
}

#[derive(Deserialize)]
pub struct Release {
    pub school_year_id: i64,
    pub quarter: i16,
}

#[derive(Deserialize)]
pub struct Day {
    pub day: NaiveDate,
}

#[derive(Deserialize, serde::Serialize)]
pub struct Mark {
    pub enrollment_id: i64,
    pub status: String,
}

#[derive(Deserialize, Validate)]
pub struct SaveAttendance {
    pub day: NaiveDate,
    #[validate(length(max = 200, message = "Too many rows"))]
    pub entries: Vec<Mark>,
}

/// One CSV row, as the columns chosen by the user read it.
#[derive(Deserialize, serde::Serialize)]
pub struct ImportRow {
    pub line: i32,
    pub student: String,
    pub date: String,
    pub status: String,
}

#[derive(Deserialize, Validate)]
pub struct Import {
    /// The column chosen for each field, remembered for the next import.
    pub mapping: serde_json::Value,
    #[validate(length(
        min = 1,
        max = 5000,
        message = "The file has no rows, or more than 5000"
    ))]
    pub rows: Vec<ImportRow>,
}
