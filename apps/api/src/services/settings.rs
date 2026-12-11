use sha1::{Digest, Sha1};

use crate::{
    App,
    dto::{Branding, Maintenance},
    error::{AppError, Result},
    models::User,
    repositories::{audit, settings},
};

pub const LOGO_MAX_BYTES: usize = 2 * 1024 * 1024;

/// White text sits on the accent color, so require WCAG AA contrast (4.5:1).
pub fn readable_accent(hex_color: &str) -> bool {
    let Some(digits) = hex_color.strip_prefix('#').filter(|d| d.len() == 6) else {
        return false;
    };
    let Ok(rgb) = hex::decode(digits) else {
        return false;
    };
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]);
    1.05 / (luminance + 0.05) >= 4.5
}

pub async fn update_branding(app: &App, actor: &User, input: Branding) -> Result<()> {
    if !readable_accent(&input.accent_color) {
        return Err(AppError::BadRequest(
            "Pick a darker accent color so white text stays readable".into(),
        ));
    }
    settings::update_branding(&app.db, &input).await?;
    audit::insert(&app.db, actor.id, "settings.branding", &input.school_name).await?;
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

/// Cloudinary signature: SHA-1 of the sorted parameters followed by the secret.
fn sign_upload(params: &str, secret: &str) -> String {
    hex::encode(Sha1::digest(format!("{params}{secret}").as_bytes()))
}

pub async fn upload_logo(app: &App, actor: &User, bytes: Vec<u8>) -> Result<String> {
    let extension = image_extension(&bytes)
        .ok_or_else(|| AppError::BadRequest("Upload a PNG, JPG or WebP image".into()))?;
    let Some(cloud) = &app.config.cloudinary else {
        return Err(AppError::BadRequest(
            "File storage is not configured. Add the Cloudinary keys.".into(),
        ));
    };
    let timestamp = chrono::Utc::now().timestamp();
    let signature = sign_upload(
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
            reqwest::multipart::Part::bytes(bytes).file_name(format!("logo.{extension}")),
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
    settings::set_logo(&app.db, &url).await?;
    audit::insert(&app.db, actor.id, "settings.logo", &url).await?;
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
    }

    #[test]
    fn cloudinary_signature_matches_their_documented_example() {
        let params = "eager=w_400,h_300,c_pad|w_260,h_200,c_crop&public_id=sample_image&timestamp=1315060510";
        assert_eq!(
            sign_upload(params, "abcd"),
            "bfd09f95f331f558cbd1320e67aa8d488770583e"
        );
    }
}
