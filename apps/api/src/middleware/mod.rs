use actix_web::{
    Error, FromRequest, HttpRequest,
    body::{BoxBody, EitherBody, MessageBody},
    dev::{Payload, ServiceRequest, ServiceResponse},
    middleware::Next,
    web,
};
use futures_util::future::LocalBoxFuture;

use crate::{
    App,
    error::{AppError, Result},
    models::User,
    repositories::settings,
    services::auth,
};

pub const COOKIE: &str = "session";

/// Reachable during maintenance so the page can render and a Superadmin can sign in.
const OPEN_DURING_MAINTENANCE: [&str; 4] = [
    "/api/public/settings",
    "/api/auth/login",
    "/api/auth/logout",
    "/api/dev/login-as",
];

/// The signed-in user. Taking this as a handler argument requires a session.
pub struct Auth {
    pub user: User,
    pub permissions: Vec<String>,
}

impl Auth {
    pub fn can(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }

    pub fn require(&self, permission: &str) -> Result<()> {
        if self.can(permission) {
            Ok(())
        } else {
            Err(AppError::Forbidden("You do not have access to this"))
        }
    }
}

async fn load(req: &HttpRequest) -> Result<Auth> {
    let app = req
        .app_data::<web::Data<App>>()
        .ok_or_else(|| AppError::Internal("no app state".into()))?;
    let cookie = req
        .cookie(COOKIE)
        .ok_or(AppError::Unauthorized("Sign in to continue"))?;
    let me = auth::session_user(app, cookie.value()).await?;
    Ok(Auth {
        user: me.user,
        permissions: me.permissions,
    })
}

impl FromRequest for Auth {
    type Error = AppError;
    type Future = LocalBoxFuture<'static, Result<Self>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let req = req.clone();
        Box::pin(async move { load(&req).await })
    }
}

/// While maintenance mode is on, every API call except from a Superadmin gets 503.
pub async fn maintenance(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> std::result::Result<ServiceResponse<EitherBody<impl MessageBody, BoxBody>>, Error> {
    let app = req
        .app_data::<web::Data<App>>()
        .ok_or_else(|| AppError::Internal("no app state".into()))?;
    // Restoring a backup locks every table, so nothing else waits on them meanwhile.
    let restoring = app.restoring.lock().expect("restoring lock").is_some();
    if restoring && req.path() != "/api/public/settings" {
        return Ok(req
            .error_response(AppError::Maintenance)
            .map_into_right_body());
    }
    if !OPEN_DURING_MAINTENANCE.contains(&req.path()) {
        if settings::get(&app.db)
            .await
            .map_err(AppError::from)?
            .maintenance_on
        {
            let superadmin = load(req.request())
                .await
                .is_ok_and(|a| a.user.has_role("superadmin"));
            if !superadmin {
                return Ok(req
                    .error_response(AppError::Maintenance)
                    .map_into_right_body());
            }
        }
    }
    Ok(next.call(req).await?.map_into_left_body())
}
