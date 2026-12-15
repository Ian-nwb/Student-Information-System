use chrono::NaiveTime;
use sqlx::{PgConnection, PgPool};

use crate::{
    dto::setup as dto,
    models::setup::{
        FeeItem, GradeLevel, GradeLevelUse, GradingRules, GradingWeight, Offering, Person, Room,
        SchoolYear, Section, Slot, Subject, TimetableRow,
    },
};

// School years

const SCHOOL_YEAR: &str = "SELECT id, name, starts_on, ends_on, is_current, downpayment_centavos, periods, grading_rules_id, period_starts FROM school_years";

pub async fn school_years(db: &PgPool) -> sqlx::Result<Vec<SchoolYear>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SCHOOL_YEAR} ORDER BY starts_on DESC"
    )))
    .fetch_all(db)
    .await
}

pub async fn current_school_year(db: &PgPool) -> sqlx::Result<Option<SchoolYear>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SCHOOL_YEAR} WHERE is_current"
    )))
    .fetch_optional(db)
    .await
}

pub async fn insert_school_year(db: &PgPool, y: &dto::SchoolYear) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO school_years (name, starts_on, ends_on, downpayment_centavos, periods, grading_rules_id, period_starts, is_current) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, NOT EXISTS (SELECT 1 FROM school_years WHERE is_current)) RETURNING id",
    )
    .bind(y.name.trim())
    .bind(y.starts_on)
    .bind(y.ends_on)
    .bind(y.downpayment_centavos)
    .bind(y.periods)
    .bind(y.grading_rules_id)
    .bind(&y.period_starts)
    .fetch_one(db)
    .await
}

pub async fn update_school_year(db: &PgPool, id: i64, y: &dto::SchoolYear) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE school_years SET name = $2, starts_on = $3, ends_on = $4, downpayment_centavos = $5, periods = $6, \
         grading_rules_id = $7, period_starts = $8 WHERE id = $1",
    )
    .bind(id)
    .bind(y.name.trim())
    .bind(y.starts_on)
    .bind(y.ends_on)
    .bind(y.downpayment_centavos)
    .bind(y.periods)
    .bind(y.grading_rules_id)
    .bind(&y.period_starts)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

/// Whether the school year already has grades, or subjects set to a part of the
/// year, that another number of grading periods would leave behind.
pub async fn periods_in_use(db: &PgPool, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM class_offerings o JOIN sections s ON s.id = o.section_id WHERE s.school_year_id = $1 \
         AND (o.semester IS NOT NULL OR EXISTS (SELECT 1 FROM grade_sheets g WHERE g.offering_id = o.id)))",
    )
    .bind(id)
    .fetch_one(db)
    .await
}

/// Whether teachers have started class records in the school year.
pub async fn has_grades(db: &PgPool, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM grade_sheets g JOIN class_offerings o ON o.id = g.offering_id \
         JOIN sections s ON s.id = o.section_id WHERE s.school_year_id = $1)",
    )
    .bind(id)
    .fetch_one(db)
    .await
}

pub async fn grading_rules(db: &PgPool) -> sqlx::Result<Vec<GradingRules>> {
    let mut rules: Vec<GradingRules> = sqlx::query_as(
        "SELECT r.id, r.name, r.provisional, r.passing_initial, EXISTS (SELECT 1 FROM grade_sheets g \
         JOIN class_offerings o ON o.id = g.offering_id JOIN sections s ON s.id = o.section_id \
         JOIN school_years y ON y.id = s.school_year_id WHERE y.grading_rules_id = r.id AND g.status <> 'draft') AS in_use \
         FROM grading_rules r ORDER BY r.id",
    )
    .fetch_all(db)
    .await?;
    let weights: Vec<GradingWeight> =
        sqlx::query_as("SELECT rules_id, grading_group, ww, pt, qa FROM grading_weights")
            .fetch_all(db)
            .await?;
    for w in weights {
        if let Some(r) = rules.iter_mut().find(|r| r.id == w.rules_id) {
            r.weights.push(w);
        }
    }
    Ok(rules)
}

pub async fn set_grading_rules(
    tx: &mut PgConnection,
    id: i32,
    r: &dto::GradingRules,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE grading_rules SET passing_initial = $2, provisional = $3 WHERE id = $1")
        .bind(id)
        .bind(r.passing_initial)
        .bind(!r.confirmed)
        .execute(&mut *tx)
        .await?;
    for w in &r.weights {
        sqlx::query("UPDATE grading_weights SET ww = $3, pt = $4, qa = $5 WHERE rules_id = $1 AND grading_group = $2")
            .bind(id)
            .bind(&w.grading_group)
            .bind(w.ww)
            .bind(w.pt)
            .bind(w.qa)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

pub async fn school_year(db: &PgPool, id: i64) -> sqlx::Result<Option<SchoolYear>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SCHOOL_YEAR} WHERE id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn set_current_school_year(tx: &mut PgConnection, id: i64) -> sqlx::Result<u64> {
    sqlx::query("UPDATE school_years SET is_current = false WHERE is_current AND id <> $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let done = sqlx::query("UPDATE school_years SET is_current = true WHERE id = $1")
        .bind(id)
        .execute(tx)
        .await?;
    Ok(done.rows_affected())
}

// Grade levels, subjects, rooms, faculty

pub async fn grade_levels(db: &PgPool) -> sqlx::Result<Vec<GradeLevel>> {
    sqlx::query_as("SELECT id, name, stage, offered FROM grade_levels ORDER BY id")
        .fetch_all(db)
        .await
}

/// The levels staff pick from: those offered, and any that still has records.
pub async fn known_grade_levels(db: &PgPool) -> sqlx::Result<Vec<GradeLevel>> {
    sqlx::query_as(
        "SELECT id, name, stage, offered FROM grade_levels g WHERE offered \
         OR EXISTS (SELECT 1 FROM sections WHERE grade_level_id = g.id) \
         OR EXISTS (SELECT 1 FROM enrollments WHERE grade_level_id = g.id) ORDER BY id",
    )
    .fetch_all(db)
    .await
}

pub async fn grade_level_use(db: &PgPool) -> sqlx::Result<Vec<GradeLevelUse>> {
    sqlx::query_as(
        "SELECT g.id, g.name, g.stage, g.offered, \
         (SELECT count(*) FROM sections s WHERE s.grade_level_id = g.id AND s.school_year_id = y.id) AS sections, \
         (SELECT count(*) FROM enrollments e WHERE e.grade_level_id = g.id AND e.school_year_id = y.id \
          AND e.status IN ('registered', 'enrolled')) AS students \
         FROM grade_levels g LEFT JOIN school_years y ON y.is_current ORDER BY g.id",
    )
    .fetch_all(db)
    .await
}

pub async fn offered_grade_level(db: &PgPool, id: i32) -> sqlx::Result<Option<GradeLevel>> {
    sqlx::query_as("SELECT id, name, stage, offered FROM grade_levels WHERE id = $1 AND offered")
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn set_offered(db: &PgPool, ids: &[i32], strands: Option<&[String]>) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE grade_levels SET offered = id = ANY($1)")
        .bind(ids)
        .execute(&mut *tx)
        .await?;
    if let Some(strands) = strands {
        sqlx::query("UPDATE settings SET strands = $1")
            .bind(strands)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

pub async fn subjects(db: &PgPool, grade_level_id: Option<i32>) -> sqlx::Result<Vec<Subject>> {
    sqlx::query_as(
        "SELECT id, grade_level_id, code, name, grading_group, part_of FROM subjects WHERE $1::int IS NULL OR grade_level_id = $1 \
         ORDER BY grade_level_id, code",
    )
    .bind(grade_level_id)
    .fetch_all(db)
    .await
}

pub async fn subject(db: &PgPool, id: i64) -> sqlx::Result<Option<Subject>> {
    sqlx::query_as(
        "SELECT id, grade_level_id, code, name, grading_group, part_of FROM subjects WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn insert_subject(db: &PgPool, s: &dto::Subject) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO subjects (grade_level_id, code, name, grading_group, part_of) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(s.grade_level_id)
    .bind(s.code.trim().to_uppercase())
    .bind(s.name.trim())
    .bind(&s.grading_group)
    .bind(s.part_of)
    .fetch_one(db)
    .await
}

pub async fn update_subject(db: &PgPool, id: i64, s: &dto::Subject) -> sqlx::Result<u64> {
    let done =
        sqlx::query("UPDATE subjects SET grade_level_id = $2, code = $3, name = $4, grading_group = $5, part_of = $6 WHERE id = $1")
            .bind(id)
            .bind(s.grade_level_id)
            .bind(s.code.trim().to_uppercase())
            .bind(s.name.trim())
            .bind(&s.grading_group)
            .bind(s.part_of)
            .execute(db)
            .await?;
    Ok(done.rows_affected())
}

/// Whether any subject is a part of `id`.
pub async fn has_parts(db: &PgPool, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM subjects WHERE part_of = $1)")
        .bind(id)
        .fetch_one(db)
        .await
}

pub async fn rooms(db: &PgPool) -> sqlx::Result<Vec<Room>> {
    sqlx::query_as("SELECT id, name FROM rooms ORDER BY name")
        .fetch_all(db)
        .await
}

pub async fn insert_room(db: &PgPool, name: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar("INSERT INTO rooms (name) VALUES ($1) RETURNING id")
        .bind(name)
        .fetch_one(db)
        .await
}

pub async fn update_room(db: &PgPool, id: i64, name: &str) -> sqlx::Result<u64> {
    Ok(sqlx::query("UPDATE rooms SET name = $2 WHERE id = $1")
        .bind(id)
        .bind(name)
        .execute(db)
        .await?
        .rows_affected())
}

pub async fn faculty(db: &PgPool) -> sqlx::Result<Vec<Person>> {
    sqlx::query_as(
        "SELECT u.id, u.full_name FROM users u WHERE u.active AND EXISTS (SELECT 1 FROM user_roles ur \
         JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = u.id AND r.key = 'faculty') ORDER BY u.full_name",
    )
    .fetch_all(db)
    .await
}

pub async fn is_active_faculty(db: &PgPool, user_id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users u JOIN user_roles ur ON ur.user_id = u.id \
         JOIN roles r ON r.id = ur.role_id WHERE u.id = $1 AND u.active AND r.key = 'faculty')",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
}

/// Deletes from one of the plain lookup tables. Foreign keys block deleting rows in use.
pub async fn delete(db: &PgPool, table: Table, id: i64) -> sqlx::Result<u64> {
    let sql = match table {
        Table::Subject => "DELETE FROM subjects WHERE id = $1",
        Table::Room => "DELETE FROM rooms WHERE id = $1",
        Table::Section => "DELETE FROM sections WHERE id = $1",
        Table::Offering => "DELETE FROM class_offerings WHERE id = $1",
        Table::Slot => "DELETE FROM schedule_slots WHERE id = $1",
        Table::Fee => "DELETE FROM fee_items WHERE id = $1",
    };
    Ok(sqlx::query(sql).bind(id).execute(db).await?.rows_affected())
}

#[derive(Clone, Copy)]
pub enum Table {
    Subject,
    Room,
    Section,
    Offering,
    Slot,
    Fee,
}

// Sections

const SECTION: &str = "SELECT s.id, s.school_year_id, s.grade_level_id, g.name AS grade_level, s.name, s.strand, \
     s.capacity, s.adviser_id, a.full_name AS adviser, \
     (SELECT count(*) FROM class_offerings o WHERE o.section_id = s.id) AS offerings \
     FROM sections s JOIN grade_levels g ON g.id = s.grade_level_id LEFT JOIN users a ON a.id = s.adviser_id";

pub async fn sections(
    db: &PgPool,
    school_year_id: i64,
    grade_level_id: Option<i32>,
) -> sqlx::Result<Vec<Section>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SECTION} WHERE s.school_year_id = $1 AND ($2::int IS NULL OR s.grade_level_id = $2) \
         ORDER BY s.grade_level_id, s.name"
    )))
    .bind(school_year_id)
    .bind(grade_level_id)
    .fetch_all(db)
    .await
}

pub async fn section(db: &PgPool, id: i64) -> sqlx::Result<Option<Section>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SECTION} WHERE s.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn insert_section(db: &PgPool, s: &dto::NewSection) -> sqlx::Result<i64> {
    let d = &s.details;
    sqlx::query_scalar(
        "INSERT INTO sections (school_year_id, grade_level_id, name, strand, capacity, adviser_id) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(s.school_year_id)
    .bind(s.grade_level_id)
    .bind(d.name.trim())
    .bind(&d.strand)
    .bind(d.capacity)
    .bind(d.adviser_id)
    .fetch_one(db)
    .await
}

pub async fn update_section(db: &PgPool, id: i64, d: &dto::SectionDetails) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE sections SET name = $2, strand = $3, capacity = $4, adviser_id = $5 WHERE id = $1",
    )
    .bind(id)
    .bind(d.name.trim())
    .bind(&d.strand)
    .bind(d.capacity)
    .bind(d.adviser_id)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

// Offerings and schedule slots

const OFFERING: &str = "SELECT o.id, o.section_id, o.subject_id, sub.code AS subject_code, sub.name AS subject, \
     o.teacher_id, t.full_name AS teacher, o.semester FROM class_offerings o \
     JOIN subjects sub ON sub.id = o.subject_id LEFT JOIN users t ON t.id = o.teacher_id";

const SLOT: &str = "SELECT sl.id, sl.offering_id, sl.day, sl.starts_at, sl.ends_at, sl.room_id, r.name AS room \
     FROM schedule_slots sl LEFT JOIN rooms r ON r.id = sl.room_id";

pub async fn offerings(db: &PgPool, section_id: i64) -> sqlx::Result<Vec<Offering>> {
    let mut offerings: Vec<Offering> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{OFFERING} WHERE o.section_id = $1 ORDER BY o.semester NULLS FIRST, sub.code"
    )))
    .bind(section_id)
    .fetch_all(db)
    .await?;
    let slots: Vec<Slot> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SLOT} JOIN class_offerings o ON o.id = sl.offering_id WHERE o.section_id = $1 ORDER BY sl.day, sl.starts_at"
    )))
    .bind(section_id)
    .fetch_all(db)
    .await?;
    for slot in slots {
        if let Some(o) = offerings.iter_mut().find(|o| o.id == slot.offering_id) {
            o.slots.push(slot);
        }
    }
    Ok(offerings)
}

pub async fn offering(db: &PgPool, id: i64) -> sqlx::Result<Option<Offering>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{OFFERING} WHERE o.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn insert_offering(db: &PgPool, o: &dto::NewOffering) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO class_offerings (section_id, subject_id, teacher_id, semester) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(o.section_id)
    .bind(o.subject_id)
    .bind(o.details.teacher_id)
    .bind(o.details.semester)
    .fetch_one(db)
    .await
}

pub async fn update_offering(
    tx: &mut PgConnection,
    id: i64,
    d: &dto::OfferingDetails,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE class_offerings SET teacher_id = $2, semester = $3 WHERE id = $1")
        .bind(id)
        .bind(d.teacher_id)
        .bind(d.semester)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn offering_slots(tx: &mut PgConnection, offering_id: i64) -> sqlx::Result<Vec<Slot>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SLOT} WHERE sl.offering_id = $1"
    )))
    .bind(offering_id)
    .fetch_all(tx)
    .await
}

/// Serializes schedule changes within a school year so two edits cannot both
/// pass the clash check and then overlap.
pub async fn lock_schedule(tx: &mut PgConnection, school_year_id: i64) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(school_year_id)
        .execute(tx)
        .await?;
    Ok(())
}

pub struct Booking {
    pub school_year_id: i64,
    pub section_id: i64,
    pub teacher_id: Option<i64>,
    pub semester: Option<i16>,
    pub day: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
    pub room_id: Option<i64>,
    /// The slot being re-checked, so it does not clash with itself.
    pub slot_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
pub struct Clash {
    pub subject: String,
    pub section: String,
    pub day: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
    pub same_teacher: bool,
    pub same_room: bool,
    pub same_section: bool,
}

pub async fn find_clash(tx: &mut PgConnection, b: &Booking) -> sqlx::Result<Option<Clash>> {
    // Whole-year subjects overlap both semesters; two semester subjects only their own.
    sqlx::query_as(
        "SELECT sub.name AS subject, sec.name AS section, sl.day, sl.starts_at, sl.ends_at, \
         coalesce(o.teacher_id = $6, false) AS same_teacher, coalesce(sl.room_id = $7, false) AS same_room, \
         o.section_id = $8 AS same_section \
         FROM schedule_slots sl JOIN class_offerings o ON o.id = sl.offering_id \
         JOIN sections sec ON sec.id = o.section_id JOIN subjects sub ON sub.id = o.subject_id \
         WHERE sec.school_year_id = $1 AND sl.day = $2 AND sl.starts_at < $4 AND sl.ends_at > $3 \
         AND (o.semester IS NULL OR $5::smallint IS NULL OR o.semester = $5) \
         AND ($9::bigint IS NULL OR sl.id <> $9) \
         AND (o.teacher_id = $6 OR sl.room_id = $7 OR o.section_id = $8) \
         ORDER BY sl.starts_at LIMIT 1",
    )
    .bind(b.school_year_id)
    .bind(b.day)
    .bind(b.starts_at)
    .bind(b.ends_at)
    .bind(b.semester)
    .bind(b.teacher_id)
    .bind(b.room_id)
    .bind(b.section_id)
    .bind(b.slot_id)
    .fetch_optional(tx)
    .await
}

pub async fn insert_slot(
    tx: &mut PgConnection,
    offering_id: i64,
    b: &Booking,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO schedule_slots (offering_id, day, starts_at, ends_at, room_id) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(offering_id)
    .bind(b.day)
    .bind(b.starts_at)
    .bind(b.ends_at)
    .bind(b.room_id)
    .fetch_one(tx)
    .await
}

pub async fn teacher_timetable(
    db: &PgPool,
    teacher_id: i64,
    school_year_id: i64,
) -> sqlx::Result<Vec<TimetableRow>> {
    sqlx::query_as(
        "SELECT sl.day, sl.starts_at, sl.ends_at, r.name AS room, sub.name AS subject, sec.name AS section, \
         g.name AS grade_level, o.semester FROM schedule_slots sl JOIN class_offerings o ON o.id = sl.offering_id \
         JOIN sections sec ON sec.id = o.section_id JOIN grade_levels g ON g.id = sec.grade_level_id \
         JOIN subjects sub ON sub.id = o.subject_id LEFT JOIN rooms r ON r.id = sl.room_id \
         WHERE o.teacher_id = $1 AND sec.school_year_id = $2 ORDER BY sl.day, sl.starts_at",
    )
    .bind(teacher_id)
    .bind(school_year_id)
    .fetch_all(db)
    .await
}

// Fees

pub async fn fees(
    db: &PgPool,
    school_year_id: i64,
    grade_level_id: Option<i32>,
) -> sqlx::Result<Vec<FeeItem>> {
    sqlx::query_as(
        "SELECT id, school_year_id, grade_level_id, name, amount_centavos FROM fee_items \
         WHERE school_year_id = $1 AND ($2::int IS NULL OR grade_level_id = $2) ORDER BY grade_level_id, id",
    )
    .bind(school_year_id)
    .bind(grade_level_id)
    .fetch_all(db)
    .await
}

pub async fn insert_fee(db: &PgPool, f: &dto::NewFee) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO fee_items (school_year_id, grade_level_id, name, amount_centavos) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(f.school_year_id)
    .bind(f.grade_level_id)
    .bind(f.details.name.trim())
    .bind(f.details.amount_centavos)
    .fetch_one(db)
    .await
}

pub async fn update_fee(db: &PgPool, id: i64, d: &dto::FeeDetails) -> sqlx::Result<u64> {
    let done = sqlx::query("UPDATE fee_items SET name = $2, amount_centavos = $3 WHERE id = $1")
        .bind(id)
        .bind(d.name.trim())
        .bind(d.amount_centavos)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}
