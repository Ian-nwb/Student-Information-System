use serde::Deserialize;
use validator::Validate;

#[derive(Validate)]
pub struct NewTicket {
    pub department: String,
    pub category: String,
    #[validate(length(min = 2, max = 120, message = "Enter the building and room"))]
    pub location: String,
    pub priority: String,
    #[validate(length(
        min = 5,
        max = 2000,
        message = "Describe the problem in 5 to 2,000 characters"
    ))]
    pub description: String,
}

#[derive(Deserialize)]
pub struct Filter {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    /// Empty for every department the user handles.
    #[serde(default)]
    pub department: String,
    /// "active" covers everything that is not closed.
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub q: String,
    pub page: Option<i64>,
}

#[derive(Deserialize)]
pub struct Assign {
    pub user_id: i64,
    pub priority: String,
}

#[derive(Deserialize, Validate)]
pub struct Step {
    pub status: String,
    #[serde(default)]
    #[validate(length(max = 2000, message = "The note is too long"))]
    pub note: String,
}

#[derive(Deserialize, Validate)]
pub struct Comment {
    #[validate(length(
        min = 1,
        max = 2000,
        message = "Write a comment of up to 2,000 characters"
    ))]
    pub body: String,
}
