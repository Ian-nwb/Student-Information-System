use sqlx::PgPool;

use crate::{
    dto::{Branding, Records},
    models::{RecordSettings, Settings},
};

pub async fn get(db: &PgPool) -> sqlx::Result<Settings> {
    sqlx::query_as(
        "SELECT school_name, address, contact_email, contact_phone, accent_color, second_color, logo_url, cover_url, \
         maintenance_on, maintenance_message FROM settings",
    )
    .fetch_one(db)
    .await
}

/// Grading periods of the current school year, for naming them on every page.
pub async fn current_periods(db: &PgPool) -> sqlx::Result<Option<i16>> {
    sqlx::query_scalar("SELECT periods FROM school_years WHERE is_current")
        .fetch_optional(db)
        .await
}

pub async fn records(db: &PgPool) -> sqlx::Result<RecordSettings> {
    sqlx::query_as(
        "SELECT deped_school_id, deped_region, deped_division, deped_district, head_name, head_title, registrar_name FROM settings",
    )
    .fetch_one(db)
    .await
}

pub async fn set_records(db: &PgPool, r: &Records) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE settings SET deped_school_id = $1, deped_region = $2, deped_division = $3, deped_district = $4, \
         head_name = $5, head_title = $6, registrar_name = $7",
    )
    .bind(r.deped_school_id.trim())
    .bind(r.deped_region.trim())
    .bind(r.deped_division.trim())
    .bind(r.deped_district.trim())
    .bind(r.head_name.trim())
    .bind(r.head_title.trim())
    .bind(r.registrar_name.trim())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn update_branding(db: &PgPool, b: &Branding) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE settings SET school_name = $1, address = $2, contact_email = $3, contact_phone = $4, accent_color = $5, \
         second_color = $6",
    )
    .bind(b.school_name.trim())
    .bind(b.address.trim())
    .bind(b.contact_email.trim())
    .bind(b.contact_phone.trim())
    .bind(&b.accent_color)
    .bind(&b.second_color)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_logo(db: &PgPool, url: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET logo_url = $1")
        .bind(url)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_cover(db: &PgPool, url: Option<&str>) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET cover_url = $1")
        .bind(url)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_maintenance(db: &PgPool, on: bool, message: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET maintenance_on = $1, maintenance_message = $2")
        .bind(on)
        .bind(message)
        .execute(db)
        .await?;
    Ok(())
}
