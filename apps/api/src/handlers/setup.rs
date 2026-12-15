use actix_web::{HttpResponse, web};
use serde_json::json;

use super::check;
use crate::{
    App,
    dto::setup as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::setup::{self as repo, Table},
    services::setup as service,
};

const VIEW: &str = "setup.view";
const MANAGE: &str = "setup.manage";

/// Subjects, rooms, teaching loads and class schedules: school setup, or the narrower
/// permission the school can give the Registrar.
fn schedules(auth: &Auth) -> Result<()> {
    if auth.can(MANAGE) {
        return Ok(());
    }
    auth.require("setup.schedule")
}

fn created(id: i64) -> HttpResponse {
    HttpResponse::Created().json(json!({ "id": id }))
}

/// The school year a list is for: the one asked for, or the current one.
async fn school_year(app: &App, asked: Option<i64>) -> Result<i64> {
    match asked {
        Some(id) => Ok(id),
        None => Ok(service::current_school_year(app).await?.id),
    }
}

pub async fn lookups(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(json!({
        "school_years": repo::school_years(&app.db).await?,
        "grade_levels": repo::known_grade_levels(&app.db).await?,
        "rooms": repo::rooms(&app.db).await?,
        "faculty": repo::faculty(&app.db).await?,
        "grading_rules": repo::grading_rules(&app.db).await?,
    })))
}

pub async fn grade_levels(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(repo::grade_level_use(&app.db).await?))
}

pub async fn set_grade_levels(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Offered>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::set_grade_levels(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn set_grading_rules(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i32>,
    body: web::Json<dto::GradingRules>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::set_grading_rules(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn create_school_year(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::SchoolYear>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    Ok(created(
        service::create_school_year(&app, &auth.user, body.0).await?,
    ))
}

pub async fn update_school_year(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::SchoolYear>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::update_school_year(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn set_current_school_year(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::set_current_school_year(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn subjects(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(repo::subjects(&app.db, q.grade_level_id).await?))
}

pub async fn create_subject(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Subject>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    check(&body.0)?;
    Ok(created(
        service::save_subject(&app, &auth.user, None, body.0).await?,
    ))
}

pub async fn update_subject(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Subject>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    check(&body.0)?;
    service::save_subject(&app, &auth.user, Some(*id), body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn create_room(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Room>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    check(&body.0)?;
    Ok(created(
        service::save_room(&app, &auth.user, None, body.0).await?,
    ))
}

pub async fn update_room(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Room>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    check(&body.0)?;
    service::save_room(&app, &auth.user, Some(*id), body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn sections(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let year = school_year(&app, q.school_year_id).await?;
    Ok(HttpResponse::Ok().json(repo::sections(&app.db, year, q.grade_level_id).await?))
}

pub async fn section(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(
        repo::section(&app.db, *id)
            .await?
            .ok_or(AppError::NotFound)?,
    ))
}

pub async fn create_section(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewSection>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    Ok(created(
        service::create_section(&app, &auth.user, body.0).await?,
    ))
}

pub async fn update_section(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::SectionDetails>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::update_section(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn offerings(
    auth: Auth,
    app: web::Data<App>,
    section: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    Ok(HttpResponse::Ok().json(repo::offerings(&app.db, *section).await?))
}

pub async fn create_offering(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewOffering>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    Ok(created(
        service::create_offering(&app, &auth.user, body.0).await?,
    ))
}

pub async fn update_offering(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::OfferingDetails>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    service::update_offering(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn add_slot(
    auth: Auth,
    app: web::Data<App>,
    offering: web::Path<i64>,
    body: web::Json<dto::Slot>,
) -> Result<HttpResponse> {
    schedules(&auth)?;
    check(&body.0)?;
    Ok(created(
        service::add_slot(&app, &auth.user, *offering, body.0).await?,
    ))
}

pub async fn fees(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Filter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let year = school_year(&app, q.school_year_id).await?;
    Ok(HttpResponse::Ok().json(repo::fees(&app.db, year, q.grade_level_id).await?))
}

pub async fn create_fee(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewFee>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    Ok(created(
        service::create_fee(&app, &auth.user, body.0).await?,
    ))
}

pub async fn update_fee(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::FeeDetails>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::update_fee(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(String, i64)>,
) -> Result<HttpResponse> {
    let (kind, id) = path.into_inner();
    let table = match kind.as_str() {
        "subjects" => Table::Subject,
        "rooms" => Table::Room,
        "sections" => Table::Section,
        "offerings" => Table::Offering,
        "slots" => Table::Slot,
        "fees" => Table::Fee,
        _ => return Err(AppError::NotFound),
    };
    match table {
        Table::Subject | Table::Room | Table::Offering | Table::Slot => schedules(&auth)?,
        _ => auth.require(MANAGE)?,
    }
    service::delete(&app, &auth.user, table, id).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// The signed-in teacher's own weekly timetable for the current school year.
pub async fn my_schedule(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    let Some(year) = repo::current_school_year(&app.db).await? else {
        return Ok(HttpResponse::Ok().json(json!({ "school_year": null, "rows": [] })));
    };
    let rows = repo::teacher_timetable(&app.db, auth.user.id, year.id).await?;
    Ok(HttpResponse::Ok().json(json!({ "school_year": year.name, "rows": rows })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/setup/lookups", web::get().to(lookups))
        .route("/setup/grade-levels", web::get().to(grade_levels))
        .route("/setup/grade-levels", web::put().to(set_grade_levels))
        .route(
            "/setup/grading-rules/{id}",
            web::put().to(set_grading_rules),
        )
        .route("/setup/school-years", web::post().to(create_school_year))
        .route(
            "/setup/school-years/{id}",
            web::put().to(update_school_year),
        )
        .route(
            "/setup/school-years/{id}/current",
            web::post().to(set_current_school_year),
        )
        .route("/setup/subjects", web::get().to(subjects))
        .route("/setup/subjects", web::post().to(create_subject))
        .route("/setup/subjects/{id}", web::put().to(update_subject))
        .route("/setup/rooms", web::post().to(create_room))
        .route("/setup/rooms/{id}", web::put().to(update_room))
        .route("/setup/sections", web::get().to(sections))
        .route("/setup/sections", web::post().to(create_section))
        .route("/setup/sections/{id}", web::get().to(section))
        .route("/setup/sections/{id}", web::put().to(update_section))
        .route("/setup/sections/{id}/offerings", web::get().to(offerings))
        .route("/setup/offerings", web::post().to(create_offering))
        .route("/setup/offerings/{id}", web::put().to(update_offering))
        .route("/setup/offerings/{id}/slots", web::post().to(add_slot))
        .route("/setup/fees", web::get().to(fees))
        .route("/setup/fees", web::post().to(create_fee))
        .route("/setup/fees/{id}", web::put().to(update_fee))
        .route("/setup/{kind}/{id}", web::delete().to(remove))
        .route("/my/schedule", web::get().to(my_schedule));
}
