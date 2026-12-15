use std::time::Duration;

use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use serde_json::json;

use super::{billing::file_response, check};
use crate::{
    App,
    dto::leave as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::{hr as hr_repo, leave as repo},
    services::{billing::today, hr, leave as service, storage},
};

const MANAGE: &str = "hr.manage";
const PAGE: i64 = 25;

// The employee

pub async fn mine(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Year>,
) -> Result<HttpResponse> {
    let Some(id) = hr_repo::employee_id_of(&app.db, auth.user.id).await? else {
        return Ok(HttpResponse::Ok().json(json!({ "employee": false })));
    };
    Ok(HttpResponse::Ok().json(json!({
        "employee": true,
        "credits": repo::credits(&app.db, id, q.year).await?,
        "requests": repo::requests_of(&app.db, id).await?,
    })))
}

pub async fn file(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewLeave>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    let id = service::file(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn cancel(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    service::cancel_own(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// A multipart form with the file.
pub async fn add_proof(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    form: Multipart,
) -> Result<HttpResponse> {
    app.limiter.check(
        "leave-proof",
        auth.user.id.to_string(),
        20,
        Duration::from_secs(3600),
    )?;
    let bytes = storage::read_upload(form).await?;
    service::add_proof(&app, &auth.user, *id, bytes).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn proof(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    Ok(file_response(service::proof(&app, &auth, *id).await?))
}

// HR and the Owner

pub async fn carry_over(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let year = chrono::Datelike::year(&today());
    Ok(HttpResponse::Ok().json(json!({
        "year": year,
        "rows": repo::carry_over(&app.db, year).await?,
    })))
}

pub async fn apply_carry_over(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::carry_over(&app, &auth.user).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn list(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let offset = (q.page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE;
    let (rows, total) =
        repo::requests(&app.db, &q.status, q.q.trim(), &q.sort, PAGE, offset).await?;
    Ok(HttpResponse::Ok().json(json!({ "rows": rows, "total": total, "page_size": PAGE })))
}

pub async fn decide(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Decision>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::decide(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn types(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(repo::types(&app.db).await?))
}

pub async fn set_type(
    auth: Auth,
    app: web::Data<App>,
    key: web::Path<String>,
    body: web::Json<dto::TypeDays>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::set_type_days(&app, &auth.user, &key, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn employee(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    q: web::Query<dto::Year>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let e = hr::employee(&app, *id).await?;
    Ok(HttpResponse::Ok().json(json!({
        "user_id": e.user_id,
        "full_name": e.full_name,
        "employee_number": e.employee_number,
        "position": e.position,
        "department": e.department,
        "credits": repo::credits(&app.db, *id, q.year).await?,
        "requests": repo::requests_of(&app.db, *id).await?,
    })))
}

pub async fn set_credit(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, String)>,
    body: web::Json<dto::CreditDays>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    let (id, key) = path.into_inner();
    if !repo::types(&app.db).await?.iter().any(|t| t.key == key) {
        return Err(AppError::NotFound);
    }
    service::set_credit(&app, &auth.user, id, &key, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/my/leave", web::get().to(mine))
        .route("/my/leave", web::post().to(file))
        .route("/my/leave/{id}/cancel", web::post().to(cancel))
        .route("/my/leave/{id}/proof", web::post().to(add_proof))
        .route("/leave/{id}/proof", web::get().to(proof))
        .route("/hr/leave", web::get().to(list))
        .route("/hr/leave-carry-over", web::get().to(carry_over))
        .route("/hr/leave-carry-over", web::post().to(apply_carry_over))
        .route("/hr/leave/{id}/decision", web::post().to(decide))
        .route("/hr/leave-types", web::get().to(types))
        .route("/hr/leave-types/{key}", web::put().to(set_type))
        .route("/hr/employees/{id}/leave", web::get().to(employee))
        .route(
            "/hr/employees/{id}/leave-credits/{key}",
            web::put().to(set_credit),
        );
}
