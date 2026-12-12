use std::time::Duration;

use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use serde_json::json;

use super::{billing::file_response, check};
use crate::{
    App,
    dto::tickets as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::{setup, tickets as repo},
    services::{storage, tickets as service},
};

const PAGE: i64 = 25;

/// What the form offers.
pub async fn options(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("tickets.file")?;
    let rooms: Vec<String> = setup::rooms(&app.db)
        .await?
        .into_iter()
        .map(|r| r.name)
        .collect();
    Ok(HttpResponse::Ok().json(json!({
        "rooms": rooms,
        "categories": { "maintenance": service::categories("maintenance"), "it": service::categories("it") },
    })))
}

pub async fn create(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require("tickets.file")?;
    app.limiter.check(
        "ticket",
        auth.user.id.to_string(),
        20,
        Duration::from_secs(3600),
    )?;
    let (mut fields, photo) = storage::read_form(form).await?;
    let mut take = |name: &str| fields.remove(name).unwrap_or_default();
    let ticket = dto::NewTicket {
        department: take("department"),
        category: take("category"),
        location: take("location"),
        priority: take("priority"),
        description: take("body"),
    };
    check(&ticket)?;
    let id = service::file_ticket(&app, &auth, ticket, photo.filter(|p| !p.is_empty())).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn mine(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(repo::filed_by(&app.db, auth.user.id).await?))
}

pub async fn queue(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    let departments: Vec<String> = service::DEPARTMENTS
        .iter()
        .filter(|d| service::handles(&auth, d) && (q.department.is_empty() || q.department == **d))
        .map(|d| d.to_string())
        .collect();
    if departments.is_empty() {
        return Err(AppError::Forbidden("You do not have access to this"));
    }
    let offset = (q.page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE;
    let (rows, total) = repo::list(&app.db, &departments, &q, PAGE, offset).await?;
    Ok(HttpResponse::Ok().json(json!({ "rows": rows, "total": total, "page_size": PAGE })))
}

pub async fn view(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::view(&app, &auth, *id).await?))
}

pub async fn photo(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    let ticket = service::ticket(&app, &auth, *id).await?;
    let file = storage::get(&app, ticket.file_id.ok_or(AppError::NotFound)?).await?;
    Ok(file_response(file))
}

pub async fn assign(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Assign>,
) -> Result<HttpResponse> {
    service::assign(&app, &auth, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn step(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Step>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    service::step(&app, &auth, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn comment(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Comment>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    service::comment(&app, &auth, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/tickets", web::get().to(queue))
        .route("/tickets", web::post().to(create))
        .route("/tickets/options", web::get().to(options))
        .route("/my/tickets", web::get().to(mine))
        .route("/tickets/{id}", web::get().to(view))
        .route("/tickets/{id}/photo", web::get().to(photo))
        .route("/tickets/{id}/assign", web::post().to(assign))
        .route("/tickets/{id}/status", web::post().to(step))
        .route("/tickets/{id}/comments", web::post().to(comment));
}
