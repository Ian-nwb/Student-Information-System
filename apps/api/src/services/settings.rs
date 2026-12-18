use crate::{
    App,
    dto::{Branding, Maintenance, PrivacyNotice, Records},
    error::{AppError, Result},
    models::User,
    repositories::{audit, settings},
    services::storage,
};

pub const LOGO_MAX_BYTES: usize = 2 * 1024 * 1024;
pub const COVER_MAX_BYTES: usize = 8 * 1024 * 1024;
const COVERS_MAX: usize = 8;

/// Relative luminance of a #rrggbb color, from 0 for black to 1 for white.
fn luminance(hex_color: &str) -> Option<f64> {
    let digits = hex_color.strip_prefix('#').filter(|d| d.len() == 6)?;
    let rgb = hex::decode(digits).ok()?;
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]))
}

/// White text sits on the accent color, so require WCAG AA contrast (4.5:1).
pub fn readable_accent(hex_color: &str) -> bool {
    luminance(hex_color).is_some_and(|l| 1.05 / (l + 0.05) >= 4.5)
}

/// Near-black text sits on the second color.
pub fn readable_second(hex_color: &str) -> bool {
    const INK: f64 = 0.012;
    luminance(hex_color).is_some_and(|l| (l + 0.05) / (INK + 0.05) >= 4.5)
}

pub async fn update_branding(app: &App, actor: &User, input: Branding) -> Result<()> {
    if !readable_accent(&input.accent_color) {
        return Err(AppError::BadRequest(
            "Pick a darker accent color so white text stays readable".into(),
        ));
    }
    if !readable_second(&input.second_color) {
        return Err(AppError::BadRequest(
            "Pick a lighter second color so dark text stays readable".into(),
        ));
    }
    settings::update_branding(&app.db, &input).await?;
    audit::insert(&app.db, actor.id, "settings.branding", &input.school_name).await?;
    Ok(())
}

pub async fn set_records(app: &App, actor: &User, input: Records) -> Result<()> {
    settings::set_records(&app.db, &input).await?;
    audit::insert(&app.db, actor.id, "settings.records", &input.head_name).await?;
    Ok(())
}

pub async fn set_privacy(app: &App, actor: &User, input: PrivacyNotice) -> Result<()> {
    let notice = input.notice.trim();
    if notice.chars().count() < 100 {
        return Err(AppError::BadRequest(
            "Write a notice of 100 to 20,000 characters".into(),
        ));
    }
    settings::set_privacy(&app.db, notice).await?;
    audit::insert(&app.db, actor.id, "settings.privacy", "Approved").await?;
    Ok(())
}

pub async fn set_maintenance(app: &App, actor: &User, input: Maintenance) -> Result<()> {
    settings::set_maintenance(&app.db, input.on, input.message.trim()).await?;
    let action = if input.on {
        "maintenance.on"
    } else {
        "maintenance.off"
    };
    audit::insert(&app.db, actor.id, action, input.message.trim()).await?;
    Ok(())
}

fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        _ => None,
    }
}

pub async fn upload_logo(app: &App, actor: &User, bytes: Vec<u8>) -> Result<String> {
    let url = upload_public(app, bytes).await?;
    let before = settings::get(&app.db).await?.logo_url;
    settings::set_logo(&app.db, &url).await?;
    if let Some(old) = before {
        settings::drop_image(&app.db, &old).await?;
    }
    audit::insert(&app.db, actor.id, "settings.logo", &url).await?;
    Ok(url)
}

pub async fn upload_cover(app: &App, actor: &User, bytes: Vec<u8>) -> Result<String> {
    let full =
        || AppError::BadRequest(format!("Keep up to {COVERS_MAX} photos. Remove one first."));
    if settings::get(&app.db).await?.cover_urls.len() >= COVERS_MAX {
        return Err(full());
    }
    let url = upload_public(app, bytes).await?;
    if !settings::add_cover(&app.db, &url, COVERS_MAX as i32).await? {
        settings::drop_image(&app.db, &url).await?;
        return Err(full());
    }
    audit::insert(&app.db, actor.id, "settings.cover", &url).await?;
    Ok(url)
}

pub async fn remove_cover(app: &App, actor: &User, url: &str) -> Result<()> {
    if !settings::remove_cover(&app.db, url).await? {
        return Err(AppError::NotFound);
    }
    settings::drop_image(&app.db, url).await?;
    audit::insert(&app.db, actor.id, "settings.cover", "removed").await?;
    Ok(())
}

pub async fn order_covers(app: &App, actor: &User, urls: &[String]) -> Result<()> {
    if !settings::order_covers(&app.db, urls).await? {
        return Err(AppError::BadRequest(
            "The photos changed. Reload the page and try again.".into(),
        ));
    }
    audit::insert(&app.db, actor.id, "settings.cover", "reordered").await?;
    Ok(())
}

/// Stores an image anyone may see, and returns its address: on Cloudinary when it is
/// set up, otherwise in the database.
pub(super) async fn upload_public(app: &App, bytes: Vec<u8>) -> Result<String> {
    let extension = image_extension(&bytes)
        .ok_or_else(|| AppError::BadRequest("Upload a PNG, JPG or WebP image".into()))?;
    let Some(cloud) = &app.config.cloudinary else {
        let content_type = if extension == "jpg" {
            "image/jpeg".to_string()
        } else {
            format!("image/{extension}")
        };
        let id = settings::add_image(&app.db, &content_type, &bytes).await?;
        return Ok(format!("{}{id}", settings::IMAGES));
    };
    let timestamp = chrono::Utc::now().timestamp();
    let signature = storage::sign(
        &format!("folder=branding&timestamp={timestamp}"),
        &cloud.api_secret,
    );
    let form = reqwest::multipart::Form::new()
        .text("api_key", cloud.api_key.clone())
        .text("folder", "branding")
        .text("timestamp", timestamp.to_string())
        .text("signature", signature)
        .part(
            "file",
            reqwest::multipart::Part::bytes(bytes).file_name(format!("image.{extension}")),
        );

    let failed = |e: reqwest::Error| {
        AppError::Internal(format!("Cloudinary upload failed: {}", e.without_url()))
    };
    let reply: serde_json::Value = app
        .http
        .post(format!(
            "https://api.cloudinary.com/v1_1/{}/image/upload",
            cloud.cloud_name
        ))
        .multipart(form)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?
        .json()
        .await
        .map_err(failed)?;
    let url = reply["secure_url"]
        .as_str()
        .ok_or_else(|| AppError::Internal("Cloudinary reply had no URL".into()))?
        .to_owned();
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_contrast() {
        assert!(readable_accent("#1f5c43"));
        assert!(readable_accent("#000000"));
        assert!(!readable_accent("#ffff00"));
        assert!(!readable_accent("1f5c43"));
        assert!(!readable_accent("#12345g"));
        // Dark text on the second color.
        assert!(readable_second("#f2b632") && readable_second("#ffffff"));
        assert!(!readable_second("#1f5c43") && !readable_second("gold"));
    }

    #[test]
    fn cloudinary_signature_matches_their_documented_example() {
        let params = "eager=w_400,h_300,c_pad|w_260,h_200,c_crop&public_id=sample_image&timestamp=1315060510";
        assert_eq!(
            storage::sign(params, "abcd"),
            "bfd09f95f331f558cbd1320e67aa8d488770583e"
        );
    }
}
