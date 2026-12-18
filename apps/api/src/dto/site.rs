use chrono::NaiveDate;
use serde::Deserialize;
use validator::Validate;

use crate::models::site::Block;

#[derive(Deserialize, Validate)]
pub struct Page {
    #[validate(length(min = 2, max = 120, message = "Enter a title of 2 to 120 characters"))]
    pub title: String,
    #[serde(default)]
    #[validate(length(max = 300, message = "Keep the summary to 300 characters"))]
    pub summary: String,
    #[validate(length(max = 60, message = "Use up to 60 blocks of text and images"))]
    pub blocks: Vec<Block>,
    pub published: bool,
    #[serde(default)]
    pub in_menu: bool,
    #[serde(default)]
    pub on_front: bool,
    /// The date shown on news. Left empty, the day it is first published.
    #[serde(default)]
    pub published_on: Option<NaiveDate>,
}

#[derive(Deserialize)]
pub struct NewPage {
    /// "page" or "news". The front page already exists.
    pub kind: String,
    #[serde(flatten)]
    pub page: Page,
}

#[derive(Deserialize)]
pub struct Order {
    pub ids: Vec<i64>,
}
