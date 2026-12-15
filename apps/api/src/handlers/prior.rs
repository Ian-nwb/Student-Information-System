use actix_web::{HttpResponse, web};
use serde_json::json;

use super::check;
use crate::{
    App,
    dto::prior as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::{audit, prior as repo},
};

/// Earlier school years are kept by the Registrar, who prints Form 137.
const MANAGE: &str = "documents.manage";

async fn exists(app: &App, student_id: i64) -> Result<()> {
    let found: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM students WHERE id = $1)")
        .bind(student_id)
        .fetch_one(&app.db)
        .await?;
    if found {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

fn label(r: &dto::PriorRecord) -> String {
    format!("{}, {}", r.school_year.trim(), r.school_name.trim())
}

pub async fn list(
    auth: Auth,
    app: web::Data<App>,
    student: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(repo::list(&app.db, *student).await?))
}

pub async fn add(
    auth: Auth,
    app: web::Data<App>,
    student: web::Path<i64>,
    body: web::Json<dto::PriorRecord>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    exists(&app, *student).await?;
    let id = repo::save(&app.db, None, *student, &body, auth.user.id).await?;
    audit::insert(&app.db, auth.user.id, "records.prior.add", &label(&body)).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::PriorRecord>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    let student = repo::student_of(&app.db, *id)
        .await?
        .ok_or(AppError::NotFound)?;
    repo::save(&app.db, Some(*id), student, &body, auth.user.id).await?;
    audit::insert(&app.db, auth.user.id, "records.prior.update", &label(&body)).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    repo::student_of(&app.db, *id)
        .await?
        .ok_or(AppError::NotFound)?;
    repo::delete(&app.db, *id).await?;
    audit::insert(
        &app.db,
        auth.user.id,
        "records.prior.delete",
        &id.to_string(),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/students/{id}/prior-records", web::get().to(list))
        .route("/students/{id}/prior-records", web::post().to(add))
        .route("/prior-records/{id}", web::put().to(update))
        .route("/prior-records/{id}", web::delete().to(remove));
}
