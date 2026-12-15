use actix_web::{HttpResponse, web};

use super::check;
use crate::{
    App, dto, error::Result, middleware::Auth, repositories::checklist as repo,
    services::checklist as service,
};

type Period = web::Path<(i64, i16)>;

async fn view(auth: Auth, app: web::Data<App>, path: Period) -> Result<HttpResponse> {
    let (section, period) = path.into_inner();
    Ok(HttpResponse::Ok().json(service::view(&app, &auth, section, period).await?))
}

async fn save(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, i16, i64)>,
    body: web::Json<dto::checklist::LearnerRatings>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    let (section, period, enrollment) = path.into_inner();
    service::save(&app, &auth, section, period, enrollment, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn submit(auth: Auth, app: web::Data<App>, path: Period) -> Result<HttpResponse> {
    let (section, period) = path.into_inner();
    service::submit(&app, &auth, section, period).await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn give_back(
    auth: Auth,
    app: web::Data<App>,
    path: Period,
    body: web::Json<dto::academics::Return>,
) -> Result<HttpResponse> {
    auth.require("grades.manage")?;
    check(&body.0)?;
    let (section, period) = path.into_inner();
    service::give_back(&app, &auth, section, period, &body.reason).await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn release(auth: Auth, app: web::Data<App>, path: Period) -> Result<HttpResponse> {
    auth.require("grades.manage")?;
    let (section, period) = path.into_inner();
    let mails = service::release(&app, &auth, section, period).await?;
    crate::services::email::send_later(app, mails);
    Ok(HttpResponse::NoContent().finish())
}

async fn summaries(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::checklist::Period>,
) -> Result<HttpResponse> {
    auth.require("grades.view")?;
    Ok(HttpResponse::Ok().json(repo::summaries(&app.db, q.school_year_id, q.quarter).await?))
}

async fn items(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("setup.view")?;
    Ok(HttpResponse::Ok().json(repo::items(&app.db).await?))
}

async fn set_items(
    auth: Auth,
    app: web::Data<App>,
    grade: web::Path<i32>,
    body: web::Json<dto::checklist::Skills>,
) -> Result<HttpResponse> {
    auth.require("setup.manage")?;
    check(&body.0)?;
    service::set_items(&app, &auth.user, *grade, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    let one = "/sections/{id}/checklist/{period}";
    cfg.route(one, web::get().to(view))
        .route(
            &format!("{one}/learners/{{enrollment}}"),
            web::put().to(save),
        )
        .route(&format!("{one}/submit"), web::post().to(submit))
        .route(&format!("{one}/return"), web::post().to(give_back))
        .route(&format!("{one}/release"), web::post().to(release))
        .route("/grades/checklists", web::get().to(summaries))
        .route("/setup/checklists", web::get().to(items))
        .route("/setup/checklists/{grade}", web::put().to(set_items));
}
