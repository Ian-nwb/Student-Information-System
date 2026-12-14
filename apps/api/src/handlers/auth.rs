use std::time::Duration;

use actix_web::{HttpRequest, HttpResponse, web};

use super::{check, session_cookie};
use crate::{
    App, dto,
    error::{AppError, Result},
    middleware::Auth,
    services::{
        auth::{self, Me},
        email, limiter, users,
    },
};

pub async fn login(
    req: HttpRequest,
    app: web::Data<App>,
    body: web::Json<dto::Login>,
) -> Result<HttpResponse> {
    app.limiter
        .check("login", limiter::client(&req), 20, Duration::from_secs(600))?;
    check(&body.0)?;
    let user = auth::login(&app, body.0, &limiter::client(&req)).await?;
    let token = auth::sign(&app, &user)?;
    Ok(HttpResponse::NoContent()
        .cookie(session_cookie(&app, token))
        .finish())
}

pub async fn login_as(app: web::Data<App>, body: web::Json<dto::LoginAs>) -> Result<HttpResponse> {
    let user = auth::demo_user(&app, &body.role).await?;
    let token = auth::sign(&app, &user)?;
    Ok(HttpResponse::NoContent()
        .cookie(session_cookie(&app, token))
        .finish())
}

pub async fn logout(app: web::Data<App>) -> HttpResponse {
    let mut cookie = session_cookie(&app, String::new());
    cookie.make_removal();
    HttpResponse::NoContent().cookie(cookie).finish()
}

pub async fn set_password(
    app: web::Data<App>,
    body: web::Json<dto::SetPassword>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    auth::set_password(&app, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// Always answers the same, and right away, so it cannot be used to find out who has an account.
pub async fn forgot_password(
    req: HttpRequest,
    app: web::Data<App>,
    body: web::Json<dto::ForgotPassword>,
) -> Result<HttpResponse> {
    app.limiter.check(
        "forgot",
        limiter::client(&req),
        10,
        Duration::from_secs(3600),
    )?;
    check(&body.0)?;
    if !email::enabled(&app) {
        return Err(AppError::BadRequest(
            "Email is not set up here. Ask the school to reset your password.".into(),
        ));
    }
    actix_web::rt::spawn(async move {
        if let Err(e) = users::forgot_password(&app, &body.login).await {
            log::warn!("password link not sent: {e:?}");
        }
    });
    Ok(HttpResponse::NoContent().finish())
}

pub async fn change_password(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::ChangePassword>,
) -> Result<HttpResponse> {
    app.limiter.check(
        "change-password",
        auth.user.id.to_string(),
        10,
        Duration::from_secs(900),
    )?;
    check(&body.0)?;
    let user = auth::change_password(&app, &auth.user, body.0).await?;
    let token = auth::sign(&app, &user)?;
    Ok(HttpResponse::NoContent()
        .cookie(session_cookie(&app, token))
        .finish())
}

pub async fn me(auth: Auth) -> web::Json<Me> {
    web::Json(Me {
        user: auth.user,
        permissions: auth.permissions,
    })
}
