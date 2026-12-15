use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};

use super::{billing::file_response, check};
use crate::{
    App,
    dto::lms as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::lms as repo,
    services::{lms as service, storage},
};

pub async fn classes(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    let all = auth.can("lms.manage");
    Ok(HttpResponse::Ok().json(repo::classes(&app.db, auth.user.id, all).await?))
}

pub async fn class(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::class(&app, &auth, *id).await?))
}

async fn create(
    auth: Auth,
    app: web::Data<App>,
    offering: Option<i64>,
    form: Multipart,
) -> Result<HttpResponse> {
    let (mut fields, file) = storage::read_form(form).await?;
    let mut take = |name: &str| fields.remove(name).unwrap_or_default();
    let post = dto::Post {
        title: take("title"),
        body: take("body"),
        link: take("link"),
    };
    let file_name = take("file_name");
    let list = |text: String| -> Vec<String> {
        let mut items: Vec<String> = text
            .split(',')
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect();
        items.sort();
        items.dedup();
        items
    };
    let grades = list(take("email_grades"))
        .iter()
        .map(|g| {
            g.parse()
                .map_err(|_| AppError::BadRequest("Choose grade levels from the list".into()))
        })
        .collect::<Result<_>>()?;
    let mail = dto::Email {
        to: list(take("email_to")),
        grades,
    };
    check(&post)?;
    let file = file.filter(|f| !f.is_empty());
    if let Some(mailing) =
        service::create(&app, &auth, offering, post, file, &file_name, mail).await?
    {
        // On its own task so the emails keep going after the response.
        tokio::spawn(async move { service::send(&app, mailing).await });
    }
    Ok(HttpResponse::Created().finish())
}

pub async fn post_to_class(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    form: Multipart,
) -> Result<HttpResponse> {
    create(auth, app, Some(*id), form).await
}

/// School announcements are for everyone who can sign in.
pub async fn announcements(_auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(repo::posts(&app.db, None).await?))
}

pub async fn announce(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require("lms.manage")?;
    create(auth, app, None, form).await
}

pub async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Post>,
) -> Result<HttpResponse> {
    check(&body.0)?;
    service::update(&app, &auth, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn delete(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    service::delete(&app, &auth, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn file(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    let (file, name) = service::file(&app, &auth, *id).await?;
    Ok(file_response(file.named(name)))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/lms/classes", web::get().to(classes))
        .route("/lms/classes/{id}", web::get().to(class))
        .route("/lms/classes/{id}/posts", web::post().to(post_to_class))
        .route("/announcements", web::get().to(announcements))
        .route("/announcements", web::post().to(announce))
        .route("/lms/posts/{id}", web::put().to(update))
        .route("/lms/posts/{id}", web::delete().to(delete))
        .route("/lms/posts/{id}/file", web::get().to(file));
}
