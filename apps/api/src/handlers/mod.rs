use actix_web::{
    HttpRequest, HttpResponse,
    cookie::{Cookie, SameSite, time::Duration},
    web,
};
use validator::Validate;

use crate::{
    App,
    error::{AppError, Result},
    middleware::COOKIE,
};

mod academics;
mod auth;
mod backup;
mod billing;
mod checklist;
mod documents;
mod enrollment;
mod evaluation;
mod hr;
mod leave;
mod library;
mod lms;
mod notifications;
pub mod payroll;
mod prior;
mod reports;
mod settings;
mod setup;
mod site;
mod tickets;
mod users;

fn check(input: &impl Validate) -> Result<()> {
    input.validate().map_err(|errors| {
        let message = errors
            .field_errors()
            .values()
            .flat_map(|v| v.iter())
            .filter_map(|e| e.message.as_deref())
            .collect::<Vec<_>>()
            .join(". ");
        AppError::BadRequest(message)
    })
}

fn session_cookie(app: &App, value: String) -> Cookie<'static> {
    Cookie::build(COOKIE, value)
        .path("/")
        .http_only(true)
        .secure(!app.config.development)
        .same_site(SameSite::Strict)
        .max_age(Duration::hours(crate::services::auth::SESSION_HOURS))
        .finish()
}

pub fn configure(cfg: &mut web::ServiceConfig, development: bool) {
    cfg.app_data(
        web::JsonConfig::default().error_handler(|_, _: &HttpRequest| {
            AppError::BadRequest("The request could not be read".into()).into()
        }),
    );
    cfg.route("/public/settings", web::get().to(settings::public))
        .route("/public/privacy", web::get().to(settings::privacy))
        .route("/public/images/{id}", web::get().to(settings::image))
        .route("/auth/login", web::post().to(auth::login))
        .route("/auth/logout", web::post().to(auth::logout))
        .route("/auth/set-password", web::post().to(auth::set_password))
        .route(
            "/auth/forgot-password",
            web::post().to(auth::forgot_password),
        )
        .route(
            "/auth/change-password",
            web::post().to(auth::change_password),
        )
        .route("/auth/me", web::get().to(auth::me))
        .route("/roles", web::get().to(users::roles))
        .route("/users", web::get().to(users::list))
        .route("/users", web::post().to(users::create))
        .route("/users/{id}", web::put().to(users::update))
        .route(
            "/users/{id}/reset-password",
            web::post().to(users::reset_password),
        )
        .route("/audit-logs", web::get().to(users::audit_log))
        .route("/settings/branding", web::put().to(settings::branding))
        .route("/settings/status", web::get().to(settings::status))
        .route("/settings/logo", web::post().to(settings::logo))
        .route("/settings/records", web::get().to(settings::records))
        .route("/settings/records", web::put().to(settings::set_records))
        .route("/settings/privacy", web::put().to(settings::set_privacy))
        .route(
            "/settings/registrar-schedules",
            web::put().to(settings::set_registrar_schedules),
        )
        .route("/settings/cover", web::post().to(settings::cover))
        .route("/settings/cover", web::delete().to(settings::remove_cover))
        .route(
            "/settings/cover/order",
            web::put().to(settings::order_covers),
        )
        .route(
            "/settings/maintenance",
            web::put().to(settings::maintenance),
        )
        .route("/notifications", web::get().to(notifications::list))
        .route("/notifications/read", web::post().to(notifications::read));
    setup::configure(cfg);
    site::configure(cfg);
    backup::configure(cfg);
    enrollment::configure(cfg);
    billing::configure(cfg);
    documents::configure(cfg);
    hr::configure(cfg);
    leave::configure(cfg);
    payroll::configure(cfg);
    academics::configure(cfg);
    checklist::configure(cfg);
    prior::configure(cfg);
    lms::configure(cfg);
    library::configure(cfg);
    evaluation::configure(cfg);
    tickets::configure(cfg);
    reports::configure(cfg);
    // The auth bypass does not exist at all outside development.
    if development {
        cfg.route("/dev/login-as", web::post().to(auth::login_as));
    }
    cfg.default_service(web::to(|| async {
        HttpResponse::NotFound().json(serde_json::json!({ "error": "Not found" }))
    }));
}
