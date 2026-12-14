use chrono::{Duration, Utc};
use serde::Serialize;

use crate::{
    App,
    dto::{NewUser, UpdateUser},
    error::{AppError, Result},
    models::User,
    repositories::{audit, notifications, users},
    services::{auth, email},
};

const LINK_HOURS: i64 = 48;
const FORGOT_HOURS: i64 = 1;

/// Result of issuing a set-password link. `link` is only filled in when the
/// email could not be sent, so the administrator can hand it over directly.
#[derive(Serialize)]
pub struct Invite {
    pub email_sent: bool,
    pub link: Option<String>,
}

/// Only a Superadmin may touch Superadmin accounts or grant that role,
/// otherwise anyone who manages users could give themselves system control.
fn guard_superadmin(actor: &User, involves_superadmin: bool) -> Result<()> {
    if involves_superadmin && !actor.has_role("superadmin") {
        return Err(AppError::Forbidden(
            "Only a Superadmin can manage Superadmin accounts",
        ));
    }
    Ok(())
}

/// A one-time set-password link. Clears the current password, which also signs the user out.
pub async fn new_link(app: &App, user_id: i64) -> Result<String> {
    let token = hex::encode(rand::random::<[u8; 32]>());
    let mut tx = app.db.begin().await?;
    users::set_password(&mut tx, user_id, None).await?;
    users::replace_password_token(
        &mut tx,
        user_id,
        &auth::token_hash(&token),
        Utc::now() + Duration::hours(LINK_HOURS),
    )
    .await?;
    tx.commit().await?;
    // The token sits after '#', which browsers never send to servers or logs.
    Ok(format!("{}/set-password#{token}", app.config.app_url))
}

/// Emails a set-password link, or returns it when there is no address or sending failed.
async fn issue_link(app: &App, user_id: i64, address: Option<&str>, name: &str) -> Result<Invite> {
    let link = new_link(app, user_id).await?;
    let body = format!(
        "Hello {name},\n\nUse this link to set your password. It works once and expires in {LINK_HOURS} hours.\n\n{link}\n"
    );
    let email_sent = match address {
        Some(to) => email::send(app, to, "Set your password", body).await,
        None => false,
    };
    Ok(Invite {
        email_sent,
        link: (!email_sent).then_some(link),
    })
}

/// Emails a link to whoever owns the account. The current password keeps working
/// until the link is used, so asking for one cannot lock anybody out.
pub async fn forgot_password(app: &App, login: &str) -> Result<()> {
    let login = login.trim();
    let user = if login.contains('@') {
        users::by_email(&app.db, &login.to_lowercase()).await?
    } else {
        users::by_student_number(&app.db, login).await?
    };
    let Some(user) = user.filter(|u| u.active) else {
        return Ok(());
    };
    let hour = std::time::Duration::from_secs(3600);
    app.limiter
        .check("forgot-account", user.id.to_string(), 3, hour)?;

    let token = hex::encode(rand::random::<[u8; 32]>());
    let body = format!(
        "Hello,\n\nSomeone asked to reset the password of {}. Use this link to set a new one. \
         It works once and expires in {FORGOT_HOURS} hour.\n\n{}/set-password#{token}\n\n\
         If you did not ask for this, ignore this email. The current password still works.\n",
        user.full_name, app.config.app_url
    );
    let mut sent = false;
    for to in users::link_addresses(&app.db, user.id).await? {
        sent |= email::send(app, &to, "Reset your password", body.clone()).await;
    }
    // A link that reached nobody must not replace one that did.
    if sent {
        let mut tx = app.db.begin().await?;
        users::replace_password_token(
            &mut tx,
            user.id,
            &auth::token_hash(&token),
            Utc::now() + Duration::hours(FORGOT_HOURS),
        )
        .await?;
        tx.commit().await?;
        audit::insert(&app.db, user.id, "user.forgot_password", &user.full_name).await?;
    }
    Ok(())
}

pub async fn create(app: &App, actor: &User, input: NewUser) -> Result<Invite> {
    guard_superadmin(actor, input.roles.iter().any(|r| r == "superadmin"))?;
    let address = input.email.trim().to_lowercase();
    let name = input.full_name.trim();

    let mut tx = app.db.begin().await?;
    let id = users::insert(&mut tx, Some(&address), name, None, false).await?;
    if users::set_roles(&mut tx, id, &input.roles).await? != input.roles.len() as u64 {
        return Err(AppError::BadRequest("Unknown role".into()));
    }
    tx.commit().await?;

    audit::insert(
        &app.db,
        actor.id,
        "user.create",
        &format!("{address} [{}]", input.roles.join(", ")),
    )
    .await?;
    issue_link(app, id, Some(&address), name).await
}

/// Returns a new set-password link when the email changed: the old address may
/// have been someone else's, so the password and sessions from before end.
pub async fn update(app: &App, actor: &User, id: i64, input: UpdateUser) -> Result<Option<Invite>> {
    let target = users::by_id(&app.db, id).await?.ok_or(AppError::NotFound)?;
    guard_superadmin(
        actor,
        target.has_role("superadmin") || input.roles.iter().any(|r| r == "superadmin"),
    )?;

    let mut wanted = input.roles.clone();
    let mut current = target.roles.clone();
    wanted.sort();
    wanted.dedup();
    current.sort();
    let roles_changed = wanted != current;
    if actor.id == id && (roles_changed || !input.active) {
        return Err(AppError::Forbidden(
            "You cannot change your own roles or deactivate yourself",
        ));
    }

    let address = input.email.as_deref().map(|e| e.trim().to_lowercase());
    let address = address.filter(|e| target.email.as_deref() != Some(e.as_str()));
    if let Some(new) = &address {
        if actor.id == id {
            return Err(AppError::Forbidden(
                "Another administrator has to change your email",
            ));
        }
        if users::by_email(&app.db, new).await?.is_some() {
            return Err(AppError::BadRequest(
                "Another account already uses that email".into(),
            ));
        }
    }

    let mut tx = app.db.begin().await?;
    users::update(&mut tx, id, input.full_name.trim(), input.active).await?;
    if let Some(new) = &address {
        users::move_email(&mut tx, id, target.email.as_deref(), new).await?;
    }
    if roles_changed && users::set_roles(&mut tx, id, &wanted).await? != wanted.len() as u64 {
        return Err(AppError::BadRequest("Unknown role".into()));
    }
    tx.commit().await?;

    let moved = address.as_ref().map_or(String::new(), |new| {
        let old = target.email.as_deref().unwrap_or("none");
        format!(", email {old} to {new}")
    });
    let status = if input.active {
        "active"
    } else {
        "deactivated"
    };
    audit::insert(
        &app.db,
        actor.id,
        "user.update",
        &format!(
            "{} {status} [{}]{moved}",
            target.full_name,
            wanted.join(", ")
        ),
    )
    .await?;
    if roles_changed {
        notifications::insert(
            &app.db,
            id,
            "Your access was updated",
            "An administrator changed your roles.",
        )
        .await?;
    }
    match &address {
        Some(new) => Ok(Some(
            issue_link(app, id, Some(new), input.full_name.trim()).await?,
        )),
        None => Ok(None),
    }
}

pub async fn reset_password(app: &App, actor: &User, id: i64) -> Result<Invite> {
    let target = users::by_id(&app.db, id).await?.ok_or(AppError::NotFound)?;
    guard_superadmin(actor, target.has_role("superadmin"))?;
    if actor.id == id {
        return Err(AppError::Forbidden(
            "Another administrator has to reset your password",
        ));
    }
    audit::insert(&app.db, actor.id, "user.reset_password", &target.full_name).await?;
    issue_link(app, id, target.email.as_deref(), &target.full_name).await
}

/// Creates the first Superadmin from the environment, and in development one
/// passwordless demo account per role for the role switcher.
pub async fn bootstrap(app: &App) -> Result<()> {
    if let Some((address, password)) = &app.config.seed_superadmin
        && !users::superadmin_exists(&app.db).await?
    {
        if !(10..=72).contains(&password.len()) {
            return Err(AppError::BadRequest(
                "SEED_SUPERADMIN_PASSWORD must be 10 to 72 characters".into(),
            ));
        }
        let hash = auth::hash_password(password.clone()).await?;
        let mut tx = app.db.begin().await?;
        let id = users::insert(
            &mut tx,
            Some(&address.trim().to_lowercase()),
            "System Administrator",
            Some(&hash),
            false,
        )
        .await?;
        users::set_roles(&mut tx, id, &["superadmin".into()]).await?;
        tx.commit().await?;
        log::info!("created the first Superadmin account");
    }
    if app.config.development {
        for role in users::roles(&app.db).await? {
            if users::demo_by_role(&app.db, &role.key).await?.is_none() {
                let address = format!("demo.{}@example.test", role.key);
                if users::by_email(&app.db, &address).await?.is_some() {
                    continue;
                }
                let mut tx = app.db.begin().await?;
                let id = users::insert(
                    &mut tx,
                    Some(&address),
                    &format!("Demo {}", role.name),
                    None,
                    true,
                )
                .await?;
                users::set_roles(&mut tx, id, &[role.key]).await?;
                tx.commit().await?;
            }
        }
    }
    Ok(())
}
