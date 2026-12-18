use sqlx::PgPool;

use crate::{
    dto::{Branding, Records},
    models::{PrivacyNotice, RecordSettings, Settings, SetupStatus},
};

pub async fn get(db: &PgPool) -> sqlx::Result<Settings> {
    sqlx::query_as(
        "SELECT school_name, address, contact_email, contact_phone, accent_color, second_color, logo_url, cover_urls, \
         strands, maintenance_on, maintenance_message FROM settings",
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

pub async fn status(db: &PgPool) -> sqlx::Result<SetupStatus> {
    sqlx::query_as(
        "SELECT s.school_name NOT IN ('', 'Your School Name') AS school_name, s.address <> '' AS address, \
         s.contact_email <> '' AND s.contact_phone <> '' AS contact, s.logo_url IS NOT NULL AS logo, \
         s.cover_urls <> '{}' AS cover, s.head_name <> '' AND s.registrar_name <> '' AS signatories, \
         s.deped_school_id <> '' AS deped_school_id, s.privacy_notice <> '' AS privacy_notice, \
         s.bank_account_number <> '' OR s.payment_qr_file_id IS NOT NULL AS payment_channel, \
         s.receipt_tin <> '' AND s.receipt_header <> '' AS receipt, y.name AS school_year, \
         EXISTS (SELECT 1 FROM sections WHERE school_year_id = y.id) AS sections, \
         ARRAY(SELECT g.name FROM grade_levels g WHERE g.offered \
                 AND NOT EXISTS (SELECT 1 FROM sections c WHERE c.school_year_id = y.id AND c.grade_level_id = g.id) \
               ORDER BY g.id) AS grades_without_sections, \
         ARRAY(SELECT g.name FROM grade_levels g \
               WHERE EXISTS (SELECT 1 FROM sections c WHERE c.school_year_id = y.id AND c.grade_level_id = g.id) \
                 AND NOT EXISTS (SELECT 1 FROM fee_items f WHERE f.school_year_id = y.id AND f.grade_level_id = g.id) \
               ORDER BY g.id) AS grades_without_fees, \
         EXISTS (SELECT 1 FROM due_dates WHERE school_year_id = y.id) AS due_dates, \
         y.enrollment_closes_on IS NOT NULL AS enrollment_period, \
         EXISTS (SELECT 1 FROM holidays WHERE day BETWEEN y.starts_on AND y.ends_on) AS holidays, \
         COALESCE((SELECT NOT provisional FROM grading_rules WHERE id = y.grading_rules_id), false) AS grading_rules, \
         (SELECT max(created_at) FROM audit_logs WHERE action = 'payroll.rates') AS tax_tables_saved_at \
         FROM settings s LEFT JOIN school_years y ON y.is_current",
    )
    .fetch_one(db)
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

pub async fn strands(db: &PgPool) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar("SELECT strands FROM settings")
        .fetch_one(db)
        .await
}

pub async fn privacy(db: &PgPool) -> sqlx::Result<PrivacyNotice> {
    sqlx::query_as(
        "SELECT privacy_notice AS notice, privacy_approved_on AS approved_on FROM settings",
    )
    .fetch_one(db)
    .await
}

pub async fn set_privacy(db: &PgPool, notice: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE settings SET privacy_notice = $1, privacy_approved_on = (now() AT TIME ZONE 'Asia/Manila')::date",
    )
    .bind(notice)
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

/// False when there are already as many photos as allowed.
pub async fn add_cover(db: &PgPool, url: &str, max: i32) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE settings SET cover_urls = cover_urls || $1 WHERE cardinality(cover_urls) < $2",
    )
    .bind(url)
    .bind(max)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Puts the photos in this order. False unless `urls` holds exactly the photos there are.
pub async fn order_covers(db: &PgPool, urls: &[String]) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE settings SET cover_urls = $1 \
         WHERE cardinality(cover_urls) = cardinality($1::text[]) AND cover_urls @> $1 AND $1 @> cover_urls",
    )
    .bind(urls)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn image(db: &PgPool, id: i64) -> sqlx::Result<Option<(String, Vec<u8>)>> {
    sqlx::query_as("SELECT content_type, data FROM public_images WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn add_image(db: &PgPool, content_type: &str, data: &[u8]) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO public_images (content_type, data) VALUES ($1, $2) RETURNING id",
    )
    .bind(content_type)
    .bind(data)
    .fetch_one(db)
    .await
}

/// Deletes a stored image once nothing shows it.
pub async fn drop_image(db: &PgPool, url: &str) -> sqlx::Result<()> {
    let Some(id) = url
        .strip_prefix(IMAGES)
        .and_then(|id| id.parse::<i64>().ok())
    else {
        return Ok(());
    };
    sqlx::query(
        "DELETE FROM public_images WHERE id = $1 AND NOT EXISTS \
         (SELECT 1 FROM settings WHERE logo_url = $2 OR $2 = ANY(cover_urls)) \
         AND NOT EXISTS (SELECT 1 FROM site_pages WHERE blocks @> jsonb_build_array(jsonb_build_object('url', $2::text)))",
    )
    .bind(id)
    .bind(url)
    .execute(db)
    .await?;
    Ok(())
}

/// Where images kept in the database are served.
pub const IMAGES: &str = "/api/public/images/";

pub async fn remove_cover(db: &PgPool, url: &str) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE settings SET cover_urls = array_remove(cover_urls, $1) WHERE $1 = ANY(cover_urls)",
    )
    .bind(url)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn set_maintenance(
    db: impl sqlx::PgExecutor<'_>,
    on: bool,
    message: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET maintenance_on = $1, maintenance_message = $2")
        .bind(on)
        .bind(message)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn registrar_schedules(db: &PgPool) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM role_permissions rp JOIN roles r ON r.id = rp.role_id \
         WHERE r.key = 'registrar' AND rp.permission_key = 'setup.schedule')",
    )
    .fetch_one(db)
    .await
}

pub async fn set_registrar_schedules(db: &PgPool, on: bool) -> sqlx::Result<()> {
    let sql = if on {
        "INSERT INTO role_permissions (role_id, permission_key) SELECT id, 'setup.schedule' FROM roles \
         WHERE key = 'registrar' ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM role_permissions WHERE permission_key = 'setup.schedule' \
         AND role_id = (SELECT id FROM roles WHERE key = 'registrar')"
    };
    sqlx::query(sql).execute(db).await?;
    Ok(())
}
