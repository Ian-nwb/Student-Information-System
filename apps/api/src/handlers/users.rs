use actix_web::{HttpResponse, web};

use super::check;
use crate::{
    App, dto,
    error::Result,
    middleware::Auth,
    repositories::{audit, users},
    services::users as service,
};

const PAGE: i64 = 25;

fn offset(page: Option<i64>) -> i64 {
    (page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE
}

pub async fn roles(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("users.manage")?;
    Ok(HttpResponse::Ok().json(users::roles(&app.db).await?))
}

pub async fn list(
    auth: Auth,
    app: web::Data<App>,
    query: web::Query<dto::UserQuery>,
) -> Result<HttpResponse> {
    auth.require("users.manage")?;
    let (rows, total) = users::search(
        &app.db,
        query.q.trim(),
        &query.role,
        &query.sort,
        PAGE,
        offset(query.page),
    )
    .await?;
    Ok(HttpResponse::Ok()
        .json(serde_json::json!({ "rows": rows, "total": total, "page_size": PAGE })))
}

pub async fn create(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewUser>,
) -> Result<HttpResponse> {
    auth.require("users.manage")?;
    check(&body.0)?;
    Ok(HttpResponse::Created().json(service::create(&app, &auth.user, body.0).await?))
}

pub async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::UpdateUser>,
) -> Result<HttpResponse> {
    auth.require("users.manage")?;
    check(&body.0)?;
    Ok(
        match service::update(&app, &auth.user, *id, body.0).await? {
            Some(invite) => HttpResponse::Ok().json(invite),
            None => HttpResponse::NoContent().finish(),
        },
    )
}

pub async fn reset_password(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require("users.manage")?;
    Ok(HttpResponse::Ok().json(service::reset_password(&app, &auth.user, *id).await?))
}

pub async fn audit_log(
    auth: Auth,
    app: web::Data<App>,
    query: web::Query<dto::AuditQuery>,
) -> Result<HttpResponse> {
    auth.require("audit.view")?;
    let (rows, total) = audit::page(&app.db, &query, PAGE, offset(query.page)).await?;
    Ok(HttpResponse::Ok()
        .json(serde_json::json!({ "rows": rows, "total": total, "page_size": PAGE })))
}
