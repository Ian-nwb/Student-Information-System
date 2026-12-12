use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use serde_json::json;

use super::{billing::file_response, check};
use crate::{
    App,
    dto::library as dto,
    error::Result,
    middleware::Auth,
    repositories::library as repo,
    services::{library as service, storage},
};

const PAGE: i64 = 20;
const VIEW: &str = "library.view";

pub async fn list(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let mut filter = q.into_inner();
    if !auth.can(service::MANAGE) {
        filter.status = "published".into();
    }
    let offset = (filter.page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE;
    let (rows, total) = repo::list(&app.db, &filter, PAGE, offset).await?;
    let years = repo::years(&app.db).await?;
    Ok(HttpResponse::Ok()
        .json(json!({ "rows": rows, "total": total, "page_size": PAGE, "years": years })))
}

pub async fn mine(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("library.submit")?;
    Ok(HttpResponse::Ok().json(repo::submitted_by(&app.db, auth.user.id).await?))
}

async fn read(form: Multipart) -> Result<(dto::Entry, Option<Vec<u8>>)> {
    let (mut fields, file) = storage::read_form(form).await?;
    let mut take = |name: &str| fields.remove(name).unwrap_or_default();
    let entry = dto::Entry {
        title: take("title"),
        authors: take("authors"),
        abstract_text: take("abstract"),
        keywords: take("keywords"),
        strand: take("strand"),
        school_year: take("school_year").trim().to_string(),
    };
    check(&entry)?;
    Ok((entry, file.filter(|f| !f.is_empty())))
}

pub async fn submit(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require("library.submit")?;
    let (entry, file) = read(form).await?;
    let id = service::submit(&app, &auth, entry, file).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn entry(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(service::entry(&app, &auth, *id).await?))
}

pub async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    form: Multipart,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let (entry, file) = read(form).await?;
    service::update(&app, &auth, *id, entry, file).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn decide(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Decision>,
) -> Result<HttpResponse> {
    auth.require(service::MANAGE)?;
    check(&body.0)?;
    service::decide(&app, &auth, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn delete(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(service::MANAGE)?;
    service::delete(&app, &auth, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn file(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let entry = service::entry(&app, &auth, *id).await?;
    Ok(file_response(storage::get(&app, entry.file_id).await?))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/library", web::get().to(list))
        .route("/library", web::post().to(submit))
        .route("/library/mine", web::get().to(mine))
        .route("/library/{id}", web::get().to(entry))
        .route("/library/{id}", web::put().to(update))
        .route("/library/{id}", web::delete().to(delete))
        .route("/library/{id}/status", web::post().to(decide))
        .route("/library/{id}/file", web::get().to(file));
}
