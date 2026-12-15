use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use validator::Validate;

/// Replaces what one learner has for the grading period.
#[derive(Deserialize, Validate)]
pub struct LearnerRatings {
    /// Skill to rating: B, D or C. A skill left out is not rated yet.
    #[validate(length(max = 100, message = "Too many skills"))]
    pub ratings: HashMap<i64, String>,
    #[validate(length(max = 500, message = "Keep the remarks within 500 characters"))]
    pub remarks: String,
}

#[derive(Deserialize, Serialize, Validate)]
pub struct Skill {
    /// Left out for a new skill.
    pub id: Option<i64>,
    #[validate(length(min = 2, max = 80, message = "Name each area in 2 to 80 characters"))]
    pub area: String,
    #[validate(length(
        min = 2,
        max = 200,
        message = "Write each skill in 2 to 200 characters"
    ))]
    pub skill: String,
}

/// The whole list of a grade level, in order.
#[derive(Deserialize, Validate)]
pub struct Skills {
    #[validate(
        length(min = 1, max = 100, message = "Keep 1 to 100 skills on the list"),
        nested
    )]
    pub items: Vec<Skill>,
}

#[derive(Deserialize)]
pub struct Period {
    pub school_year_id: i64,
    pub quarter: i16,
}
