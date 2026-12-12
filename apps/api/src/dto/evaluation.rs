use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct Form {
    #[validate(length(min = 3, max = 120, message = "Enter a title"))]
    pub title: String,
    pub semester: Option<i16>,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    #[validate(length(min = 1, max = 40, message = "Add 1 to 40 statements to rate"))]
    pub questions: Vec<String>,
}

#[derive(Deserialize)]
pub struct Answer {
    pub question_id: i64,
    pub score: i16,
}

#[derive(Deserialize, Validate)]
pub struct Response {
    pub answers: Vec<Answer>,
    #[serde(default)]
    #[validate(length(max = 1000, message = "The comment is too long"))]
    pub comment: String,
}
