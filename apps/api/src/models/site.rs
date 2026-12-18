use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;

/// One part of a public page, shown in order.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    /// Paragraphs split by blank lines. A line starting with "## " is a heading, "- " a list item.
    Text { text: String },
    Image {
        url: String,
        #[serde(default)]
        caption: String,
    },
}

impl Block {
    pub fn image_url(&self) -> Option<&str> {
        match self {
            Self::Image { url, .. } => Some(url),
            Self::Text { .. } => None,
        }
    }
}

/// A page as listed: without its blocks, with the first image as its picture.
#[derive(sqlx::FromRow, Serialize)]
pub struct Entry {
    pub id: i64,
    pub kind: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub published: bool,
    pub in_menu: bool,
    pub on_front: bool,
    pub published_on: Option<NaiveDate>,
    pub updated_at: DateTime<Utc>,
    pub image: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Page {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub entry: Entry,
    pub blocks: Json<Vec<Block>>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Link {
    pub slug: String,
    pub title: String,
}
