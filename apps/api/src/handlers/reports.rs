use actix_web::{HttpResponse, web};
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
    let Some(year) = setup::current_school_year(&app.db).await? else {
        return Ok(HttpResponse::Ok().json(json!({ "school_year": null })));
    };
    let mut runs = payroll::runs(&app.db).await?;
    runs.truncate(6);
    Ok(HttpResponse::Ok().json(json!({
        "school_year": year.name,
        "enrollment": repo::enrollment(&app.db, year.id).await?,
        "receivables": repo::receivables(&app.db, year.id).await?,
        "months": repo::months(&app.db, today()).await?,
        "payroll": runs,
        "tickets": repo::open_tickets(&app.db).await?,
    })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/reports/enrollment", web::get().to(enrollment))
        .route("/reports/collections", web::get().to(collections))
        .route("/reports/tickets", web::get().to(ticket_summary))
        .route("/dashboard", web::get().to(dashboard));
}
