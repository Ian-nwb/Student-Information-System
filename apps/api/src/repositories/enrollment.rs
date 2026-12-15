use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, PgPool};

use crate::models::enrollment::{
    ApplicantView, Application, ApplicationRow, ClassListRow, Document, Duplicate, MyEnrollment,
    Period, SectionOption,
};

/// Today in the Philippines, so periods open and close at local midnight.
const TODAY: &str = "(now() AT TIME ZONE 'Asia/Manila')::date";

// Enrollment periods

pub async fn periods(db: &PgPool) -> sqlx::Result<Vec<Period>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, name, is_current, enrollment_opens_on, enrollment_closes_on, document_mode, \
         coalesce({TODAY} BETWEEN enrollment_opens_on AND enrollment_closes_on, false) AS is_open \
         FROM school_years ORDER BY starts_on DESC"
    )))
    .fetch_all(db)
    .await
}

/// The school year taking applications today. If periods overlap, the later year wins.
pub async fn open_period(db: &PgPool) -> sqlx::Result<Option<Period>> {
    Ok(periods(db).await?.into_iter().find(|p| p.is_open))
}

pub async fn set_period(
    db: &PgPool,
    school_year_id: i64,
    opens_on: Option<NaiveDate>,
    closes_on: Option<NaiveDate>,
    mode: &str,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE school_years SET enrollment_opens_on = $2, enrollment_closes_on = $3, document_mode = $4 WHERE id = $1",
    )
    .bind(school_year_id)
    .bind(opens_on)
    .bind(closes_on)
    .bind(mode)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

// Applications

pub struct NewStudent<'a> {
    pub lrn: Option<&'a str>,
    pub last_name: &'a str,
    pub first_name: &'a str,
    pub middle_name: &'a str,
    pub suffix: &'a str,
    pub sex: &'a str,
    pub birthdate: NaiveDate,
    pub address: &'a str,
    pub email: Option<&'a str>,
}

pub async fn insert_student(tx: &mut PgConnection, s: &NewStudent<'_>) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO students (lrn, last_name, first_name, middle_name, suffix, sex, birthdate, address, email) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
    )
    .bind(s.lrn)
    .bind(s.last_name)
    .bind(s.first_name)
    .bind(s.middle_name)
    .bind(s.suffix)
    .bind(s.sex)
    .bind(s.birthdate)
    .bind(s.address)
    .bind(s.email)
    .fetch_one(tx)
    .await
}

pub struct NewEnrollment<'a> {
    pub school_year_id: i64,
    pub student_id: i64,
    pub grade_level_id: i32,
    pub strand: Option<&'a str>,
    pub kind: &'a str,
    pub previous_school: &'a str,
    pub guardian_name: &'a str,
    pub guardian_relationship: &'a str,
    pub guardian_email: &'a str,
    pub guardian_phone: &'a str,
}

pub async fn insert_enrollment(tx: &mut PgConnection, e: &NewEnrollment<'_>) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO enrollments (school_year_id, student_id, grade_level_id, strand, kind, previous_school, \
         guardian_name, guardian_relationship, guardian_email, guardian_phone, consent_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, now()) RETURNING id",
    )
    .bind(e.school_year_id)
    .bind(e.student_id)
    .bind(e.grade_level_id)
    .bind(e.strand)
    .bind(e.kind)
    .bind(e.previous_school)
    .bind(e.guardian_name)
    .bind(e.guardian_relationship)
    .bind(e.guardian_email)
    .bind(e.guardian_phone)
    .fetch_one(tx)
    .await
}

pub async fn insert_documents(
    tx: &mut PgConnection,
    enrollment_id: i64,
    kinds: &[&str],
    onsite: bool,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO enrollment_documents (enrollment_id, kind, bring_onsite) SELECT $1, unnest($2::text[]), $3")
        .bind(enrollment_id)
        .bind(kinds)
        .bind(onsite)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn set_upload_token(
    tx: &mut PgConnection,
    id: i64,
    hash: &str,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE enrollments SET upload_token_hash = $2, upload_token_expires_at = $3 WHERE id = $1",
    )
    .bind(id)
    .bind(hash)
    .bind(expires_at)
    .execute(tx)
    .await?;
    Ok(())
}

/// The application behind a valid upload token.
pub async fn by_upload_token(db: &PgPool, hash: &str) -> sqlx::Result<Option<ApplicantView>> {
    sqlx::query_as(
        "SELECT e.id, s.first_name || ' ' || s.last_name AS student_name, y.name AS school_year, \
         g.name AS grade_level, e.status, y.document_mode FROM enrollments e \
         JOIN students s ON s.id = e.student_id JOIN school_years y ON y.id = e.school_year_id \
         JOIN grade_levels g ON g.id = e.grade_level_id \
         WHERE e.upload_token_hash = $1 AND e.upload_token_expires_at > now()",
    )
    .bind(hash)
    .fetch_optional(db)
    .await
}

const NAME: &str = "s.last_name || ', ' || s.first_name || CASE WHEN s.middle_name = '' THEN '' ELSE ' ' || s.middle_name END \
     || CASE WHEN s.suffix = '' THEN '' ELSE ' ' || s.suffix END";

const LIST_FILTER: &str = "WHERE e.school_year_id = $1 AND ($2 = '' OR e.status = $2) \
     AND ($3::int IS NULL OR e.grade_level_id = $3) \
     AND ($4 = '' OR s.last_name || ' ' || s.first_name ILIKE '%' || $4 || '%' OR s.lrn = $4 OR s.student_number = $4)";

/// The applications of a school year that match the filter (status, grade level, search, order).
pub async fn list(
    db: &PgPool,
    school_year_id: i64,
    f: &crate::dto::enrollment::Filter,
    limit: i64,
    offset: i64,
) -> sqlx::Result<(Vec<ApplicationRow>, i64)> {
    let (status, grade_level_id, q) = (&f.status, f.grade_level_id, f.q.trim());
    let order = super::order_by(
        &f.sort,
        &[
            ("ref", "e.id"),
            ("student", "s.last_name; s.first_name"),
            ("grade", "e.grade_level_id; e.strand"),
            ("type", "e.kind"),
            ("section", "sec.name"),
            ("status", "e.status"),
            ("submitted", "e.submitted_at"),
        ],
        "e.submitted_at DESC, e.id DESC",
        "e.id DESC",
    );
    let from = "FROM enrollments e JOIN students s ON s.id = e.student_id \
         JOIN school_years y ON y.id = e.school_year_id JOIN grade_levels g ON g.id = e.grade_level_id \
         LEFT JOIN sections sec ON sec.id = e.section_id";
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id, y.name AS school_year, {NAME} AS student_name, s.lrn, g.name AS grade_level, e.strand, \
         e.kind, e.status, sec.name AS section, e.submitted_at {from} {LIST_FILTER} \
         ORDER BY {order} LIMIT $5 OFFSET $6"
    )))
    .bind(school_year_id)
    .bind(status)
    .bind(grade_level_id)
    .bind(q)
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) {from} {LIST_FILTER}"
    )))
    .bind(school_year_id)
    .bind(status)
    .bind(grade_level_id)
    .bind(q)
    .fetch_one(db)
    .await?;
    Ok((rows, total))
}

pub async fn application(db: &PgPool, id: i64) -> sqlx::Result<Option<Application>> {
    sqlx::query_as(
        "SELECT e.id, e.school_year_id, y.name AS school_year, y.document_mode, e.student_id, s.student_number, \
         s.lrn, s.last_name, s.first_name, s.middle_name, s.suffix, s.sex, s.birthdate, s.address, \
         s.email AS student_email, e.grade_level_id, g.name AS grade_level, e.strand, e.kind, e.status, \
         e.section_id, sec.name AS section, e.previous_school, e.guardian_name, e.guardian_relationship, \
         e.guardian_email, e.guardian_phone, e.consent_at, e.rejection_reason, e.submitted_at, e.decided_at, \
         d.full_name AS decided_by \
         FROM enrollments e JOIN students s ON s.id = e.student_id JOIN school_years y ON y.id = e.school_year_id \
         JOIN grade_levels g ON g.id = e.grade_level_id LEFT JOIN sections sec ON sec.id = e.section_id \
         LEFT JOIN users d ON d.id = e.decided_by WHERE e.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn documents(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Vec<Document>> {
    sqlx::query_as(
        "SELECT d.kind, d.file_id IS NOT NULL AS uploaded, d.bring_onsite, d.completed_at, u.full_name AS completed_by \
         FROM enrollment_documents d LEFT JOIN users u ON u.id = d.completed_by WHERE d.enrollment_id = $1 \
         ORDER BY array_position(ARRAY['birth_certificate', 'report_card', 'good_moral', 'photo'], d.kind)",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

/// Other students with the same LRN, or the same name and birthdate.
pub async fn duplicates(db: &PgPool, student_id: i64) -> sqlx::Result<Vec<Duplicate>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT s.id AS student_id, {NAME} AS name, s.student_number, s.lrn, s.birthdate FROM students s, students me \
         WHERE me.id = $1 AND s.id <> me.id AND ((s.lrn = me.lrn) OR (lower(s.last_name) = lower(me.last_name) \
         AND lower(s.first_name) = lower(me.first_name) AND s.birthdate = me.birthdate)) LIMIT 5"
    )))
    .bind(student_id)
    .fetch_all(db)
    .await
}

pub async fn set_document_file(
    db: &PgPool,
    enrollment_id: i64,
    kind: &str,
    file_id: i64,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE enrollment_documents SET file_id = $3, bring_onsite = false, completed_at = NULL, completed_by = NULL \
         WHERE enrollment_id = $1 AND kind = $2",
    )
    .bind(enrollment_id)
    .bind(kind)
    .bind(file_id)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

pub async fn set_bring_onsite(db: &PgPool, enrollment_id: i64, kind: &str) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE enrollment_documents SET bring_onsite = true WHERE enrollment_id = $1 AND kind = $2 AND completed_at IS NULL",
    )
    .bind(enrollment_id)
    .bind(kind)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

pub async fn set_document_complete(
    db: &PgPool,
    enrollment_id: i64,
    kind: &str,
    by: Option<i64>,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE enrollment_documents SET completed_at = CASE WHEN $3::bigint IS NULL THEN NULL ELSE now() END, \
         completed_by = $3 WHERE enrollment_id = $1 AND kind = $2",
    )
    .bind(enrollment_id)
    .bind(kind)
    .bind(by)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

pub async fn document_file_id(
    db: &PgPool,
    enrollment_id: i64,
    kind: &str,
) -> sqlx::Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT file_id FROM enrollment_documents WHERE enrollment_id = $1 AND kind = $2",
    )
    .bind(enrollment_id)
    .bind(kind)
    .fetch_optional(db)
    .await?
    .flatten())
}

/// Moves an application between statuses, only from one of `from`.
pub async fn decide(
    db: &mut PgConnection,
    id: i64,
    from: &[&str],
    to: &str,
    by: Option<i64>,
    reason: &str,
) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE enrollments SET status = $3, decided_by = $4, decided_at = now(), rejection_reason = $5 \
         WHERE id = $1 AND status = ANY($2)",
    )
    .bind(id)
    .bind(from)
    .bind(to)
    .bind(by)
    .bind(reason)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

// Registration

#[derive(sqlx::FromRow)]
pub struct Locked {
    pub status: String,
    pub school_year_id: i64,
    pub school_year: String,
    pub starts_on: NaiveDate,
    pub section_id: Option<i64>,
    pub student_id: i64,
    pub student_user_id: Option<i64>,
    pub student_email: Option<String>,
    pub student_name: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub strand: Option<String>,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_email: String,
}

pub async fn lock_application(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<Locked>> {
    sqlx::query_as(
        "SELECT e.status, e.school_year_id, y.name AS school_year, y.starts_on, e.section_id, e.student_id, \
         s.user_id AS student_user_id, s.email AS student_email, s.first_name || ' ' || s.last_name AS student_name, \
         e.grade_level_id, g.name AS grade_level, e.strand, e.guardian_name, e.guardian_relationship, e.guardian_email \
         FROM enrollments e JOIN students s ON s.id = e.student_id JOIN school_years y ON y.id = e.school_year_id \
         JOIN grade_levels g ON g.id = e.grade_level_id WHERE e.id = $1 FOR UPDATE OF e, s",
    )
    .bind(id)
    .fetch_optional(tx)
    .await
}

#[derive(sqlx::FromRow)]
pub struct LockedSection {
    pub name: String,
    pub school_year_id: i64,
    pub grade_level_id: i32,
    pub strand: Option<String>,
    pub capacity: i32,
    pub filled: i64,
}

/// Locks the section so two registrations cannot both take its last slot.
pub async fn lock_section(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<LockedSection>> {
    sqlx::query_as(
        "SELECT name, school_year_id, grade_level_id, strand, capacity, \
         (SELECT count(*) FROM enrollments e WHERE e.section_id = sections.id AND e.status IN ('registered', 'enrolled')) AS filled \
         FROM sections WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx)
    .await
}

pub async fn candidate_sections(
    db: &PgPool,
    enrollment_id: i64,
) -> sqlx::Result<Vec<SectionOption>> {
    sqlx::query_as(
        "SELECT sec.id, sec.name, sec.strand, sec.capacity, \
         (SELECT count(*) FROM enrollments x WHERE x.section_id = sec.id AND x.status IN ('registered', 'enrolled')) AS filled \
         FROM enrollments e JOIN sections sec ON sec.school_year_id = e.school_year_id \
         AND sec.grade_level_id = e.grade_level_id AND sec.strand IS NOT DISTINCT FROM e.strand \
         WHERE e.id = $1 ORDER BY sec.name",
    )
    .bind(enrollment_id)
    .fetch_all(db)
    .await
}

pub async fn next_student_number(tx: &mut PgConnection, year: i32) -> sqlx::Result<String> {
    // Imported students can already have some of these numbers.
    loop {
        let n: i64 = sqlx::query_scalar("SELECT nextval('student_number_seq')")
            .fetch_one(&mut *tx)
            .await?;
        let number = format!("{year}-{n:05}");
        let taken: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM students WHERE student_number = $1)")
                .bind(&number)
                .fetch_one(&mut *tx)
                .await?;
        if !taken {
            return Ok(number);
        }
    }
}

pub async fn set_student_account(
    tx: &mut PgConnection,
    student_id: i64,
    user_id: i64,
    number: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE students SET user_id = $2, student_number = $3 WHERE id = $1")
        .bind(student_id)
        .bind(user_id)
        .bind(number)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn link_guardian(
    tx: &mut PgConnection,
    student_id: i64,
    user_id: i64,
    relationship: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO student_guardians (student_id, user_id, relationship) VALUES ($1, $2, $3) \
         ON CONFLICT (student_id, user_id) DO UPDATE SET relationship = excluded.relationship",
    )
    .bind(student_id)
    .bind(user_id)
    .bind(relationship)
    .execute(tx)
    .await?;
    Ok(())
}

// Moving to another section

/// A subject the student has a submitted grade in that the section does not have.
pub async fn graded_subject_missing(
    tx: &mut PgConnection,
    enrollment_id: i64,
    section_id: i64,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT sub.name FROM grade_entries ge JOIN grade_sheets gs ON gs.id = ge.sheet_id \
         JOIN class_offerings o ON o.id = gs.offering_id JOIN subjects sub ON sub.id = o.subject_id \
         WHERE ge.enrollment_id = $1 AND ge.grade IS NOT NULL AND gs.status <> 'draft' \
         AND NOT EXISTS (SELECT 1 FROM class_offerings n WHERE n.section_id = $2 AND n.subject_id = o.subject_id \
         AND n.semester IS NOT DISTINCT FROM o.semester) ORDER BY sub.name LIMIT 1",
    )
    .bind(enrollment_id)
    .bind(section_id)
    .fetch_optional(tx)
    .await
}

pub async fn move_to(tx: &mut PgConnection, id: i64, section_id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE enrollments SET section_id = $2 WHERE id = $1")
        .bind(id)
        .bind(section_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// The adviser and the subject teachers of these sections.
pub async fn section_staff(db: &PgPool, sections: &[i64]) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT adviser_id FROM sections WHERE id = ANY($1) AND adviser_id IS NOT NULL \
         UNION SELECT teacher_id FROM class_offerings WHERE section_id = ANY($1) AND teacher_id IS NOT NULL",
    )
    .bind(sections)
    .fetch_all(db)
    .await
}

// Corrections

/// The number of another registered student with this LRN.
pub async fn lrn_holder(
    tx: &mut PgConnection,
    lrn: &str,
    student_id: i64,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT student_number FROM students WHERE lrn = $1 AND id <> $2 AND student_number IS NOT NULL",
    )
    .bind(lrn)
    .bind(student_id)
    .fetch_optional(tx)
    .await
}

pub async fn update_student(
    tx: &mut PgConnection,
    id: i64,
    s: &NewStudent<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE students SET lrn = $2, last_name = $3, first_name = $4, middle_name = $5, suffix = $6, sex = $7, \
         birthdate = $8, address = $9, email = $10 WHERE id = $1",
    )
    .bind(id)
    .bind(s.lrn)
    .bind(s.last_name)
    .bind(s.first_name)
    .bind(s.middle_name)
    .bind(s.suffix)
    .bind(s.sex)
    .bind(s.birthdate)
    .bind(s.address)
    .bind(s.email)
    .execute(tx)
    .await?;
    Ok(())
}

pub struct Contact<'a> {
    pub name: &'a str,
    pub relationship: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
}

/// Sets the guardian on this enrollment, and on the student's others with the same guardian email.
pub async fn update_contact(
    tx: &mut PgConnection,
    id: i64,
    old_email: &str,
    c: &Contact<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE enrollments SET guardian_name = $3, guardian_relationship = $4, guardian_email = $5, guardian_phone = $6 \
         WHERE id = $1 OR (guardian_email = $2 AND student_id = (SELECT student_id FROM enrollments WHERE id = $1))",
    )
    .bind(id)
    .bind(old_email)
    .bind(c.name)
    .bind(c.relationship)
    .bind(c.email)
    .bind(c.phone)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn set_previous_school(tx: &mut PgConnection, id: i64, school: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE enrollments SET previous_school = $2 WHERE id = $1")
        .bind(id)
        .bind(school)
        .execute(tx)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct Guardian {
    pub id: i64,
    /// Has no other role, such as a teacher whose child studies here.
    pub only_parent: bool,
}

/// The guardian account of the student that goes by this email.
pub async fn guardian_by_email(
    tx: &mut PgConnection,
    student_id: i64,
    email: &str,
) -> sqlx::Result<Option<Guardian>> {
    sqlx::query_as(
        "SELECT u.id, NOT EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id \
         WHERE ur.user_id = u.id AND r.key <> 'parent') AS only_parent FROM users u \
         JOIN student_guardians g ON g.user_id = u.id WHERE g.student_id = $1 AND u.email = $2",
    )
    .bind(student_id)
    .bind(email)
    .fetch_optional(tx)
    .await
}

pub async fn unlink_guardian(
    tx: &mut PgConnection,
    student_id: i64,
    user_id: i64,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM student_guardians WHERE student_id = $1 AND user_id = $2")
        .bind(student_id)
        .bind(user_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Follows a guardian account to its new email on the enrollments of all its children.
pub async fn move_guardian_email(
    tx: &mut PgConnection,
    user_id: i64,
    old: &str,
    new: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE enrollments SET guardian_email = $3 WHERE guardian_email = $2 \
         AND student_id IN (SELECT student_id FROM student_guardians WHERE user_id = $1)",
    )
    .bind(user_id)
    .bind(old)
    .bind(new)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn place(tx: &mut PgConnection, id: i64, section_id: i64, by: i64) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE enrollments SET status = 'registered', section_id = $2, decided_by = $3, decided_at = now(), \
         upload_token_hash = NULL WHERE id = $1",
    )
    .bind(id)
    .bind(section_id)
    .bind(by)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn guardian_ids(db: &PgPool, student_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar("SELECT user_id FROM student_guardians WHERE student_id = $1")
        .bind(student_id)
        .fetch_all(db)
        .await
}

#[derive(sqlx::FromRow)]
pub struct Dropped {
    pub id: i64,
    pub student_id: i64,
    pub student_name: String,
    pub school_year: String,
    pub guardian_email: String,
}

/// Drops everyone still Registered after their school year's enrollment period closed.
/// A payment waiting for verification holds the slot until the Cashier decides.
pub async fn drop_overdue(db: &PgPool) -> sqlx::Result<Vec<Dropped>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE enrollments e SET status = 'dropped', decided_at = now(), decided_by = NULL \
         FROM school_years y, students s WHERE y.id = e.school_year_id AND s.id = e.student_id \
         AND e.status = 'registered' AND y.enrollment_closes_on < {TODAY} \
         AND NOT EXISTS (SELECT 1 FROM payments p WHERE p.enrollment_id = e.id AND p.status = 'pending') \
         RETURNING e.id, e.student_id, s.first_name || ' ' || s.last_name AS student_name, y.name AS school_year, e.guardian_email"
    )))
    .fetch_all(db)
    .await
}

pub async fn class_list(db: &PgPool, section_id: i64) -> sqlx::Result<Vec<ClassListRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id AS enrollment_id, s.student_number, s.lrn, {NAME} AS name, s.sex, e.status \
         FROM enrollments e JOIN students s ON s.id = e.student_id \
         WHERE e.section_id = $1 AND e.status IN ('registered', 'enrolled') ORDER BY s.sex DESC, s.last_name, s.first_name"
    )))
    .bind(section_id)
    .fetch_all(db)
    .await
}

// Student and parent portal

#[derive(sqlx::FromRow)]
pub struct Mine {
    pub id: i64,
    pub name: String,
    pub student_number: Option<String>,
}

/// The student the user is, or the children the user is a guardian of.
pub async fn my_students(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Mine>> {
    sqlx::query_as(
        "SELECT s.id, s.first_name || ' ' || s.last_name AS name, s.student_number FROM students s \
         WHERE s.user_id = $1 OR EXISTS (SELECT 1 FROM student_guardians g WHERE g.student_id = s.id AND g.user_id = $1) \
         ORDER BY s.birthdate",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Enrollments of these students, the newest school year first.
pub async fn student_enrollments(
    db: &PgPool,
    student_ids: &[i64],
) -> sqlx::Result<Vec<MyEnrollment>> {
    sqlx::query_as(
        "SELECT e.id, e.student_id, e.school_year_id, e.grade_level_id, y.name AS school_year, g.name AS grade_level, e.strand, sec.name AS section, e.status, \
         e.rejection_reason FROM enrollments e JOIN school_years y ON y.id = e.school_year_id \
         JOIN grade_levels g ON g.id = e.grade_level_id LEFT JOIN sections sec ON sec.id = e.section_id \
         WHERE e.student_id = ANY($1) ORDER BY y.starts_on DESC, e.submitted_at DESC",
    )
    .bind(student_ids)
    .fetch_all(db)
    .await
}

#[derive(sqlx::FromRow)]
pub struct LastEnrolled {
    pub grade_level_id: i32,
    pub strand: Option<String>,
    pub previous_school: String,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_email: String,
    pub guardian_phone: String,
}

pub async fn last_enrolled(db: &PgPool, student_id: i64) -> sqlx::Result<Option<LastEnrolled>> {
    sqlx::query_as(
        "SELECT e.grade_level_id, e.strand, e.previous_school, e.guardian_name, e.guardian_relationship, \
         e.guardian_email, e.guardian_phone FROM enrollments e JOIN school_years y ON y.id = e.school_year_id \
         WHERE e.student_id = $1 AND e.status = 'enrolled' ORDER BY y.starts_on DESC LIMIT 1",
    )
    .bind(student_id)
    .fetch_optional(db)
    .await
}

pub async fn has_active_enrollment(
    db: &PgPool,
    student_id: i64,
    school_year_id: i64,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM enrollments WHERE student_id = $1 AND school_year_id = $2 \
         AND status NOT IN ('rejected', 'dropped', 'withdrawn'))",
    )
    .bind(student_id)
    .bind(school_year_id)
    .fetch_one(db)
    .await
}
