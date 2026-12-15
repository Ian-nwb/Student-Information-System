use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

/// 1,000,000,000.00 pesos, far above any school fee.
pub const MAX_CENTAVOS: i64 = 100_000_000_000;

#[derive(Deserialize, Validate)]
pub struct SchoolYear {
    #[validate(length(min = 4, max = 20, message = "Enter a name such as 2026-2027"))]
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid downpayment"))]
    pub downpayment_centavos: i64,
    #[serde(default = "quarters")]
    #[validate(range(min = 2, max = 4, message = "Choose quarters, terms or semesters"))]
    pub periods: i16,
    #[serde(default = "rules_of_2015")]
    pub grading_rules_id: i32,
    /// The day each period after the first starts. Left empty, the year is split evenly.
    #[serde(default)]
    pub period_starts: Vec<NaiveDate>,
}

fn quarters() -> i16 {
    4
}

fn rules_of_2015() -> i32 {
    1
}

#[derive(Deserialize)]
pub struct GradingWeight {
    pub grading_group: String,
    pub ww: i32,
    pub pt: i32,
    pub qa: i32,
}

#[derive(Deserialize, Validate)]
pub struct GradingRules {
    #[validate(range(
        min = 5000,
        max = 7500,
        message = "The initial grade that passes must be from 50 to 75"
    ))]
    pub passing_initial: i32,
    /// Compared with the official text of the order.
    pub confirmed: bool,
    pub weights: Vec<GradingWeight>,
}

#[derive(Deserialize, Validate)]
pub struct Subject {
    #[validate(range(min = -2, max = 12, message = "Choose a grade level"))]
    pub grade_level_id: i32,
    #[validate(length(min = 1, max = 30, message = "Enter a subject code"))]
    pub code: String,
    #[validate(length(min = 2, max = 120, message = "Enter the subject name"))]
    pub name: String,
    /// Sets the DepEd component weights; see services::academics::weights.
    /// Left out, it is the core group of the grade level.
    #[serde(default)]
    pub grading_group: String,
    /// Graded as a part of this subject, such as Music of MAPEH.
    #[serde(default)]
    pub part_of: Option<i64>,
}

/// The ids of every grade level the school offers, and its Senior High strands.
#[derive(Deserialize, Validate)]
pub struct Offered {
    #[validate(length(min = 1, message = "Choose at least one grade level"))]
    pub offered: Vec<i32>,
    /// Left out, the strands stay as they are.
    #[validate(length(min = 1, message = "Choose at least one strand"))]
    pub strands: Option<Vec<String>>,
}

#[derive(Deserialize, Validate)]
pub struct Room {
    #[validate(length(min = 1, max = 60, message = "Enter the room name"))]
    pub name: String,
}

#[derive(Deserialize, Validate)]
pub struct NewSection {
    pub school_year_id: i64,
    #[validate(range(min = -2, max = 12, message = "Choose a grade level"))]
    pub grade_level_id: i32,
    #[validate(nested)]
    #[serde(flatten)]
    pub details: SectionDetails,
}

/// What can change after a section exists. The school year and grade level
/// cannot, because its subjects and students depend on them.
#[derive(Deserialize, Validate)]
pub struct SectionDetails {
    #[validate(length(min = 1, max = 60, message = "Enter the section name"))]
    pub name: String,
    pub strand: Option<String>,
    #[validate(range(min = 1, max = 100, message = "Capacity must be 1 to 100"))]
    pub capacity: i32,
    pub adviser_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct NewOffering {
    pub section_id: i64,
    pub subject_id: i64,
    #[serde(flatten)]
    pub details: OfferingDetails,
}

#[derive(Deserialize)]
pub struct OfferingDetails {
    pub teacher_id: Option<i64>,
    pub semester: Option<i16>,
}

#[derive(Deserialize, Validate)]
pub struct Slot {
    #[validate(range(min = 1, max = 6, message = "Choose a day from Monday to Saturday"))]
    pub day: i16,
    /// "HH:MM", as sent by a time input.
    pub starts_at: String,
    pub ends_at: String,
    pub room_id: Option<i64>,
}

#[derive(Deserialize, Validate)]
pub struct NewFee {
    pub school_year_id: i64,
    #[validate(range(min = -2, max = 12, message = "Choose a grade level"))]
    pub grade_level_id: i32,
    #[validate(nested)]
    #[serde(flatten)]
    pub details: FeeDetails,
}

#[derive(Deserialize, Validate)]
pub struct FeeDetails {
    #[validate(length(min = 1, max = 80, message = "Enter the fee name"))]
    pub name: String,
    #[validate(range(min = 0, max = MAX_CENTAVOS, message = "Enter a valid amount"))]
    pub amount_centavos: i64,
}

#[derive(Deserialize)]
pub struct Filter {
    pub school_year_id: Option<i64>,
    pub grade_level_id: Option<i32>,
}
