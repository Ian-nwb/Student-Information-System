use actix_web::{HttpResponse, web};
use serde_json::json;

use super::check;
use crate::{
    App,
    dto::payroll as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::payroll as repo,
    services::{payroll as service, year_end},
};

const MANAGE: &str = "hr.manage";
const APPROVE: &str = "payroll.approve";

/// A CSV download.
pub fn csv_response((name, body): (String, String)) -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/csv; charset=utf-8")
        .insert_header((
            "Content-Disposition",
            format!("attachment; filename=\"{name}\""),
        ))
        .insert_header(("Cache-Control", "no-store"))
        .body(body)
}

pub async fn runs(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(repo::runs(&app.db).await?))
}

pub async fn create(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewRun>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let id = service::create(&app, &auth.user, body.starts_on).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn run(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let run = repo::run(&app.db, *id).await?.ok_or(AppError::NotFound)?;
    let payslips = repo::payslips(&app.db, *id).await?;
    Ok(HttpResponse::Ok().json(json!({ "run": run, "payslips": payslips })))
}

pub async fn recompute(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::recompute(&app, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn delete(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::delete(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn extras(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Extras>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::set_extras(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn step(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Step>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::step(&app, &auth.user, auth.can(APPROVE), *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn register(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(csv_response(service::register_csv(&app, *id).await?))
}

pub async fn bank(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(csv_response(service::bank_csv(&app, *id).await?))
}

pub async fn remittance(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Remittance>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(csv_response(service::remittance_csv(&app, q.0).await?))
}

pub async fn adjust(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Adjustment>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::adjust(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove_adjustment(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::remove_adjustment(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn loans(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(repo::loans(&app.db, None).await?))
}

pub async fn add_loan(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewLoan>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::add_loan(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn set_loan(
    auth: Auth,
    app: web::Data<App>,
    path: web::Path<(i64, String)>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    let stopped = match path.1.as_str() {
        "stop" => true,
        "resume" => false,
        _ => return Err(AppError::NotFound),
    };
    service::stop_loan(&app, &auth.user, path.0, stopped).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn rates(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(json!({
        "rates": repo::rates(&app.db).await?,
        "brackets": repo::brackets(&app.db).await?,
    })))
}

pub async fn set_rates(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::AllRates>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::set_rates(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn overtime(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Overtime>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    service::approve_overtime(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

// The employee

pub async fn mine(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(repo::payslips_of(&app.db, auth.user.id).await?))
}

/// HR, or the employee once the payroll is released.
pub async fn payslip(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    let slip = service::payslip(&app, *id).await?;
    if !auth.can(MANAGE) && (slip.user_id != auth.user.id || slip.status != "released") {
        return Err(AppError::NotFound);
    }
    Ok(HttpResponse::Ok().json(slip))
}

#[derive(serde::Deserialize)]
pub struct TaxYear {
    pub year: i32,
}

fn tax_year(year: i32) -> Result<i32> {
    if (2000..=2100).contains(&year) {
        Ok(year)
    } else {
        Err(AppError::BadRequest("Choose a year".into()))
    }
}

/// HR: every employee's year, for Form 2316 and the alphalist.
pub async fn year_end(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<TaxYear>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(HttpResponse::Ok().json(year_end::year(&app, tax_year(q.year)?, None).await?))
}

pub async fn alphalist(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<TaxYear>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    Ok(csv_response(
        year_end::alphalist_csv(&app, tax_year(q.year)?).await?,
    ))
}

/// One employee's Form 2316 figures: HR, or the employee.
pub async fn certificate(
    auth: Auth,
    app: web::Data<App>,
    employee: web::Path<i64>,
    q: web::Query<TaxYear>,
) -> Result<HttpResponse> {
    if !auth.can(MANAGE) && repo::employee_of(&app.db, auth.user.id).await? != Some(*employee) {
        return Err(AppError::NotFound);
    }
    let data = year_end::year(&app, tax_year(q.year)?, Some(*employee)).await?;
    if data.rows.is_empty() {
        return Err(AppError::BadRequest(
            "There is no approved payroll for this employee in that year".into(),
        ));
    }
    Ok(HttpResponse::Ok().json(data))
}

/// The employee's own record id, for the link to their certificate.
pub async fn my_employee(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok()
        .json(json!({ "employee_id": repo::employee_of(&app.db, auth.user.id).await? })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/payroll/runs", web::get().to(runs))
        .route("/payroll/runs", web::post().to(create))
        .route("/payroll/runs/{id}", web::get().to(run))
        .route("/payroll/runs/{id}", web::delete().to(delete))
        .route("/payroll/runs/{id}/compute", web::post().to(recompute))
        .route("/payroll/runs/{id}/extras", web::put().to(extras))
        .route("/payroll/runs/{id}/status", web::post().to(step))
        .route("/payroll/runs/{id}/register.csv", web::get().to(register))
        .route("/payroll/runs/{id}/bank.csv", web::get().to(bank))
        .route("/payroll/remittance.csv", web::get().to(remittance))
        .route("/payroll/payslips/{id}/adjustments", web::post().to(adjust))
        .route(
            "/payroll/adjustments/{id}",
            web::delete().to(remove_adjustment),
        )
        .route("/payroll/loans", web::get().to(loans))
        .route("/payroll/loans", web::post().to(add_loan))
        .route("/payroll/loans/{id}/{action}", web::post().to(set_loan))
        .route("/payroll/rates", web::get().to(rates))
        .route("/payroll/rates", web::put().to(set_rates))
        .route("/hr/employees/{id}/overtime", web::put().to(overtime))
        .route("/my/payslips", web::get().to(mine))
        .route("/my/employee", web::get().to(my_employee))
        .route("/payroll/year-end", web::get().to(year_end))
        .route("/payroll/year-end/alphalist.csv", web::get().to(alphalist))
        .route("/payroll/year-end/{employee}", web::get().to(certificate))
        .route("/payslips/{id}", web::get().to(payslip));
}
