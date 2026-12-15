use serde::Serialize;

/// A school year from before this system, from the old Form 137 or report cards.
#[derive(sqlx::FromRow, Serialize)]
pub struct PriorRecord {
    pub id: i64,
    pub school_name: String,
    pub deped_school_id: String,
    pub school_year: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub general_average: Option<f64>,
    pub remarks: String,
    #[sqlx(skip)]
    pub subjects: Vec<PriorSubject>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct PriorSubject {
    #[serde(skip)]
    pub record_id: i64,
    pub subject_name: String,
    pub final_grade: Option<f64>,
}
