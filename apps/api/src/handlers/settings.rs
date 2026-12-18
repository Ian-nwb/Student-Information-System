use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use futures_util::{TryStreamExt, try_join};
use serde::{Deserialize, Serialize};

use super::check;
use crate::{
    App, dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{Settings, SetupStatus},
    repositories::settings,
    services::{email, settings as service},
};

#[derive(Serialize)]
struct PublicSettings {
    #[serde(flatten)]
    settings: Settings,
    /// Whether forgotten passwords can be reset by email.
    can_email: bool,
    /// Grading periods of the current school year: 4 quarters, 3 terms or 2 semesters.
    periods: i16,
}

pub async fn public(app: web::Data<App>) -> Result<HttpResponse> {
    // The tables are locked while a backup is restored, so the page gets a copy.
    if let Some(during) = app.restoring.lock().expect("restoring lock").clone() {
        return Ok(HttpResponse::Ok().json(during));
    }
    Ok(HttpResponse::Ok().json(current(&app).await?))
}

/// What every page knows about the school.
pub(super) async fn current(app: &App) -> Result<serde_json::Value> {
    let (settings, periods) =
        try_join!(settings::get(&app.db), settings::current_periods(&app.db))?;
    serde_json::to_value(PublicSettings {
        settings,
        can_email: email::enabled(app),
        periods: periods.unwrap_or(4),
    })
    .map_err(|e| AppError::Internal(e.to_string()))
}

#[derive(Serialize)]
struct Status {
    #[serde(flatten)]
    setup: SetupStatus,
    email: bool,
    file_storage: bool,
    /// Whether the Registrar edits subjects, rooms, teaching loads and class schedules.
    registrar_schedules: bool,
}

/// What is still missing before the school can use the system.
pub async fn status(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    Ok(HttpResponse::Ok().json(Status {
        setup: settings::status(&app.db).await?,
        email: email::enabled(&app),
        file_storage: app.config.cloudinary.is_some(),
        registrar_schedules: settings::registrar_schedules(&app.db).await?,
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

/// The one file of an upload form, up to `max` bytes.
pub(super) async fn read_image(mut form: Multipart, max: usize) -> Result<Vec<u8>> {
    let unreadable = || AppError::BadRequest("The file could not be read".into());
    let mut field = form
        .try_next()
        .await
        .map_err(|_| unreadable())?
        .ok_or_else(unreadable)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = field.try_next().await.map_err(|_| unreadable())? {
        if bytes.len() + chunk.len() > max {
            return Err(AppError::BadRequest(format!(
                "The image must be {} MB or smaller",
                max / 1024 / 1024
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub async fn logo(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    let bytes = read_image(form, service::LOGO_MAX_BYTES).await?;
    let url = service::upload_logo(&app, &auth.user, bytes).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "logo_url": url })))
}

pub async fn cover(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    let bytes = read_image(form, service::COVER_MAX_BYTES).await?;
    let url = service::upload_cover(&app, &auth.user, bytes).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "url": url })))
}

#[derive(Deserialize)]
pub struct Cover {
    url: String,
}

pub async fn remove_cover(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<Cover>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    service::remove_cover(&app, &auth.user, &q.url).await?;
    Ok(HttpResponse::NoContent().finish())
}

#[derive(Deserialize)]
pub struct CoverOrder {
    urls: Vec<String>,
}

pub async fn order_covers(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<CoverOrder>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    service::order_covers(&app, &auth.user, &body.urls).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// A logo or campus photo kept in the database. Each address always holds the same image.
pub async fn image(app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    let (content_type, data) = settings::image(&app.db, *id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(HttpResponse::Ok()
        .content_type(content_type)
        .insert_header(("Cache-Control", "public, max-age=31536000, immutable"))
        .body(data))
}

pub async fn records(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    Ok(HttpResponse::Ok().json(settings::records(&app.db).await?))
}

pub async fn set_records(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Records>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    check(&body.0)?;
    service::set_records(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn privacy(app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(settings::privacy(&app.db).await?))
}

pub async fn set_privacy(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::PrivacyNotice>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    check(&body.0)?;
    service::set_privacy(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

#[derive(Deserialize)]
pub struct Switch {
    on: bool,
}

/// Gives the Registrar subjects, rooms, teaching loads and class schedules, or takes them back.
pub async fn set_registrar_schedules(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<Switch>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    settings::set_registrar_schedules(&app.db, body.on).await?;
    let what = if body.on { "on" } else { "off" };
    crate::repositories::audit::insert(&app.db, auth.user.id, "settings.registrar_schedules", what)
        .await?;
    Ok(HttpResponse::NoContent().finish())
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
