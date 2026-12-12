//! Private files such as enrollment documents. They are never linked to
//! directly: the API checks access and then streams them.

use sha1::{Digest, Sha1};

use crate::{
    App,
    error::{AppError, Result},
};

pub const MAX_BYTES: usize = 10 * 1024 * 1024;

pub struct File {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// The file type from its first bytes. The name and declared type are not trusted.
pub fn sniff(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    match bytes {
        [b'%', b'P', b'D', b'F', b'-', ..] => Some(("application/pdf", "pdf")),
        [0x89, b'P', b'N', b'G', ..] => Some(("image/png", "png")),
        [0xFF, 0xD8, 0xFF, ..] => Some(("image/jpeg", "jpg")),
        _ => None,
    }
}

/// Cloudinary signature: SHA-1 of the sorted parameters followed by the secret.
pub fn sign(params: &str, secret: &str) -> String {
    hex::encode(Sha1::digest(format!("{params}{secret}").as_bytes()))
}

#[derive(sqlx::FromRow)]
struct Row {
    content_type: String,
    cloudinary_public_id: Option<String>,
    data: Option<Vec<u8>>,
}

/// Stores a file and returns its id. `allowed` lists accepted content types.
pub async fn put(app: &App, bytes: Vec<u8>, allowed: &[&str]) -> Result<i64> {
    let (content_type, extension) = sniff(&bytes)
        .filter(|(t, _)| allowed.contains(t))
        .ok_or_else(|| {
            AppError::BadRequest(format!("Upload a file of type {}", describe(allowed)))
        })?;
    let size = bytes.len() as i32;

    let (public_id, data) = match &app.config.cloudinary {
        Some(cloud) => {
            // Stored as private raw files, which can only be fetched with a signed API call.
            let public_id = format!(
                "private/{}.{extension}",
                hex::encode(rand::random::<[u8; 16]>())
            );
            let timestamp = chrono::Utc::now().timestamp();
            let signature = sign(
                &format!("public_id={public_id}&timestamp={timestamp}&type=private"),
                &cloud.api_secret,
            );
            let form = reqwest::multipart::Form::new()
                .text("api_key", cloud.api_key.clone())
                .text("public_id", public_id.clone())
                .text("timestamp", timestamp.to_string())
                .text("type", "private")
                .text("signature", signature)
                .part(
                    "file",
                    reqwest::multipart::Part::bytes(bytes).file_name(format!("upload.{extension}")),
                );
            app.http
                .post(format!(
                    "https://api.cloudinary.com/v1_1/{}/raw/upload",
                    cloud.cloud_name
                ))
                .multipart(form)
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|e| {
                    AppError::Internal(format!("Cloudinary upload failed: {}", e.without_url()))
                })?;
            (Some(public_id), None)
        }
        None if app.config.development => (None, Some(bytes)),
        None => {
            return Err(AppError::BadRequest(
                "File storage is not configured. Add the Cloudinary keys.".into(),
            ));
        }
    };
    Ok(sqlx::query_scalar(
        "INSERT INTO files (content_type, size_bytes, cloudinary_public_id, data) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(content_type)
    .bind(size)
    .bind(public_id)
    .bind(data)
    .fetch_one(&app.db)
    .await?)
}

pub async fn get(app: &App, id: i64) -> Result<File> {
    let row: Row =
        sqlx::query_as("SELECT content_type, cloudinary_public_id, data FROM files WHERE id = $1")
            .bind(id)
            .fetch_optional(&app.db)
            .await?
            .ok_or(AppError::NotFound)?;
    if let Some(bytes) = row.data {
        return Ok(File {
            content_type: row.content_type,
            bytes,
        });
    }
    let (Some(public_id), Some(cloud)) = (row.cloudinary_public_id, &app.config.cloudinary) else {
        return Err(AppError::Internal(
            "file is in Cloudinary but Cloudinary is not configured".into(),
        ));
    };
    // Signed download through Cloudinary's API, valid for one minute.
    let timestamp = chrono::Utc::now().timestamp();
    let expires_at = timestamp + 60;
    let signature = sign(
        &format!(
            "expires_at={expires_at}&public_id={public_id}&timestamp={timestamp}&type=private"
        ),
        &cloud.api_secret,
    );
    let failed = |e: reqwest::Error| {
        AppError::Internal(format!("Cloudinary download failed: {}", e.without_url()))
    };
    let bytes = app
        .http
        .get(format!(
            "https://api.cloudinary.com/v1_1/{}/raw/download",
            cloud.cloud_name
        ))
        .query(&[
            ("api_key", cloud.api_key.as_str()),
            ("expires_at", &expires_at.to_string()),
            ("public_id", &public_id),
            ("timestamp", &timestamp.to_string()),
            ("type", "private"),
            ("signature", &signature),
        ])
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?
        .bytes()
        .await
        .map_err(failed)?;
    Ok(File {
        content_type: row.content_type,
        bytes: bytes.to_vec(),
    })
}

/// Deletes the file from Cloudinary, then its row.
pub async fn delete(app: &App, id: i64) -> Result<()> {
    let public_id: Option<String> =
        sqlx::query_scalar("SELECT cloudinary_public_id FROM files WHERE id = $1")
            .bind(id)
            .fetch_optional(&app.db)
            .await?
            .ok_or(AppError::NotFound)?;
    if let Some(public_id) = public_id {
        let cloud = app.config.cloudinary.as_ref().ok_or_else(|| {
            AppError::Internal("file is in Cloudinary but Cloudinary is not configured".into())
        })?;
        let timestamp = chrono::Utc::now().timestamp().to_string();
        let signature = sign(
            &format!("public_id={public_id}&timestamp={timestamp}&type=private"),
            &cloud.api_secret,
        );
        app.http
            .post(format!(
                "https://api.cloudinary.com/v1_1/{}/raw/destroy",
                cloud.cloud_name
            ))
            .multipart(
                reqwest::multipart::Form::new()
                    .text("api_key", cloud.api_key.clone())
                    .text("public_id", public_id)
                    .text("timestamp", timestamp)
                    .text("type", "private")
                    .text("signature", signature),
            )
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| {
                AppError::Internal(format!("Cloudinary delete failed: {}", e.without_url()))
            })?;
    }
    sqlx::query("DELETE FROM files WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await?;
    Ok(())
}

fn describe(allowed: &[&str]) -> String {
    allowed
        .iter()
        .map(|t| match *t {
            "application/pdf" => "PDF",
            "image/png" => "PNG",
            _ => "JPG",
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Reads a single uploaded file from a multipart form, refusing anything over the size limit.
pub async fn read_upload(mut form: actix_multipart::Multipart) -> Result<Vec<u8>> {
    use futures_util::TryStreamExt;
    let unreadable = || AppError::BadRequest("The file could not be read".into());
    let mut field = form
        .try_next()
        .await
        .map_err(|_| unreadable())?
        .ok_or_else(unreadable)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = field.try_next().await.map_err(|_| unreadable())? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(AppError::BadRequest(
                "Files must be 10 MB or smaller".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Reads a multipart form with short text fields and at most one file, named "file".
pub async fn read_form(
    mut form: actix_multipart::Multipart,
) -> Result<(std::collections::HashMap<String, String>, Option<Vec<u8>>)> {
    use futures_util::TryStreamExt;
    let unreadable = || AppError::BadRequest("The form could not be read".into());
    let mut fields = std::collections::HashMap::new();
    let mut file = None;
    while let Some(mut field) = form.try_next().await.map_err(|_| unreadable())? {
        let name = field.name().unwrap_or_default().to_owned();
        let limit = if name == "file" { MAX_BYTES } else { 1000 };
        let mut bytes = Vec::new();
        while let Some(chunk) = field.try_next().await.map_err(|_| unreadable())? {
            if bytes.len() + chunk.len() > limit {
                return Err(AppError::BadRequest(if name == "file" {
                    "Files must be 10 MB or smaller".into()
                } else {
                    format!("The {name} field is too long")
                }));
            }
            bytes.extend_from_slice(&chunk);
        }
        if name == "file" {
            file = Some(bytes);
        } else {
            fields.insert(name, String::from_utf8(bytes).map_err(|_| unreadable())?);
        }
    }
    Ok((fields, file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_by_content() {
        assert_eq!(sniff(b"%PDF-1.7 ...").unwrap().0, "application/pdf");
        assert_eq!(
            sniff(&[0x89, b'P', b'N', b'G', 0, 0]).unwrap().0,
            "image/png"
        );
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]).unwrap().0, "image/jpeg");
        assert!(sniff(b"<html>").is_none());
        assert!(sniff(b"").is_none());
    }
}
