use serde_json::{Value, json};

use crate::{
    App,
    dto::tickets as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::tickets::Ticket,
    repositories::{audit, notifications, tickets as repo},
    services::storage,
};

const DEPARTMENTS: [&str; 2] = ["maintenance", "it"];
const PRIORITIES: [&str; 4] = ["low", "normal", "high", "urgent"];

pub fn categories(department: &str) -> &'static [&'static str] {
    match department {
        "maintenance" => &[
            "Electrical",
            "Plumbing",
            "Air conditioning",
            "Furniture and carpentry",
            "Cleaning",
            "Grounds and building",
            "Other",
        ],
        "it" => &[
            "Computer",
            "Internet",
            "Printer",
            "Projector and sound",
            "Account and sign-in",
            "Software",
            "Other",
        ],
        _ => &[],
    }
}

fn bad(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

pub fn reference(id: i64) -> String {
    format!("TKT-{id:05}")
}

/// Whether the user works the queue of this department.
pub fn handles(auth: &Auth, department: &str) -> bool {
    auth.can(&format!("tickets.{department}"))
}

/// The departments the user handles, or only the one asked for.
pub fn departments(auth: &Auth, only: &str) -> Vec<String> {
    DEPARTMENTS
        .iter()
        .filter(|d| handles(auth, d) && (only.is_empty() || only == **d))
        .map(|d| d.to_string())
        .collect()
}

pub async fn file_ticket(
    app: &App,
    auth: &Auth,
    t: dto::NewTicket,
    photo: Option<Vec<u8>>,
) -> Result<i64> {
    if !DEPARTMENTS.contains(&t.department.as_str()) {
        return Err(bad("Choose Maintenance or IT"));
    }
    if !categories(&t.department).contains(&t.category.as_str()) {
        return Err(bad("Choose a category"));
    }
    if !PRIORITIES.contains(&t.priority.as_str()) {
        return Err(bad("Choose a priority"));
    }
    let file = match photo {
        Some(bytes) => Some(storage::put(app, bytes, &["image/jpeg", "image/png"]).await?),
        None => None,
    };
    let id = repo::insert(&app.db, &t, file, auth.user.id).await?;
    let title = format!("New ticket {}", reference(id));
    let text = format!(
        "{} at {}, {} priority",
        t.category,
        t.location.trim(),
        t.priority
    );
    record(app, auth, "tickets.file", id, &text).await?;
    for s in repo::staff(&app.db, &t.department).await? {
        if s.id != auth.user.id {
            notifications::insert(&app.db, s.id, &title, &text).await?;
        }
    }
    Ok(id)
}

/// The ticket, for whoever filed it and the department that handles it.
pub async fn ticket(app: &App, auth: &Auth, id: i64) -> Result<Ticket> {
    repo::ticket(&app.db, id)
        .await?
        .filter(|t| t.filed_by_id == auth.user.id || handles(auth, &t.department))
        .ok_or(AppError::NotFound)
}

pub async fn view(app: &App, auth: &Auth, id: i64) -> Result<Value> {
    let t = ticket(app, auth, id).await?;
    let handles = handles(auth, &t.department);
    let staff = if handles {
        repo::staff(&app.db, &t.department).await?
    } else {
        Vec::new()
    };
    Ok(json!({
        "comments": repo::comments(&app.db, id).await?,
        "handles": handles,
        "staff": staff,
        "ticket": t,
    }))
}

async fn record(app: &App, auth: &Auth, action: &str, id: i64, what: &str) -> Result<()> {
    let detail = format!("{}: {what}", reference(id));
    audit::insert(&app.db, auth.user.id, action, &detail).await?;
    Ok(())
}

/// Tells whoever filed the ticket and whoever works on it, except the one who acted.
async fn tell(app: &App, auth: &Auth, t: &Ticket, text: &str) -> Result<()> {
    let mut to = vec![t.filed_by_id];
    to.extend(t.assigned_to_id);
    to.dedup();
    for user in to.into_iter().filter(|u| *u != auth.user.id) {
        notifications::insert(&app.db, user, &format!("Ticket {}", reference(t.id)), text).await?;
    }
    Ok(())
}

pub async fn assign(app: &App, auth: &Auth, id: i64, a: dto::Assign) -> Result<()> {
    let t = ticket(app, auth, id).await?;
    if !handles(auth, &t.department) {
        return Err(AppError::Forbidden(
            "Only the department can assign this ticket",
        ));
    }
    if !PRIORITIES.contains(&a.priority.as_str()) {
        return Err(bad("Choose a priority"));
    }
    let staff = repo::staff(&app.db, &t.department).await?;
    let person = staff
        .iter()
        .find(|s| s.id == a.user_id)
        .ok_or_else(|| bad("Choose someone from the department"))?;
    let mut tx = app.db.begin().await?;
    let status = repo::lock(&mut tx, id).await?.ok_or(AppError::NotFound)?;
    if ["resolved", "closed"].contains(&status.as_str()) {
        return Err(bad("This ticket is already resolved"));
    }
    repo::assign(&mut tx, id, &a).await?;
    let event = format!("Assigned to {}, {} priority", person.full_name, a.priority);
    repo::comment(&mut tx, id, auth.user.id, &event, "").await?;
    tx.commit().await?;
    record(app, auth, "tickets.assign", id, &event).await?;
    tell(app, auth, &ticket(app, auth, id).await?, &event).await
}

/// Moves a ticket along. The department works it from assigned to closed. Whoever
/// filed it can withdraw it while open, and close it or send it back once resolved.
pub async fn step(app: &App, auth: &Auth, id: i64, s: dto::Step) -> Result<()> {
    let t = ticket(app, auth, id).await?;
    let note = s.note.trim();
    let mut tx = app.db.begin().await?;
    let from = repo::lock(&mut tx, id).await?.ok_or(AppError::NotFound)?;
    let handles = handles(auth, &t.department);
    let filed = t.filed_by_id == auth.user.id;
    let (allowed, event) = match (from.as_str(), s.status.as_str()) {
        ("assigned", "in_progress") => (handles, "Started work"),
        ("in_progress", "resolved") => (handles, "Resolved"),
        ("resolved", "in_progress") => (handles || filed, "Reopened"),
        ("resolved", "closed") => (handles || filed, "Closed"),
        ("open", "closed") => (handles || filed, "Closed without work"),
        ("assigned" | "in_progress", "closed") => (handles, "Closed without work"),
        _ => {
            return Err(AppError::Conflict(
                "This ticket has changed. Reload the page.",
            ));
        }
    };
    if !allowed {
        return Err(AppError::Forbidden("Only the department can do this"));
    }
    if ["Reopened", "Closed without work"].contains(&event) && note.is_empty() {
        return Err(bad("Say why in the note"));
    }
    repo::set_status(&mut tx, id, &s.status).await?;
    repo::comment(&mut tx, id, auth.user.id, event, note).await?;
    tx.commit().await?;
    let text = if note.is_empty() {
        event.to_string()
    } else {
        format!("{event}: {note}")
    };
    record(app, auth, "tickets.step", id, &text).await?;
    tell(app, auth, &t, &text).await
}

pub async fn comment(app: &App, auth: &Auth, id: i64, c: dto::Comment) -> Result<()> {
    let body = c.body.trim();
    if body.is_empty() {
        return Err(bad("Write a comment"));
    }
    let t = ticket(app, auth, id).await?;
    if t.status == "closed" {
        return Err(bad("This ticket is closed. File a new one."));
    }
    let mut db = app.db.acquire().await?;
    repo::comment(&mut db, id, auth.user.id, "", body).await?;
    drop(db);
    record(app, auth, "tickets.comment", id, "Commented").await?;
    tell(app, auth, &t, &format!("{}: {body}", auth.user.full_name)).await
}
