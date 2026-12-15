use chrono::{NaiveDate, NaiveTime};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct SchoolYear {
    pub id: i64,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub is_current: bool,
    pub downpayment_centavos: i64,
    /// Graded in four quarters, three terms or two semesters.
    pub periods: i16,
    pub grading_rules_id: i32,
    /// The day each period after the first starts; empty for equal parts of the year.
    pub period_starts: Vec<NaiveDate>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct GradingRules {
    pub id: i32,
    pub name: String,
    /// Not yet compared with the official text.
    pub provisional: bool,
    /// The initial grade, in hundredths, that becomes a 75.
    pub passing_initial: i32,
    /// Grades have been submitted under these rules, so they are fixed.
    pub in_use: bool,
    #[sqlx(skip)]
    pub weights: Vec<GradingWeight>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct GradingWeight {
    #[serde(skip)]
    pub rules_id: i32,
    pub grading_group: String,
    pub ww: i32,
    pub pt: i32,
    pub qa: i32,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct GradeLevel {
    pub id: i32,
    pub name: String,
    pub stage: String,
    pub offered: bool,
}

/// A grade level with what it has in the current school year.
#[derive(sqlx::FromRow, Serialize)]
pub struct GradeLevelUse {
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub level: GradeLevel,
    pub sections: i64,
    pub students: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Subject {
    pub id: i64,
    pub grade_level_id: i32,
    pub code: String,
    pub name: String,
    pub grading_group: String,
    /// The subject this is a part of, such as MAPEH for Music.
    pub part_of: Option<i64>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Room {
    pub id: i64,
    pub name: String,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Person {
    pub id: i64,
    pub full_name: String,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Section {
    pub id: i64,
    pub school_year_id: i64,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub name: String,
    pub strand: Option<String>,
    pub capacity: i32,
    pub adviser_id: Option<i64>,
    pub adviser: Option<String>,
    pub offerings: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Slot {
    pub id: i64,
    pub offering_id: i64,
    pub day: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
    pub room_id: Option<i64>,
    pub room: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Offering {
    pub id: i64,
    pub section_id: i64,
    pub subject_id: i64,
    pub subject_code: String,
    pub subject: String,
    pub teacher_id: Option<i64>,
    pub teacher: Option<String>,
    pub semester: Option<i16>,
    #[sqlx(skip)]
    pub slots: Vec<Slot>,
}

/// A row of someone's weekly timetable.
#[derive(sqlx::FromRow, Serialize)]
pub struct TimetableRow {
    pub day: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
    pub room: Option<String>,
    pub subject: String,
    pub section: String,
    pub grade_level: String,
    pub semester: Option<i16>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct FeeItem {
    pub id: i64,
    pub school_year_id: i64,
    pub grade_level_id: i32,
    pub name: String,
    pub amount_centavos: i64,
}
