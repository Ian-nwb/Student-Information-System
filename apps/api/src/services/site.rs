//! The public website: the front page, pages such as Facilities, and news.

use crate::{
    App,
    dto::site::{NewPage, Page},
    error::{AppError, Result},
    models::{User, site::Block},
    repositories::{audit, settings, site as repo},
};

pub const IMAGE_MAX_BYTES: usize = 8 * 1024 * 1024;

/// The web address of a title: "Our Facilities" becomes "our-facilities".
fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            '\'' | '’' => continue,
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_end_matches('-').chars().take(60).collect();
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "page".into()
    } else {
        slug.into()
    }
}

/// The first of `base`, `base-2`, `base-3`, ... not in `taken`.
fn free_slug(base: &str, taken: &[String]) -> String {
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_owned()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|s| !taken.contains(s))
        .expect("an unused slug")
}

/// Drops empty text, trims what is left, and accepts only images uploaded here.
fn clean(app: &App, page: &mut Page) -> Result<()> {
    let cloudinary = app
        .config
        .cloudinary
        .as_ref()
        .map(|c| format!("https://res.cloudinary.com/{}/image/upload/", c.cloud_name));
    let ours = |url: &str| {
        url.strip_prefix(settings::IMAGES)
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
            || cloudinary.as_deref().is_some_and(|c| url.starts_with(c))
    };
    page.blocks
        .retain(|b| !matches!(b, Block::Text { text } if text.trim().is_empty()));
    for block in &mut page.blocks {
        match block {
            Block::Text { text } => {
                *text = text.trim().replace("\r\n", "\n");
                if text.chars().count() > 10_000 {
                    return Err(AppError::BadRequest(
                        "Keep each block of text to 10,000 characters".into(),
                    ));
                }
            }
            Block::Image { url, caption } => {
                if !ours(url) {
                    return Err(AppError::BadRequest("Upload the images here".into()));
                }
                *caption = caption.trim().to_owned();
                if caption.chars().count() > 200 {
                    return Err(AppError::BadRequest(
                        "Keep each caption to 200 characters".into(),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Deletes stored images the page no longer shows.
async fn drop_removed(app: &App, before: &[Block], after: &[Block]) -> Result<()> {
    let kept: Vec<&str> = after.iter().filter_map(Block::image_url).collect();
    for url in before.iter().filter_map(Block::image_url) {
        if !kept.contains(&url) {
            settings::drop_image(&app.db, url).await?;
        }
    }
    Ok(())
}

pub async fn create(app: &App, actor: &User, mut input: NewPage) -> Result<(i64, String)> {
    if !matches!(input.kind.as_str(), "page" | "news") {
        return Err(AppError::BadRequest("Choose a page or a news post".into()));
    }
    clean(app, &mut input.page)?;
    let base = slugify(&input.page.title);
    let slug = free_slug(&base, &repo::slugs_like(&app.db, &base).await?);
    let id = repo::insert(&app.db, &input.kind, &slug, &input.page).await?;
    audit::insert(&app.db, actor.id, "site.create", input.page.title.trim()).await?;
    Ok((id, slug))
}

pub async fn update(app: &App, actor: &User, id: i64, mut input: Page) -> Result<()> {
    clean(app, &mut input)?;
    let before = repo::update(&app.db, id, &input)
        .await?
        .ok_or(AppError::NotFound)?;
    drop_removed(app, &before, &input.blocks).await?;
    audit::insert(&app.db, actor.id, "site.update", input.title.trim()).await?;
    Ok(())
}

pub async fn delete(app: &App, actor: &User, id: i64) -> Result<()> {
    let (title, blocks) = repo::delete(&app.db, id).await?.ok_or(AppError::NotFound)?;
    drop_removed(app, &blocks, &[]).await?;
    audit::insert(&app.db, actor.id, "site.delete", &title).await?;
    Ok(())
}

pub async fn order(app: &App, actor: &User, ids: &[i64]) -> Result<()> {
    if !repo::order(&app.db, ids).await? {
        return Err(AppError::BadRequest(
            "The pages changed. Reload the page and try again.".into(),
        ));
    }
    audit::insert(&app.db, actor.id, "site.order", "reordered").await?;
    Ok(())
}

/// Stores an image for a page. It is kept once a saved page shows it.
// shortcut: an image uploaded and then left out of the page before saving stays in
// public_images; nothing points to it, so a cleanup could drop rows no page or setting names.
pub async fn upload_image(app: &App, bytes: Vec<u8>) -> Result<String> {
    super::settings::upload_public(app, bytes).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slugify("Our Facilities"), "our-facilities");
        assert_eq!(
            slugify("  Grade 7: Science Fair!! "),
            "grade-7-science-fair"
        );
        assert_eq!(slugify("Niño's Café"), "ninos-cafe");
        assert_eq!(slugify("***"), "page");
        let taken = ["about".to_string(), "about-2".to_string()];
        assert_eq!(free_slug("about", &taken), "about-3");
        assert_eq!(free_slug("news", &taken), "news");
    }
}
