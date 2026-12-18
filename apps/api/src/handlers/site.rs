use actix_multipart::Multipart;
use actix_web::{HttpResponse, web};
use futures_util::try_join;
use serde::Serialize;

use super::{check, settings::read_image};
use crate::{
    App,
    dto::site as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::site::{Entry, Link, Page},
    repositories::site as repo,
    services::site as service,
};

const EDIT: &str = "settings.manage";

#[derive(Serialize)]
struct Front {
    menu: Vec<Link>,
    /// The school's own words on the front page, when published.
    home: Option<Page>,
    news: Vec<Entry>,
    featured: Vec<Entry>,
}

/// What the front page and the bar on every public page need, in one call.
async fn front(app: web::Data<App>) -> Result<HttpResponse> {
    let (menu, home, news, featured) = try_join!(
        repo::menu(&app.db),
        repo::home(&app.db),
        repo::news(&app.db, 3),
        repo::featured(&app.db)
    )?;
    let home = Some(home).filter(|h| h.entry.published && !h.blocks.is_empty());
    Ok(HttpResponse::Ok().json(Front {
        menu,
        home,
        news,
        featured,
    }))
}

async fn news(app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(repo::news(&app.db, 200).await?))
}

async fn public_page(app: web::Data<App>, slug: web::Path<String>) -> Result<HttpResponse> {
    let page = repo::public(&app.db, &slug)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(HttpResponse::Ok().json(page))
}

async fn list(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    Ok(HttpResponse::Ok().json(repo::all(&app.db).await?))
}

async fn get(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    let page = repo::get(&app.db, *id).await?.ok_or(AppError::NotFound)?;
    Ok(HttpResponse::Ok().json(page))
}

async fn create(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewPage>,
) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    check(&body.page)?;
    let (id, slug) = service::create(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::Created().json(serde_json::json!({ "id": id, "slug": slug })))
}

async fn update(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Page>,
) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    check(&body.0)?;
    service::update(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn delete(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    service::delete(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn order(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::Order>,
) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    service::order(&app, &auth.user, &body.ids).await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn image(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require(EDIT)?;
    let bytes = read_image(form, service::IMAGE_MAX_BYTES).await?;
    let url = service::upload_image(&app, bytes).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "url": url })))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/public/site", web::get().to(front))
        .route("/public/news", web::get().to(news))
        .route("/public/pages/{slug}", web::get().to(public_page))
        .route("/site/pages", web::get().to(list))
        .route("/site/pages", web::post().to(create))
        .route("/site/pages/{id}", web::get().to(get))
        .route("/site/pages/{id}", web::put().to(update))
        .route("/site/pages/{id}", web::delete().to(delete))
        .route("/site/order", web::put().to(order))
        .route("/site/images", web::post().to(image));
}
