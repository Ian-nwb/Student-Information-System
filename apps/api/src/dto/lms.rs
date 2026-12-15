use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct Post {
    #[validate(length(min = 3, max = 150, message = "Enter a title of 3 to 150 characters"))]
    pub title: String,
    #[serde(default)]
    #[validate(length(max = 5000, message = "The message is too long"))]
    pub body: String,
    #[serde(default)]
    #[validate(length(max = 500, message = "The link is too long"))]
    pub link: String,
}

/// Who a school announcement is also emailed to: groups, and grade level ids (none for all).
#[derive(Default)]
pub struct Email {
    pub to: Vec<String>,
    pub grades: Vec<i32>,
}
