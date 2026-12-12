use crate::{
    App,
    dto::library as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::library::Entry,
    repositories::{audit, leave as leave_repo, library as repo, notifications},
    services::{setup::STRANDS, storage},
};

pub const MANAGE: &str = "library.manage";

fn bad(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

fn check_entry(e: &dto::Entry) -> Result<()> {
    if !STRANDS.contains(&e.strand.as_str()) {
        return Err(bad("Choose a strand"));
    }
    let year = e.school_year.split_once('-').and_then(|(a, b)| {
        (a.len() == 4 && b.len() == 4).then_some((a.parse::<u16>().ok()?, b.parse::<u16>().ok()?))
    });
    if !year.is_some_and(|(a, b)| a >= 1990 && b == a + 1) {
        return Err(bad("Enter the school year like 2026-2027"));
    }
    Ok(())
}

/// Published entries are open to every reader; others only to Admin and whoever submitted them.
pub async fn entry(app: &App, auth: &Auth, id: i64) -> Result<Entry> {
    repo::entry(&app.db, id)
        .await?
        .filter(|e| {
            e.status == "published" || auth.can(MANAGE) || e.submitted_by_id == auth.user.id
        })
        .ok_or(AppError::NotFound)
}

async fn tell_admins(app: &App, auth: &Auth, title: &str) -> Result<()> {
    for to in leave_repo::approver_ids(&app.db, "admin", auth.user.id).await? {
        let text = format!(
            "{} submitted \"{title}\" for the e-library.",
            auth.user.full_name
        );
        notifications::insert(&app.db, to, "Research to review", &text).await?;
    }
    Ok(())
}

pub async fn submit(app: &App, auth: &Auth, e: dto::Entry, file: Option<Vec<u8>>) -> Result<i64> {
    check_entry(&e)?;
    let file = file.ok_or_else(|| bad("Attach the research paper as a PDF"))?;
    let file_id = storage::put(app, file, &["application/pdf"]).await?;
    let id = repo::insert(&app.db, &e, file_id, auth.user.id).await?;
    tell_admins(app, auth, e.title.trim()).await?;
    Ok(id)
}

/// The submitter corrects a returned entry, which sends it for review again.
/// Admin can edit any entry without changing its status.
pub async fn update(
    app: &App,
    auth: &Auth,
    id: i64,
    e: dto::Entry,
    file: Option<Vec<u8>>,
) -> Result<()> {
    check_entry(&e)?;
    let old = entry(app, auth, id).await?;
    let manages = auth.can(MANAGE);
    if !manages && (old.submitted_by_id != auth.user.id || old.status != "returned") {
        return Err(AppError::Forbidden("Only a returned entry can be changed"));
    }
    let to = if manages {
        old.status.as_str()
    } else {
        "submitted"
    };
    let new_file = match file {
        Some(bytes) => Some(storage::put(app, bytes, &["application/pdf"]).await?),
        None => None,
    };
    let saved = repo::update(
        &app.db,
        id,
        &e,
        new_file.unwrap_or(old.file_id),
        &old.status,
        to,
    )
    .await;
    if !matches!(saved, Ok(true)) {
        storage::discard(app, new_file).await;
        saved?;
        return Err(AppError::Conflict(
            "This entry has changed. Reload the page.",
        ));
    }
    if new_file.is_some() {
        storage::discard(app, Some(old.file_id)).await;
    }
    if manages {
        audit::insert(&app.db, auth.user.id, "library.edit", e.title.trim()).await?;
    } else {
        tell_admins(app, auth, e.title.trim()).await?;
    }
    Ok(())
}

pub async fn decide(app: &App, auth: &Auth, id: i64, d: dto::Decision) -> Result<()> {
    let e = entry(app, auth, id).await?;
    let allowed = match d.status.as_str() {
        "published" => ["submitted", "unpublished"].contains(&e.status.as_str()),
        "returned" => e.status == "submitted",
        "unpublished" => e.status == "published",
        _ => false,
    };
    if !allowed {
        return Err(bad("This entry cannot move to that status"));
    }
    let reason = d.reason.trim();
    if d.status != "published" && reason.is_empty() {
        return Err(bad("Give the reason, which the submitter sees"));
    }
    if !repo::decide(&app.db, id, &e.status, &d.status, reason, auth.user.id).await? {
        return Err(AppError::Conflict(
            "This entry has changed. Reload the page.",
        ));
    }
    let (title, text) = match d.status.as_str() {
        "published" => (
            "Research published",
            format!("\"{}\" is now in the e-library.", e.title),
        ),
        "returned" => (
            "Research returned",
            format!("\"{}\" was returned: {reason}", e.title),
        ),
        _ => (
            "Research unpublished",
            format!("\"{}\" was taken out of the e-library: {reason}", e.title),
        ),
    };
    notifications::insert(&app.db, e.submitted_by_id, title, &text).await?;
    audit::insert(
        &app.db,
        auth.user.id,
        &format!("library.{}", d.status),
        &e.title,
    )
    .await?;
    Ok(())
}

pub async fn delete(app: &App, auth: &Auth, id: i64) -> Result<()> {
    let e = entry(app, auth, id).await?;
    repo::delete(&app.db, id).await?;
    storage::discard(app, Some(e.file_id)).await;
    audit::insert(&app.db, auth.user.id, "library.delete", &e.title).await?;
    Ok(())
}
