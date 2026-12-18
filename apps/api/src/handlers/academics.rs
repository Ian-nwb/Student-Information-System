use actix_web::{HttpResponse, web};
use serde_json::json;

use super::check;
use crate::{
    App, dto::academics as dto, error::Result, middleware::Auth, services::academics as service,
};

type Sheet = web::Path<(i64, i16)>;

pub async fn my_classes(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::my_classes(&app, &auth.user).await?))
}

pub async fn sheet(auth: Auth, app: web::Data<App>, path: Sheet) -> Result<HttpResponse> {
    let (offering, quarter) = path.into_inner();
    Ok(HttpResponse::Ok().json(service::sheet_view(&app, &auth, offering, quarter).await?))
}

pub async fn save_sheet(
    auth: Auth,
    app: web::Data<App>,
    path: Sheet,
    body: web::Json<dto::SaveSheet>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    let (offering, quarter) = path.into_inner();
    Ok(HttpResponse::Ok().json(service::save_sheet(&app, &auth, offering, quarter, body.0).await?))
}

pub async fn submit(auth: Auth, app: web::Data<App>, path: Sheet) -> Result<HttpResponse> {
    let (offering, quarter) = path.into_inner();
    service::submit(&app, &auth, offering, quarter).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn lock(auth: Auth, app: web::Data<App>, path: Sheet) -> Result<HttpResponse> {
    auth.require("grades.manage")?;
    let (offering, quarter) = path.into_inner();
    service::lock(&app, &auth, offering, quarter).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn return_sheet(
    auth: Auth,
    app: web::Data<App>,
    path: Sheet,
    body: web::Json<dto::Return>,
) -> Result<HttpResponse> {
    auth.require("grades.manage")?;
    check(&body.0)?;
    let (offering, quarter) = path.into_inner();
    service::return_sheet(&app, &auth, offering, quarter, &body.reason).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn sheets(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::SheetFilter>,
) -> Result<HttpResponse> {
    auth.require("grades.view")?;
    Ok(HttpResponse::Ok().json(service::sheets(&app, q.into_inner()).await?))
}

pub async fn release(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Release>,
) -> Result<HttpResponse> {
    auth.require("grades.manage")?;
    let (released, mails) = service::release(&app, &auth, body.0).await?;
    crate::services::email::send_later(app, mails);
    Ok(HttpResponse::Ok().json(json!({ "released": released })))
}

pub async fn attendance(
    auth: Auth,
    app: web::Data<App>,
    section: web::Path<i64>,
    q: web::Query<dto::Day>,
) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok()
        .json(service::attendance_day(&app, &auth, service::Roll::Section(*section), q.day).await?))
}

pub async fn save_attendance(
    auth: Auth,
    app: web::Data<App>,
    section: web::Path<i64>,
    body: web::Json<dto::SaveAttendance>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    service::save_attendance(&app, &auth, service::Roll::Section(*section), body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn import(
    auth: Auth,
    app: web::Data<App>,
    section: web::Path<i64>,
    body: web::Json<dto::Import>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    Ok(HttpResponse::Ok()
        .json(service::import(&app, &auth, service::Roll::Section(*section), body.0).await?))
}

pub async fn class_attendance(
    auth: Auth,
    app: web::Data<App>,
    class: web::Path<i64>,
    q: web::Query<dto::Day>,
) -> Result<HttpResponse> {
    let roll = service::Roll::Class(*class);
    Ok(HttpResponse::Ok().json(service::attendance_day(&app, &auth, roll, q.day).await?))
}

pub async fn save_class_attendance(
    auth: Auth,
    app: web::Data<App>,
    class: web::Path<i64>,
    body: web::Json<dto::SaveAttendance>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    service::save_attendance(&app, &auth, service::Roll::Class(*class), body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn import_class(
    auth: Auth,
    app: web::Data<App>,
    class: web::Path<i64>,
    body: web::Json<dto::Import>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    let roll = service::Roll::Class(*class);
    Ok(HttpResponse::Ok().json(service::import(&app, &auth, roll, body.0).await?))
}

pub async fn mapping(_auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(json!({ "mapping": service::mapping(&app).await? })))
}

/// What Form 137 and the certificates of a student are printed from.
pub async fn records(
    auth: Auth,
    app: web::Data<App>,
    student: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require("documents.manage")?;
    Ok(HttpResponse::Ok().json(service::records(&app, &auth, *student).await?))
}

pub async fn report_card(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::report_card(&app, &auth, *id).await?))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/my/classes", web::get().to(my_classes))
        .route("/grade-sheets/{offering}/{quarter}", web::get().to(sheet))
        .route(
            "/grade-sheets/{offering}/{quarter}",
            web::put().to(save_sheet),
        )
        .route(
            "/grade-sheets/{offering}/{quarter}/submit",
            web::post().to(submit),
        )
        .route(
            "/grade-sheets/{offering}/{quarter}/lock",
            web::post().to(lock),
        )
        .route(
            "/grade-sheets/{offering}/{quarter}/return",
            web::post().to(return_sheet),
        )
        .route("/grades/sheets", web::get().to(sheets))
        .route("/grades/release", web::post().to(release))
        .route("/sections/{id}/attendance", web::get().to(attendance))
        .route("/sections/{id}/attendance", web::put().to(save_attendance))
        .route("/sections/{id}/attendance/import", web::post().to(import))
        .route("/classes/{id}/attendance", web::get().to(class_attendance))
        .route(
            "/classes/{id}/attendance",
            web::put().to(save_class_attendance),
        )
        .route(
            "/classes/{id}/attendance/import",
            web::post().to(import_class),
        )
        .route("/attendance/mapping", web::get().to(mapping))
        .route("/students/{id}/records", web::get().to(records))
        .route("/report-cards/{id}", web::get().to(report_card));
}
