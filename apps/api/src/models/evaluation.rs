use chrono::NaiveDate;
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub struct Form {
    pub id: i64,
    pub school_year_id: i64,
    pub school_year: String,
    pub title: String,
    pub semester: Option<i16>,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub responses: i64,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Question {
    pub id: i64,
    pub text: String,
}

/// A teacher a student rates, with the subjects they teach the student.
#[derive(sqlx::FromRow, Serialize)]
pub struct ToRate {
    pub form_id: i64,
    pub teacher_id: i64,
    pub teacher: String,
    pub subjects: String,
    pub done: bool,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct TeacherResult {
    pub teacher_id: i64,
    pub teacher: String,
    /// Students who could rate this teacher.
    pub students: i64,
    pub responses: i64,
    pub average: Option<f64>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct QuestionResult {
    pub text: String,
    pub average: Option<f64>,
    /// How many gave 1, 2, 3, 4 and 5.
    pub counts: Vec<i64>,
}
