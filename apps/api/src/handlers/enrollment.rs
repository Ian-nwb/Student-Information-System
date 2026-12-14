use std::time::Duration;

use actix_multipart::Multipart;
use actix_web::{HttpRequest, HttpResponse, http::header, web};
use serde_json::json;

use super::check;
use crate::{
    App,
    dto::{enrollment as dto, import::Import},
    error::{AppError, Result},
    middleware::Auth,
    repositories::{enrollment as repo, setup},
    services::{enrollment as service, import, limiter, storage},
};

const VIEW: &str = "enrollment.view";
const MANAGE: &str = "enrollment.manage";
const PAGE: i64 = 25;

fn known_document(kind: &str) -> Result<()> {
    if service::DOCUMENTS.contains(&kind) {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

/// The applicant's upload token travels in a header so it stays out of access logs.
fn upload_token(req: &HttpRequest) -> Result<String> {
    req.headers()
        .get("x-upload-token")
        .and_then(|v| v.to_str().ok())
        .filter(|t| t.len() == 64)
        .map(str::to_owned)
        .ok_or(AppError::Unauthorized("This link is not valid"))
}

// Public

pub async fn public_status(app: web::Data<App>) -> Result<HttpResponse> {
    let period = repo::open_period(&app.db).await?;
    Ok(HttpResponse::Ok().json(json!({
        "open": period.is_some(),
        "period": period,
        "grade_levels": setup::grade_levels(&app.db).await?.into_iter().filter(|g| g.offered).collect::<Vec<_>>(),
    })))
}

pub async fn apply(
    req: HttpRequest,
    app: web::Data<App>,
    body: web::Json<dto::Apply>,
) -> Result<HttpResponse> {
    app.limiter
        .check("apply", limiter::client(&req), 5, Duration::from_secs(3600))?;
    check(&body.0)?;
    Ok(HttpResponse::Created().json(service::apply(&app, body.0).await?))
}

pub async fn applicant_view(req: HttpRequest, app: web::Data<App>) -> Result<HttpResponse> {
    app.limiter.check(
        "applicant",
        limiter::client(&req),
        60,
        Duration::from_secs(3600),
    )?;
    Ok(HttpResponse::Ok().json(service::applicant_view(&app, &upload_token(&req)?).await?))
}

pub async fn applicant_upload(
    req: HttpRequest,
    app: web::Data<App>,
    kind: web::Path<String>,
    form: Multipart,
) -> Result<HttpResponse> {
    app.limiter.check(
        "applicant",
        limiter::client(&req),
        60,
        Duration::from_secs(3600),
    )?;
    known_document(&kind)?;
    let token = upload_token(&req)?;
    let bytes = storage::read_upload(form).await?;
    service::upload_document(&app, &token, &kind, bytes).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn applicant_onsite(
    req: HttpRequest,
    app: web::Data<App>,
    kind: web::Path<String>,
) -> Result<HttpResponse> {
    app.limiter.check(
        "applicant",
        limiter::client(&req),
        60,
        Duration::from_secs(3600),
    )?;
    known_document(&kind)?;
    service::bring_onsite(&app, &upload_token(&req)?, &kind).await?;
    Ok(HttpResponse::NoContent().finish())
}

// Registrar

pub async fn periods(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(repo::periods(&app.db).await?))
}

pub async fn set_period(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Period>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::set_period(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn list(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let year = match q.school_year_id {
        Some(id) => id,
        None => match repo::periods(&app.db)
            .await?
            .into_iter()
            .find(|p| p.is_open || p.is_current)
        {
            Some(p) => p.id,
            None => {
                return Ok(
                    HttpResponse::Ok().json(json!({ "rows": [], "total": 0, "page_size": PAGE }))
                );
            }
        },
    };
    let offset = (q.page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE;
    let (rows, total) = repo::list(
        &app.db,
        year,
        &q.status,
        q.grade_level_id,
        q.q.trim(),
        PAGE,
        offset,
    )
    .await?;
    Ok(HttpResponse::Ok()
        .json(json!({ "rows": rows, "total": total, "page_size": PAGE, "school_year_id": year })))
}

pub async fn detail(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(service::application(&app, *id).await?))
}

pub async fn sections(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(repo::candidate_sections(&app.db, *id).await?))
}

pub async fn review(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::start_review(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn register(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Register>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(service::register(&app, &auth.user, *id, body.section_id).await?))
}

pub async fn reject(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Reject>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::reject(&app, &auth.user, *id, &body.reason).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// Checks a file of students the school already has, or imports it.
pub async fn import(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<Import>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(import::students(&app, &auth.user, body.0).await?))
}

pub async fn transfer(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::TransferMany>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    check(&body.to)?;
    let dto::TransferMany { enrollment_ids, to } = body.0;
    service::transfer(&app, &auth.user, &enrollment_ids, to).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn correct(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Correct>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    Ok(HttpResponse::Ok().json(service::correct(&app, &auth.user, *id, body.0).await?))
}

pub async fn complete_document(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, String)>,
    body: web::Json<dto::CompleteDocument>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let (id, kind) = path.into_inner();
    known_document(&kind)?;
    service::complete_document(&app, &auth.user, id, &kind, body.complete).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn document_file(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, String)>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let (id, kind) = path.into_inner();
    known_document(&kind)?;
    let file = service::document_file(&app, id, &kind).await?;
    Ok(HttpResponse::Ok()
        .content_type(file.content_type)
        .insert_header((header::CACHE_CONTROL, "private, no-store"))
        .insert_header((header::CONTENT_DISPOSITION, "inline"))
        .body(file.bytes))
}

pub async fn class_list(
    auth: Auth,
    app: web::Data<App>,
    section: web::Path<i64>,
) -> Result<HttpResponse> {
    if auth.require(VIEW).is_err() {
        auth.require("setup.view")?;
    }
    Ok(HttpResponse::Ok().json(repo::class_list(&app.db, *section).await?))
}

// Student and parent portal

pub async fn my_students(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::my_students(&app, &auth.user).await?))
}

pub async fn reenroll(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Reenroll>,
) -> Result<HttpResponse> {
    let reference = service::reenroll(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "reference": reference })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/public/enrollment", web::get().to(public_status))
        .route("/public/applications", web::post().to(apply))
        .route("/public/application", web::get().to(applicant_view))
        .route(
            "/public/application/documents/{kind}",
            web::post().to(applicant_upload),
        )
        .route(
            "/public/application/documents/{kind}/onsite",
            web::post().to(applicant_onsite),
        )
        .route("/enrollment/periods", web::get().to(periods))
        .route("/enrollment/periods/{id}", web::put().to(set_period))
        .route("/enrollments", web::get().to(list))
        .route("/enrollments/import", web::post().to(import))
        .route("/enrollments/transfer", web::post().to(transfer))
        .route("/enrollments/{id}", web::get().to(detail))
        .route("/enrollments/{id}/details", web::put().to(correct))
        .route("/enrollments/{id}/sections", web::get().to(sections))
        .route("/enrollments/{id}/review", web::post().to(review))
        .route("/enrollments/{id}/register", web::post().to(register))
        .route("/enrollments/{id}/reject", web::post().to(reject))
        .route(
            "/enrollments/{id}/documents/{kind}",
            web::put().to(complete_document),
        )
        .route(
            "/enrollments/{id}/documents/{kind}/file",
            web::get().to(document_file),
        )
        .route("/sections/{id}/students", web::get().to(class_list))
        .route("/my/students", web::get().to(my_students))
        .route("/my/students/{id}/enroll", web::post().to(reenroll));
}
