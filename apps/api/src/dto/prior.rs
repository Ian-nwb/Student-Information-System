use serde::{Deserialize, Serialize};
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct PriorRecord {
    #[validate(length(min = 2, max = 150, message = "Enter the name of the school"))]
    pub school_name: String,
    #[serde(default)]
    #[validate(length(max = 20, message = "The School ID is too long"))]
    pub deped_school_id: String,
    #[validate(length(
        min = 4,
        max = 20,
        message = "Enter the school year, such as 2023-2024"
    ))]
    pub school_year: String,
    #[validate(range(min = -2, max = 12, message = "Choose a grade level"))]
    pub grade_level_id: i32,
    #[validate(range(
        min = 60.0,
        max = 100.0,
        message = "The general average is from 60 to 100"
    ))]
    pub general_average: Option<f64>,
    #[serde(default)]
    #[validate(length(max = 100, message = "The remarks are too long"))]
    pub remarks: String,
    #[validate(length(max = 30, message = "Enter at most 30 subjects"), nested)]
    #[serde(default)]
    pub subjects: Vec<PriorSubject>,
}

#[derive(Deserialize, Serialize, Validate)]
pub struct PriorSubject {
    #[validate(length(min = 1, max = 120, message = "Enter the name of each subject"))]
    pub subject_name: String,
    #[validate(range(min = 60.0, max = 100.0, message = "A final grade is from 60 to 100"))]
    pub final_grade: Option<f64>,
}
