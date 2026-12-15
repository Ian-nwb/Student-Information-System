use serde_json::json;

use crate::{
    App,
    dto::lms as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{academics::Class, lms::Post},
    repositories::settings,
    repositories::{academics, audit, lms as repo},
    services::{email, storage},
};

const MANAGE: &str = "lms.manage";

fn bad(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

/// The class, if the user may open it, and whether they may post in it.
async fn access(app: &App, auth: &Auth, offering_id: i64) -> Result<(Class, bool)> {
    let class = academics::class(&app.db, offering_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let posts = auth.can(MANAGE) || class.teacher_id == Some(auth.user.id);
    if !posts && !repo::is_student_of(&app.db, auth.user.id, offering_id).await? {
        return Err(AppError::NotFound);
    }
    Ok((class, posts))
}

pub async fn class(app: &App, auth: &Auth, offering_id: i64) -> Result<serde_json::Value> {
    let (c, can_post) = access(app, auth, offering_id).await?;
    Ok(json!({
        "offering_id": c.offering_id, "subject_name": c.subject_name, "subject_code": c.subject_code,
        "section": c.section, "grade_level": c.grade_level, "teacher": c.teacher, "school_year": c.school_year,
        "can_post": can_post,
        "posts": repo::posts(&app.db, Some(offering_id)).await?,
    }))
}

fn check_link(p: &dto::Post) -> Result<()> {
    let link = p.link.trim();
    if !link.is_empty() && !link.starts_with("https://") && !link.starts_with("http://") {
        return Err(bad("The link must start with https://"));
    }
    Ok(())
}

/// An announcement waiting to be emailed: post id, subject, text and addresses.
pub struct Mailing {
    pub post_id: i64,
    pub subject: String,
    pub body: String,
    pub to: Vec<String>,
}

/// Posts to a class, or to the whole school without one. A school announcement can also be
/// emailed; the emails are returned to be sent after the response.
pub async fn create(
    app: &App,
    auth: &Auth,
    offering_id: Option<i64>,
    p: dto::Post,
    file: Option<Vec<u8>>,
    file_name: &str,
    mail: dto::Email,
) -> Result<Option<Mailing>> {
    check_link(&p)?;
    if !mail.to.is_empty() {
        if offering_id.is_some() {
            return Err(bad("Class posts are not emailed"));
        }
        if mail.to.iter().any(|g| !repo::GROUPS.contains(&g.as_str())) {
            return Err(bad("Choose families, students or staff"));
        }
        if !email::enabled(app) && !cfg!(test) {
            return Err(bad(
                "Email is not set up. Ask IT to fill in the email settings first.",
            ));
        }
    }
    let class = match offering_id {
        Some(id) => {
            let (class, can_post) = access(app, auth, id).await?;
            if !can_post {
                return Err(AppError::Forbidden(
                    "Only the teacher can post in this class",
                ));
            }
            Some(class)
        }
        None => {
            auth.require(MANAGE)?;
            None
        }
    };
    let file = match file {
        Some(bytes) => Some((
            storage::put(app, bytes, &storage::MATERIALS).await?,
            storage::clean_name(file_name),
        )),
        None => None,
    };
    let stored = file.as_ref().map(|(id, name)| (*id, name.as_str()));
    let id = repo::insert(&app.db, offering_id, auth.user.id, &p, stored).await?;
    let title = class.map_or("School announcement".into(), |c| c.subject_name);
    repo::notify(&app.db, offering_id, auth.user.id, &title, p.title.trim()).await?;
    if offering_id.is_some() {
        return Ok(None);
    }
    audit::insert(&app.db, auth.user.id, "announcement.post", p.title.trim()).await?;
    if mail.to.is_empty() {
        return Ok(None);
    }
    let to = repo::email_addresses(&app.db, &mail.to, &mail.grades).await?;
    repo::email_planned(&app.db, id, &mail.to, &mail.grades, to.len()).await?;
    let who = format!("{}, {} addresses", p.title.trim(), to.len());
    audit::insert(&app.db, auth.user.id, "announcement.email", &who).await?;
    let school = settings::get(&app.db).await?.school_name;
    let mut body = p.body.trim().to_owned();
    if !p.link.trim().is_empty() {
        body = format!("{body}\n\n{}", p.link.trim());
    }
    if stored.is_some() {
        body.push_str("\n\nA file is attached to the announcement in the portal.");
    }
    let body = format!(
        "{}\n\nSee all school announcements:\n{}/announcements\n\n{school}\n",
        body.trim_start(),
        app.config.app_url
    );
    Ok(Some(Mailing {
        post_id: id,
        subject: p.title.trim().to_owned(),
        body,
        to,
    }))
}

/// Sends the emails one by one and keeps count on the announcement.
pub async fn send(app: &App, m: Mailing) {
    let total = m.to.len();
    let mut sent = 0;
    for (i, to) in m.to.iter().enumerate() {
        if email::send(app, to, &m.subject, m.body.clone()).await {
            sent += 1;
        }
        let done = i + 1 == total;
        if (done || (i + 1) % 20 == 0)
            && let Err(e) = repo::email_progress(&app.db, m.post_id, sent, done).await
        {
            log::warn!("announcement email count not saved: {e}");
        }
    }
}

/// The post, if the user may change it.
async fn editable(app: &App, auth: &Auth, id: i64) -> Result<Post> {
    let post = repo::post(&app.db, id).await?.ok_or(AppError::NotFound)?;
    let allowed = match post.offering_id {
        Some(class) => access(app, auth, class).await?.1,
        None => auth.can(MANAGE),
    };
    if !allowed {
        return Err(AppError::Forbidden("You cannot change this post"));
    }
    Ok(post)
}

pub async fn update(app: &App, auth: &Auth, id: i64, p: dto::Post) -> Result<()> {
    check_link(&p)?;
    editable(app, auth, id).await?;
    repo::update(&app.db, id, &p).await?;
    audit::insert(&app.db, auth.user.id, "lms.edit", p.title.trim()).await?;
    Ok(())
}

pub async fn delete(app: &App, auth: &Auth, id: i64) -> Result<()> {
    let post = editable(app, auth, id).await?;
    repo::delete(&app.db, id).await?;
    storage::discard(app, post.file_id).await;
    audit::insert(&app.db, auth.user.id, "lms.delete", &post.title).await?;
    Ok(())
}

pub async fn file(app: &App, auth: &Auth, id: i64) -> Result<(storage::File, String)> {
    let post = repo::post(&app.db, id).await?.ok_or(AppError::NotFound)?;
    if let Some(class) = post.offering_id {
        access(app, auth, class).await?;
    }
    let file = storage::get(app, post.file_id.ok_or(AppError::NotFound)?).await?;
    Ok((file, post.file_name))
}
