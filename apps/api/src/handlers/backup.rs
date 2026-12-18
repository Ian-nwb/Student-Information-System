use std::io::Write;

use actix_files::NamedFile;
use actix_web::{
    HttpRequest, HttpResponse,
    http::header::{ContentDisposition, DispositionParam, DispositionType},
    web,
};
use futures_util::TryStreamExt;

use super::settings::current;
use crate::{
    App,
    error::{AppError, Result},
    middleware::Auth,
    services::backup::{self as service, TempFile},
};

const MANAGE: &str = "database.manage";

/// The whole database as one file to save.
async fn export(auth: Auth, app: web::Data<App>, req: HttpRequest) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let (file, name) = service::export(&app, &auth.user).await?;
    let opened = NamedFile::open(&file.0)
        .map_err(|e| AppError::Internal(format!("backup file: {e}")))?
        .set_content_type("application/gzip".parse().expect("a media type"))
        .set_content_disposition(ContentDisposition {
            disposition: DispositionType::Attachment,
            parameters: vec![DispositionParam::Filename(name)],
        });
    // The open file is still sent after its name is removed.
    drop(file);
    Ok(opened.into_response(&req))
}

/// Replaces the whole database with the uploaded backup. The body is the file itself.
async fn restore(auth: Auth, app: web::Data<App>, mut body: web::Payload) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let file = TempFile::new();
    {
        let failed = |e: std::io::Error| AppError::Internal(format!("backup file: {e}"));
        let mut out = std::fs::File::create(&file.0).map_err(failed)?;
        let mut size = 0u64;
        while let Some(chunk) = body
            .try_next()
            .await
            .map_err(|_| AppError::BadRequest("The upload was cut off. Try again.".into()))?
        {
            size += chunk.len() as u64;
            if size > service::MAX_BYTES {
                return Err(AppError::BadRequest("The file is too large".into()));
            }
            out.write_all(&chunk).map_err(failed)?;
        }
        out.flush().map_err(failed)?;
    }
    let mut during = current(&app).await?;
    during["maintenance_on"] = true.into();
    during["maintenance_message"] =
        "A backup of the school's records is being restored. Please check back in a few minutes."
            .into();
    let made = service::restore(&app, &auth.user, &file.0, during).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "created_at": made })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/database/export", web::get().to(export))
        .route("/database/restore", web::post().to(restore));
}
