use actix_web::{HttpResponse, web};
use futures_util::try_join;
use serde_json::json;

use super::check;
use crate::{
    App,
    dto::evaluation as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::evaluation as repo,
    services::evaluation::{self as service, MANAGE},
};

pub async fn list(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(repo::forms(&app.db).await?))
}

pub async fn create(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Form>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    let id = service::save(&app, &auth.user, None, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Form>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::save(&app, &auth.user, Some(*id), body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn delete(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::delete(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn view(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let (form, questions, results) = try_join!(
        repo::form(&app.db, *id),
        repo::questions(&app.db, *id),
        repo::results(&app.db, *id, None)
    )?;
    let form = form.ok_or(AppError::NotFound)?;
    Ok(
        HttpResponse::Ok()
            .json(json!({ "form": form, "questions": questions, "results": results })),
    )
}

pub async fn result(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, i64)>,
) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::result(&app, &auth, path.0, path.1).await?))
}

pub async fn mine(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::mine(&app, &auth.user).await?))
}

pub async fn answer(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, i64)>,
    body: web::Json<dto::Response>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    service::answer(&app, &auth.user, path.0, path.1, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn my_results(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::my_results(&app, &auth.user).await?))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/evaluations", web::get().to(list))
        .route("/evaluations", web::post().to(create))
        .route("/evaluations/{id}", web::get().to(view))
        .route("/evaluations/{id}", web::put().to(update))
        .route("/evaluations/{id}", web::delete().to(delete))
        .route(
            "/evaluations/{id}/teachers/{teacher}",
            web::get().to(result),
        )
        .route("/my/evaluations", web::get().to(mine))
        .route("/my/evaluations/{id}/{teacher}", web::post().to(answer))
        .route("/my/evaluation-results", web::get().to(my_results));
}
