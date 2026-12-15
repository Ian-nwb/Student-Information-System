use sqlx::PgPool;

use crate::{
    dto::lms as dto,
    models::lms::{ClassRow, Post},
};

/// A student belongs to a class while enrolled in its section.
const IN_CLASS: &str = "EXISTS (SELECT 1 FROM enrollments e JOIN students s ON s.id = e.student_id \
     WHERE e.section_id = o.section_id AND e.status = 'enrolled' AND s.user_id = $1)";

/// Classes of the current school year the user teaches or studies in, or all of them.
pub async fn classes(db: &PgPool, user_id: i64, all: bool) -> sqlx::Result<Vec<ClassRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT o.id AS offering_id, sub.code AS subject_code, sub.name AS subject_name, sec.name AS section, \
         g.name AS grade_level, o.semester, t.full_name AS teacher, count(p.id) AS posts, max(p.created_at) AS last_post_at \
         FROM class_offerings o JOIN sections sec ON sec.id = o.section_id JOIN school_years y ON y.id = sec.school_year_id \
         JOIN grade_levels g ON g.id = sec.grade_level_id JOIN subjects sub ON sub.id = o.subject_id \
         LEFT JOIN users t ON t.id = o.teacher_id LEFT JOIN lms_posts p ON p.offering_id = o.id \
         WHERE y.is_current AND ($2 OR o.teacher_id = $1 OR {IN_CLASS}) \
         GROUP BY o.id, sub.id, sec.id, g.id, t.full_name ORDER BY sec.grade_level_id, sec.name, o.semester NULLS FIRST, sub.name"
    )))
    .bind(user_id)
    .bind(all)
    .fetch_all(db)
    .await
}

pub async fn is_student_of(db: &PgPool, user_id: i64, offering_id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM class_offerings o WHERE o.id = $2 AND {IN_CLASS})"
    )))
    .bind(user_id)
    .bind(offering_id)
    .fetch_one(db)
    .await
}

const POST: &str = "SELECT p.id, p.offering_id, p.author_id, u.full_name AS author, p.title, p.body, p.link, p.file_id, \
     p.file_name, p.created_at, p.edited_at, \
     p.email_to, p.email_grades, p.email_total, p.email_sent, p.email_done FROM lms_posts p JOIN users u ON u.id = p.author_id";

/// Posts of a class, or of the whole school without one. Newest first.
pub async fn posts(db: &PgPool, offering_id: Option<i64>) -> sqlx::Result<Vec<Post>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{POST} WHERE p.offering_id IS NOT DISTINCT FROM $1 ORDER BY p.created_at DESC LIMIT 200"
    )))
    .bind(offering_id)
    .fetch_all(db)
    .await
}

pub async fn post(db: &PgPool, id: i64) -> sqlx::Result<Option<Post>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{POST} WHERE p.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn insert(
    db: &PgPool,
    offering_id: Option<i64>,
    author_id: i64,
    p: &dto::Post,
    file: Option<(i64, &str)>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO lms_posts (offering_id, author_id, title, body, link, file_id, file_name) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(offering_id)
    .bind(author_id)
    .bind(p.title.trim())
    .bind(p.body.trim())
    .bind(p.link.trim())
    .bind(file.map(|f| f.0))
    .bind(file.map_or("", |f| f.1))
    .fetch_one(db)
    .await
}

pub async fn update(db: &PgPool, id: i64, p: &dto::Post) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE lms_posts SET title = $2, body = $3, link = $4, edited_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(p.title.trim())
    .bind(p.body.trim())
    .bind(p.link.trim())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM lms_posts WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Tells a class, or every active user, about a post.
pub async fn notify(
    db: &PgPool,
    offering_id: Option<i64>,
    except: i64,
    title: &str,
    body: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO notifications (user_id, title, body) SELECT u.id, $3, $4 FROM users u WHERE u.active AND u.id <> $2 \
         AND ($1 IS NULL OR EXISTS (SELECT 1 FROM class_offerings o JOIN enrollments e ON e.section_id = o.section_id \
         JOIN students s ON s.id = e.student_id WHERE o.id = $1 AND e.status = 'enrolled' AND s.user_id = u.id))",
    )
    .bind(offering_id)
    .bind(except)
    .bind(title)
    .bind(body)
    .execute(db)
    .await?;
    Ok(())
}

/// Who a school announcement can be emailed to.
pub const GROUPS: [&str; 3] = ["families", "students", "staff"];

/// Distinct addresses of the chosen groups. Families and students are those of learners
/// registered or enrolled this school year, in the chosen grade levels or all of them.
pub async fn email_addresses(
    db: &PgPool,
    groups: &[String],
    grades: &[i32],
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "WITH learners AS (SELECT e.student_id, e.guardian_email FROM enrollments e \
           JOIN school_years y ON y.id = e.school_year_id AND y.is_current \
           WHERE e.status IN ('registered', 'enrolled') AND (cardinality($2::int[]) = 0 OR e.grade_level_id = ANY($2))), \
         found AS ( \
           SELECT l.guardian_email AS email FROM learners l WHERE 'families' = ANY($1) \
           UNION SELECT u.email FROM learners l JOIN student_guardians g ON g.student_id = l.student_id \
             JOIN users u ON u.id = g.user_id AND u.active WHERE 'families' = ANY($1) \
           UNION SELECT coalesce(nullif(u.email, ''), s.email) FROM learners l JOIN students s ON s.id = l.student_id \
             LEFT JOIN users u ON u.id = s.user_id AND u.active WHERE 'students' = ANY($1) \
           UNION SELECT u.email FROM users u WHERE u.active AND 'staff' = ANY($1) AND EXISTS (SELECT 1 FROM user_roles ur \
             JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = u.id AND r.key NOT IN ('student', 'parent', 'superadmin'))) \
         SELECT DISTINCT lower(trim(email)) FROM found WHERE email LIKE '%_@_%' ORDER BY 1",
    )
    .bind(groups)
    .bind(grades)
    .fetch_all(db)
    .await
}

pub async fn email_planned(
    db: &PgPool,
    id: i64,
    groups: &[String],
    grades: &[i32],
    total: usize,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE lms_posts SET email_to = $2, email_grades = $3, email_total = $4, email_done = $4 = 0 WHERE id = $1")
        .bind(id)
        .bind(groups)
        .bind(grades)
        .bind(i32::try_from(total).unwrap_or(i32::MAX))
        .execute(db)
        .await?;
    Ok(())
}

pub async fn email_progress(db: &PgPool, id: i64, sent: i32, done: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE lms_posts SET email_sent = $2, email_done = $3 WHERE id = $1")
        .bind(id)
        .bind(sent)
        .bind(done)
        .execute(db)
        .await?;
    Ok(())
}
