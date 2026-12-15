use std::collections::HashMap;

use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct Item {
    pub id: i64,
    pub grade_level_id: i32,
    pub area: String,
    pub skill: String,
    pub active: bool,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ChecklistSection {
    pub id: i64,
    pub name: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub school_year: String,
    pub periods: i16,
    pub adviser_id: Option<i64>,
    pub adviser: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct State {
    pub status: String,
    pub returned_reason: String,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ChecklistLearner {
    pub enrollment_id: i64,
    pub name: String,
    pub student_number: Option<String>,
    pub remarks: String,
    /// Skill to rating, for this grading period.
    #[sqlx(skip)]
    pub ratings: HashMap<i64, String>,
}

#[derive(sqlx::FromRow)]
pub struct Rating {
    pub enrollment_id: i64,
    pub period: i16,
    pub item_id: i64,
    pub rating: String,
}

#[derive(Serialize)]
pub struct ChecklistView {
    pub section: ChecklistSection,
    pub period: i16,
    pub status: String,
    pub returned_reason: String,
    pub can_edit: bool,
    pub can_manage: bool,
    pub items: Vec<Item>,
    pub learners: Vec<ChecklistLearner>,
}

/// The Registrar's list: one row per preschool section.
#[derive(sqlx::FromRow, Serialize)]
pub struct ChecklistSummary {
    pub section_id: i64,
    pub section: String,
    pub grade_level: String,
    pub adviser: Option<String>,
    pub status: String,
    pub students: i64,
    /// Learners with every skill rated.
    pub rated: i64,
}

#[derive(Serialize)]
pub struct CardSkill {
    pub area: String,
    pub skill: String,
    /// Indexed by grading period 1 to 4.
    pub ratings: [Option<String>; 4],
}

/// The part of a report card that stands in for grades.
#[derive(Serialize)]
pub struct CardChecklist {
    pub skills: Vec<CardSkill>,
    pub remarks: Vec<(i16, String)>,
}
