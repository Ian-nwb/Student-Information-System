use serde::Deserialize;
use validator::Validate;

#[derive(Deserialize, Validate)]
pub struct Entry {
    #[validate(length(min = 5, max = 300, message = "Enter the full title"))]
    pub title: String,
    #[validate(length(min = 3, max = 500, message = "List the student authors"))]
    pub authors: String,
    #[serde(rename = "abstract")]
    #[validate(length(
        min = 50,
        max = 5000,
        message = "Enter an abstract of 50 to 5,000 characters"
    ))]
    pub abstract_text: String,
    #[serde(default)]
    #[validate(length(max = 300, message = "The keywords are too long"))]
    pub keywords: String,
    pub strand: String,
    /// "2026-2027"
    pub school_year: String,
}

#[derive(Deserialize)]
pub struct Filter {
    /// A column to sort by, with "-" in front for the other way.
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub strand: String,
    #[serde(default)]
    pub school_year: String,
    /// Only for Admin. Everyone else sees published entries.
    #[serde(default)]
    pub status: String,
    pub page: Option<i64>,
}

#[derive(Deserialize, Validate)]
pub struct Decision {
    pub status: String,
    #[serde(default)]
    #[validate(length(max = 500, message = "The reason is too long"))]
    pub reason: String,
}
