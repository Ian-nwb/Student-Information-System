use chrono::{Duration, Utc};
use futures_util::try_join;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    App, dto,
    error::{AppError, Result},
    models::User,
    repositories::{audit, notifications, settings, users},
    services::email,
};

pub const SESSION_HOURS: i64 = 12;

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: i64,
    ver: i32,
    exp: i64,
}

#[derive(Serialize)]
pub struct Me {
    #[serde(flatten)]
    pub user: User,
    pub permissions: Vec<String>,
}

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::Internal(e.to_string())
}

pub fn sign(app: &App, user: &User) -> Result<String> {
    let claims = Claims {
        sub: user.id,
        ver: user.token_version,
        exp: (Utc::now() + Duration::hours(SESSION_HOURS)).timestamp(),
    };
    jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(app.config.jwt_secret.as_bytes()).map_err(internal)?,
    )
    .map_err(internal)
}

/// The user behind a session token, re-read from the database so that
/// deactivation, password resets and role changes apply immediately.
pub async fn session_user(app: &App, token: &str) -> Result<Me> {
    const EXPIRED: AppError = AppError::Unauthorized("Sign in to continue");
    let claims = jsonwebtoken::decode::<Claims>(
        token,
        &DecodingKey::from_secret(app.config.jwt_secret.as_bytes()).map_err(internal)?,
        &Validation::new(Algorithm::HS256),
    )
    .map_err(|_| EXPIRED)?
    .claims;
    let (user, permissions) = try_join!(
        users::by_id(&app.db, claims.sub),
        users::permissions(&app.db, claims.sub)
    )?;
    let user = user
        .filter(|u| u.active && u.token_version == claims.ver)
        .ok_or(EXPIRED)?;
    Ok(Me { user, permissions })
}

pub async fn hash_password(password: String) -> Result<String> {
    actix_web::web::block(move || bcrypt::hash(password, bcrypt::DEFAULT_COST))
        .await
        .map_err(internal)?
        .map_err(internal)
}

async fn verify_password(password: String, hash: Option<String>) -> Result<bool> {
    actix_web::web::block(move || match hash {
        Some(h) => bcrypt::verify(password, &h).unwrap_or(false),
        // Spend the same time for unknown accounts so they cannot be told apart.
        None => {
            let _ = bcrypt::hash(password, bcrypt::DEFAULT_COST);
            false
        }
    })
    .await
    .map_err(internal)
}

/// Every attempt is in the audit log, with the address it came from. What was typed
/// for an account that does not exist is left out, as it can be a password.
pub async fn login(app: &App, input: dto::Login, from: &str) -> Result<User> {
    let login = input.login.trim();
    let user = if login.contains('@') {
        users::by_email(&app.db, &login.to_lowercase()).await?
    } else {
        users::by_student_number(&app.db, login).await?
    };
    if user
        .as_ref()
        .and_then(|u| u.locked_until)
        .is_some_and(|t| t > Utc::now())
    {
        return Err(AppError::TooManyAttempts);
    }
    let hash = user
        .as_ref()
        .filter(|u| u.active)
        .and_then(|u| u.password_hash.clone());
    let valid = verify_password(input.password, hash).await?;
    let Some(user) = user else {
        let detail = format!("Unknown account, from {from}");
        audit::system(&app.db, "sign_in.failed", &detail).await?;
        return Err(AppError::Unauthorized("Wrong sign-in details or password"));
    };
    if !valid {
        let locked = users::record_failed_login(&app.db, user.id).await?;
        let reason = if user.active {
            "wrong password"
        } else {
            "the account is deactivated"
        };
        let detail = format!("{}, {reason}, from {from}", user.full_name);
        audit::system(&app.db, "sign_in.failed", &detail).await?;
        if locked {
            let detail = format!(
                "{}, for 15 minutes after five wrong passwords",
                user.full_name
            );
            audit::system(&app.db, "sign_in.locked", &detail).await?;
        }
        return Err(AppError::Unauthorized("Wrong sign-in details or password"));
    }
    if settings::get(&app.db).await?.maintenance_on && !user.has_role("superadmin") {
        return Err(AppError::Maintenance);
    }
    let detail = format!("From {from}");
    try_join!(
        users::reset_failed_logins(&app.db, user.id),
        audit::insert(&app.db, user.id, "sign_in.ok", &detail)
    )?;
    Ok(user)
}

pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub async fn set_password(app: &App, input: dto::SetPassword) -> Result<()> {
    let hash = hash_password(input.password).await?;
    let mut tx = app.db.begin().await?;
    let user_id = users::take_password_token(&mut tx, &token_hash(&input.token))
        .await?
        .ok_or_else(|| AppError::BadRequest("This link has expired or was already used".into()))?;
    users::set_password(&mut tx, user_id, Some(&hash)).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        user_id,
        "user.set_password",
        "From an emailed link",
    )
    .await?;
    Ok(())
}

/// Changes the password of the signed-in user and signs out every session.
/// Returns the user as it is now, to sign this one in again.
pub async fn change_password(app: &App, user: &User, input: dto::ChangePassword) -> Result<User> {
    // Not a 401: the session is fine, only the typed password is not.
    if !verify_password(input.current.clone(), user.password_hash.clone()).await? {
        return Err(AppError::BadRequest(
            "Your current password is not correct".into(),
        ));
    }
    if input.current == input.password {
        return Err(AppError::BadRequest(
            "Choose a password different from the current one".into(),
        ));
    }
    let hash = hash_password(input.password).await?;
    let mut tx = app.db.begin().await?;
    users::set_password(&mut tx, user.id, Some(&hash)).await?;
    tx.commit().await?;
    audit::insert(&app.db, user.id, "user.change_password", &user.full_name).await?;
    let text = "Your password was changed and your other devices were signed out. \
                If this was not you, tell the school right away.";
    notifications::insert(&app.db, user.id, "Password changed", text).await?;
    if let Some(to) = &user.email {
        email::send(
            app,
            to,
            "Password changed",
            format!("Hello {},\n\n{text}\n", user.full_name),
        )
        .await;
    }
    users::by_id(&app.db, user.id)
        .await?
        .ok_or(AppError::NotFound)
}

pub async fn demo_user(app: &App, role: &str) -> Result<User> {
    users::demo_by_role(&app.db, role)
        .await?
        .ok_or(AppError::NotFound)
}
