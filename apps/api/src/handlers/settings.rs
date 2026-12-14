use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use futures_util::TryStreamExt;
use serde::Serialize;

use super::check;
use crate::{
    App, dto,
    error::{AppError, Result},
    middleware::Auth,
    models::Settings,
    repositories::settings,
    services::{email, settings as service},
};

#[derive(Serialize)]
struct PublicSettings {
    #[serde(flatten)]
    settings: Settings,
    /// Whether forgotten passwords can be reset by email.
    can_email: bool,
}

pub async fn public(app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(PublicSettings {
        settings: settings::get(&app.db).await?,
        can_email: email::enabled(&app),
    }))
}

pub async fn branding(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Branding>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    check(&body.0)?;
    service::update_branding(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn logo(auth: Auth, app: web::Data<App>, mut form: Multipart) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    let unreadable = || AppError::BadRequest("The file could not be read".into());
    let mut field = form
        .try_next()
        .await
        .map_err(|_| unreadable())?
        .ok_or_else(unreadable)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = field.try_next().await.map_err(|_| unreadable())? {
        if bytes.len() + chunk.len() > service::LOGO_MAX_BYTES {
            return Err(AppError::BadRequest(
                "The logo must be 2 MB or smaller".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    let url = service::upload_logo(&app, &auth.user, bytes).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "logo_url": url })))
}

pub async fn maintenance(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Maintenance>,
) -> Result<HttpResponse> {
    auth.require("maintenance.manage")?;
    check(&body.0)?;
    service::set_maintenance(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}
