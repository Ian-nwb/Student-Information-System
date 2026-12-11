use actix_web::{HttpResponse, web};

use crate::{App, error::Result, middleware::Auth, repositories::notifications};

pub async fn list(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(notifications::recent(&app.db, auth.user.id).await?))
}

pub async fn read(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    notifications::mark_all_read(&app.db, auth.user.id).await?;
    Ok(HttpResponse::NoContent().finish())
}
