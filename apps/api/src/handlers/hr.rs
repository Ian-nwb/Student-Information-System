use std::time::Duration;

use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use futures_util::try_join;
use serde_json::json;

use super::{billing::file_response, check};
use crate::{
    App,
    dto::{hr as dto, leave::Year},
    error::{AppError, Result},
    middleware::Auth,
    repositories::hr as repo,
    services::{billing::today, holidays, hr as service, storage},
};

const MANAGE: &str = "hr.manage";
const HOLIDAYS: &str = "holidays.manage";

// Employee records

pub async fn employees(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let (rows, candidates) = try_join!(repo::employees(&app.db, None), repo::candidates(&app.db))?;
    Ok(HttpResponse::Ok().json(json!({ "rows": rows, "candidates": candidates })))
}

pub async fn create(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewEmployee>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    let id = service::create_employee(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::EmployeeDetails>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::update_employee(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

// Time records

/// Totals per employee. The days are left out; they come with one employee's record.
pub async fn attendance(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Range>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let mut rows = service::time_records(&app, &q, None).await?;
    rows.iter_mut().for_each(|r| r.days.clear());
    Ok(HttpResponse::Ok().json(rows))
}

pub async fn time_record(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    q: web::Query<dto::Range>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let record = service::time_records(&app, &q, Some(*id))
        .await?
        .pop()
        .ok_or(AppError::NotFound)?;
    Ok(HttpResponse::Ok().json(record))
}

pub async fn add_entry(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::NewEntry>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::add_entry(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn correct_entry(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::EntryTimes>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::correct_entry(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn photo(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, String)>,
) -> Result<HttpResponse> {
    let (id, side) = path.into_inner();
    let time_in = match side.as_str() {
        "in" => true,
        "out" => false,
        _ => return Err(AppError::NotFound),
    };
    Ok(file_response(
        service::photo(&app, &auth, id, time_in).await?,
    ))
}

// The employee

pub async fn my_record(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Range>,
) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(json!({
        "record": service::my_record(&app, &auth.user, &q).await?,
        "today": today(),
        "photo_days": repo::photo_days(&app.db).await?,
    })))
}

/// A multipart form: action ("in" or "out") and the photo.
pub async fn clock(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    app.limiter.check(
        "time-clock",
        auth.user.id.to_string(),
        20,
        Duration::from_secs(3600),
    )?;
    let (fields, file) = storage::read_form(form).await?;
    let time_in = match fields.get("action").map(String::as_str) {
        Some("in") => true,
        Some("out") => false,
        _ => return Err(AppError::BadRequest("Choose time in or time out".into())),
    };
    let photo = file
        .filter(|f| !f.is_empty())
        .ok_or_else(|| AppError::BadRequest("A photo is needed to time in or out".into()))?;
    service::clock(&app, &auth.user, time_in, photo).await?;
    Ok(HttpResponse::NoContent().finish())
}

// Holidays

pub async fn holiday_list(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Range>,
) -> Result<HttpResponse> {
    auth.require(HOLIDAYS)?;
    Ok(HttpResponse::Ok().json(repo::holidays(&app.db, q.from, q.to).await?))
}

pub async fn set_holiday(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Holiday>,
) -> Result<HttpResponse> {
    auth.require(HOLIDAYS)?;
    check(&body.0)?;
    service::set_holiday(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// Philippine holidays from the public calendar, to pick from.
pub async fn philippine_holidays(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<Year>,
) -> Result<HttpResponse> {
    auth.require(HOLIDAYS)?;
    Ok(HttpResponse::Ok().json(holidays::philippines(&app, q.year).await?))
}

pub async fn add_holidays(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Holidays>,
) -> Result<HttpResponse> {
    auth.require(HOLIDAYS)?;
    check(&body.0)?;
    for h in body.0.holidays {
        service::set_holiday(&app, &auth.user, h).await?;
    }
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove_holiday(
    auth: Auth,
    app: web::Data<App>,
    day: web::Path<chrono::NaiveDate>,
) -> Result<HttpResponse> {
    auth.require(HOLIDAYS)?;
    service::remove_holiday(&app, &auth.user, *day).await?;
    Ok(HttpResponse::NoContent().finish())
}

// Settings

pub async fn photo_days(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let days = repo::photo_days(&app.db).await?;
    Ok(HttpResponse::Ok().json(json!({ "days": days })))
}

pub async fn photo_retention(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::PhotoRetention>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::set_photo_days(&app, &auth.user, body.days).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/hr/employees", web::get().to(employees))
        .route("/hr/employees", web::post().to(create))
        .route("/hr/employees/{id}", web::put().to(update))
        .route("/hr/employees/{id}/time-record", web::get().to(time_record))
        .route("/hr/employees/{id}/time-entries", web::post().to(add_entry))
        .route("/hr/attendance", web::get().to(attendance))
        .route("/hr/time-entries/{id}", web::put().to(correct_entry))
        .route("/holidays", web::get().to(holiday_list))
        .route("/holidays", web::post().to(set_holiday))
        .route("/holidays/philippines", web::get().to(philippine_holidays))
        .route("/holidays/import", web::post().to(add_holidays))
        .route("/holidays/{day}", web::delete().to(remove_holiday))
        .route("/hr/photo-retention", web::get().to(photo_days))
        .route("/hr/photo-retention", web::put().to(photo_retention))
        .route("/my/time-record", web::get().to(my_record))
        .route("/my/time-clock", web::post().to(clock))
        .route("/time-entries/{id}/photo/{side}", web::get().to(photo));
}
