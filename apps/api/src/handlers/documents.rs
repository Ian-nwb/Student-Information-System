use std::time::Duration;

use actix_multipart::Multipart;
use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::json;

use super::{billing::read_proof, check};
use crate::{
    App,
    dto::{billing::Reject, documents as dto},
    error::Result,
    middleware::Auth,
    repositories::documents as repo,
    services::{documents as service, limiter},
};

const VIEW: &str = "documents.view";
const MANAGE: &str = "documents.manage";
const PAGE: i64 = 25;
const HOUR: Duration = Duration::from_secs(3600);

// Public

pub async fn offered(app: web::Data<App>) -> Result<HttpResponse> {
    let mut types = repo::types(&app.db).await?;
    types.retain(|t| t.fee_centavos.is_some());
    Ok(HttpResponse::Ok().json(types))
}

pub async fn graduate_request(
    req: HttpRequest,
    app: web::Data<App>,
    body: web::Json<dto::GraduateRequest>,
) -> Result<HttpResponse> {
    app.limiter
        .check("document", limiter::client(&req), 5, HOUR)?;
    check(&body.0)?;
    let references = service::request_as_graduate(&app, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "references": references })))
}

// Families

pub async fn my_requests(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::my_requests(&app, &auth.user, *id).await?))
}

pub async fn request(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::NewRequest>,
) -> Result<HttpResponse> {
    app.limiter
        .check("my-document", auth.user.id.to_string(), 20, HOUR)?;
    check(&body.0)?;
    let ids = service::request(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "ids": ids })))
}

pub async fn submit_payment(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    form: Multipart,
) -> Result<HttpResponse> {
    app.limiter
        .check("payment", auth.user.id.to_string(), 20, HOUR)?;
    let upload = read_proof(form).await?;
    let payment = service::submit_payment(&app, &auth.user, *id, upload).await?;
    Ok(HttpResponse::Created().json(json!({ "id": payment })))
}

/// One payment for several requests. `requests` lists their ids, separated by commas.
pub async fn submit_batch(
    auth: Auth,
    app: web::Data<App>,
    form: Multipart,
) -> Result<HttpResponse> {
    app.limiter
        .check("payment", auth.user.id.to_string(), 20, HOUR)?;
    let (upload, requests) = super::billing::read_proof_and(form, "requests").await?;
    let ids = requests
        .split(',')
        .map(|id| id.trim().parse())
        .collect::<std::result::Result<Vec<i64>, _>>()
        .map_err(|_| crate::error::AppError::BadRequest("Choose the requests to pay".into()))?;
    let payment = service::submit_batch(&app, &auth.user, &ids, upload).await?;
    Ok(HttpResponse::Created().json(json!({ "id": payment })))
}

// Staff

pub async fn types(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(repo::types(&app.db).await?))
}

pub async fn set_type(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::DocumentType>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::set_type(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn list(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let offset = (q.page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE;
    let (rows, total) =
        repo::requests(&app.db, &q.status, q.q.trim(), &q.sort, PAGE, offset).await?;
    Ok(HttpResponse::Ok().json(json!({ "rows": rows, "total": total, "page_size": PAGE })))
}

/// Staff, or the family that asked.
pub async fn detail(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::detail(&app, &auth, *id).await?))
}

pub async fn approve(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Approve>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::approve(&app, &auth.user, *id, body.student_id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn reject(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<Reject>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::reject(&app, &auth.user, *id, &body.reason).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn advance(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Advance>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::advance(&app, &auth.user, *id, &body.status).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn cash(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Cash>,
) -> Result<HttpResponse> {
    auth.require("billing.manage")?;
    check(&body.0)?;
    let ids: Vec<i64> = std::iter::once(*id)
        .chain(body.with.iter().copied())
        .collect();
    let (payment, receipt) =
        service::record_cash_together(&app, &auth.user, &ids, &body.reference).await?;
    Ok(HttpResponse::Created().json(json!({ "id": payment, "receipt_number": receipt })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/public/documents", web::get().to(offered))
        .route(
            "/public/document-requests",
            web::post().to(graduate_request),
        )
        .route(
            "/my/students/{id}/document-requests",
            web::get().to(my_requests),
        )
        .route(
            "/my/students/{id}/document-requests",
            web::post().to(request),
        )
        .route("/document-types", web::get().to(types))
        .route("/document-types/{id}", web::put().to(set_type))
        .route("/document-requests", web::get().to(list))
        .route("/document-requests/payments", web::post().to(submit_batch))
        .route("/document-requests/{id}", web::get().to(detail))
        .route("/document-requests/{id}/approve", web::post().to(approve))
        .route("/document-requests/{id}/reject", web::post().to(reject))
        .route("/document-requests/{id}/status", web::post().to(advance))
        .route(
            "/document-requests/{id}/payments",
            web::post().to(submit_payment),
        )
        .route("/document-requests/{id}/onsite", web::post().to(cash));
}
