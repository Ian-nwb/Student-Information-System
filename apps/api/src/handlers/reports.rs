use actix_web::{HttpResponse, web};
use futures_util::try_join;
use serde_json::json;

use crate::{
    App,
    dto::reports as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::{payroll, reports as repo, setup},
    services::{billing::today, tickets},
};

/// At most a year at a time.
fn check_range(r: &dto::Range) -> Result<()> {
    if r.to < r.from || (r.to - r.from).num_days() > 366 {
        return Err(AppError::BadRequest(
            "Choose a period of up to one year".into(),
        ));
    }
    Ok(())
}

pub async fn enrollment(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Enrollment>,
) -> Result<HttpResponse> {
    auth.require("enrollment.view")?;
    Ok(HttpResponse::Ok().json(repo::enrollment(&app.db, q.school_year_id).await?))
}

pub async fn collections(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Range>,
) -> Result<HttpResponse> {
    auth.require("billing.view")?;
    check_range(&q)?;
    Ok(HttpResponse::Ok().json(repo::collections(&app.db, q.from, q.to).await?))
}

pub async fn ticket_summary(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::Range>,
) -> Result<HttpResponse> {
    let departments = tickets::departments(&auth, "");
    if departments.is_empty() {
        return Err(AppError::Forbidden("You do not have access to this"));
    }
    check_range(&q)?;
    Ok(HttpResponse::Ok().json(repo::tickets(&app.db, &departments, q.from, q.to).await?))
}

/// The Owner's view of the current school year.
pub async fn dashboard(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("dashboard.view")?;
    let (year, mut runs, months, tickets) = try_join!(
        setup::current_school_year(&app.db),
        payroll::runs(&app.db),
        repo::months(&app.db, today()),
        repo::open_tickets(&app.db),
    )?;
    let Some(year) = year else {
        return Ok(HttpResponse::Ok().json(json!({ "school_year": null })));
    };
    let (enrollment, receivables) = try_join!(
        repo::enrollment(&app.db, year.id),
        repo::receivables(&app.db, year.id)
    )?;
    runs.truncate(6);
    Ok(HttpResponse::Ok().json(json!({
        "school_year": year.name,
        "enrollment": enrollment,
        "receivables": receivables,
        "months": months,
        "payroll": runs,
        "tickets": tickets,
    })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/reports/enrollment", web::get().to(enrollment))
        .route("/reports/collections", web::get().to(collections))
        .route("/reports/tickets", web::get().to(ticket_summary))
        .route("/dashboard", web::get().to(dashboard));
}
