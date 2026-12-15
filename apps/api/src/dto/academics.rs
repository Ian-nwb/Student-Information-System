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
    /// Quizzes, seatwork and projects. A component with activities takes its highest
    /// score and each learner's total from them.
    #[serde(default)]
    #[validate(
        length(max = 60, message = "A class record has at most 60 activities"),
        nested
    )]
    pub activities: Vec<Activity>,
}

#[derive(Deserialize, serde::Serialize, Validate)]
pub struct Activity {
    /// "ww" or "pt".
    pub component: String,
    #[validate(length(min = 1, max = 60, message = "Name each activity, such as Quiz 1"))]
    pub title: String,
    #[validate(range(
        min = 1,
        max = 1000,
        message = "The highest score of an activity is 1 to 1000"
    ))]
    pub max_score: i32,
    #[serde(default)]
    pub scores: Vec<ActivityScore>,
}

#[derive(Deserialize, serde::Serialize, sqlx::FromRow)]
pub struct ActivityScore {
    #[serde(skip_serializing, default)]
    #[sqlx(default)]
    pub activity_id: i64,
    pub enrollment_id: i64,
    pub score: i32,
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
