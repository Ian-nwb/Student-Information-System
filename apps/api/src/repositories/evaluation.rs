use chrono::NaiveDate;
use sqlx::{PgConnection, PgPool};

use crate::{dto::evaluation as dto, models::evaluation::*};

const FORM: &str = "SELECT f.id, f.school_year_id, y.name AS school_year, f.title, f.semester, f.opens_on, f.closes_on, \
     (SELECT count(*) FROM evaluation_responses r WHERE r.form_id = f.id) AS responses \
     FROM evaluation_forms f JOIN school_years y ON y.id = f.school_year_id";

/// Who rates whom: enrolled students and the teachers of their section.
const PAIRS: &str = "SELECT DISTINCT f.id AS form_id, e.student_id, o.teacher_id, sub.name AS subject FROM evaluation_forms f \
     JOIN sections sec ON sec.school_year_id = f.school_year_id JOIN class_offerings o ON o.section_id = sec.id \
     AND o.teacher_id IS NOT NULL AND (f.semester IS NULL OR o.semester IS NULL OR o.semester = f.semester) \
     JOIN subjects sub ON sub.id = o.subject_id JOIN enrollments e ON e.section_id = sec.id AND e.status = 'enrolled'";

pub async fn forms(db: &PgPool) -> sqlx::Result<Vec<Form>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{FORM} ORDER BY f.opens_on DESC, f.id DESC"
    )))
    .fetch_all(db)
    .await
}

pub async fn form(db: &PgPool, id: i64) -> sqlx::Result<Option<Form>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{FORM} WHERE f.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn questions(db: &PgPool, form_id: i64) -> sqlx::Result<Vec<Question>> {
    sqlx::query_as("SELECT id, text FROM evaluation_questions WHERE form_id = $1 ORDER BY position")
        .bind(form_id)
        .fetch_all(db)
        .await
}

pub async fn insert(
    tx: &mut PgConnection,
    school_year_id: i64,
    f: &dto::Form,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO evaluation_forms (school_year_id, title, semester, opens_on, closes_on) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(school_year_id)
    .bind(f.title.trim())
    .bind(f.semester)
    .bind(f.opens_on)
    .bind(f.closes_on)
    .fetch_one(tx)
    .await
}

/// Waits for students who are answering, then returns whether anyone has.
pub async fn lock(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<bool>> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT id FROM evaluation_forms WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    if found.is_none() {
        return Ok(None);
    }
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM evaluation_responses WHERE form_id = $1)")
        .bind(id)
        .fetch_one(tx)
        .await
        .map(Some)
}

pub async fn update(tx: &mut PgConnection, id: i64, f: &dto::Form) -> sqlx::Result<()> {
    sqlx::query("UPDATE evaluation_forms SET title = $2, semester = $3, opens_on = $4, closes_on = $5 WHERE id = $1")
        .bind(id)
        .bind(f.title.trim())
        .bind(f.semester)
        .bind(f.opens_on)
        .bind(f.closes_on)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn set_questions(
    tx: &mut PgConnection,
    form_id: i64,
    texts: &[String],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM evaluation_questions WHERE form_id = $1")
        .bind(form_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO evaluation_questions (form_id, position, text) SELECT $1, n, t FROM unnest($2::text[]) WITH ORDINALITY AS q(t, n)",
    )
    .bind(form_id)
    .bind(texts)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn delete(tx: &mut PgConnection, id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM evaluation_forms WHERE id = $1")
        .bind(id)
        .execute(tx)
        .await?;
    Ok(())
}

// Students

pub async fn to_rate(db: &PgPool, user_id: i64, today: NaiveDate) -> sqlx::Result<Vec<ToRate>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT p.form_id, p.teacher_id, t.full_name AS teacher, string_agg(p.subject, ', ' ORDER BY p.subject) AS subjects, \
         EXISTS (SELECT 1 FROM evaluation_done d WHERE d.form_id = p.form_id AND d.student_id = p.student_id AND d.teacher_id = p.teacher_id) AS done \
         FROM ({PAIRS}) p JOIN evaluation_forms f ON f.id = p.form_id JOIN students s ON s.id = p.student_id \
         JOIN users t ON t.id = p.teacher_id WHERE s.user_id = $1 AND $2 BETWEEN f.opens_on AND f.closes_on \
         GROUP BY p.form_id, p.teacher_id, p.student_id, t.full_name ORDER BY p.form_id DESC, t.full_name"
    )))
    .bind(user_id)
    .bind(today)
    .fetch_all(db)
    .await
}

/// Marks the teacher as rated by the student of this account, holding the form against changes.
/// Fails on the primary key if it was done before.
pub async fn insert_done(
    tx: &mut PgConnection,
    form_id: i64,
    user_id: i64,
    teacher_id: i64,
) -> sqlx::Result<()> {
    sqlx::query("SELECT 1 FROM evaluation_forms WHERE id = $1 FOR SHARE")
        .bind(form_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO evaluation_done (form_id, student_id, teacher_id) SELECT $1, id, $3 FROM students WHERE user_id = $2")
        .bind(form_id)
        .bind(user_id)
        .bind(teacher_id)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn insert_response(
    tx: &mut PgConnection,
    form_id: i64,
    teacher_id: i64,
    r: &dto::Response,
) -> sqlx::Result<()> {
    let (questions, scores): (Vec<i64>, Vec<i16>) =
        r.answers.iter().map(|a| (a.question_id, a.score)).unzip();
    sqlx::query(
        "WITH r AS (INSERT INTO evaluation_responses (form_id, teacher_id, comment) VALUES ($1, $2, $3) RETURNING id) \
         INSERT INTO evaluation_answers (response_id, question_id, score) SELECT r.id, a.q, a.s FROM r, unnest($4::bigint[], $5::smallint[]) AS a(q, s)",
    )
    .bind(form_id)
    .bind(teacher_id)
    .bind(r.comment.trim())
    .bind(questions)
    .bind(scores)
    .execute(tx)
    .await?;
    Ok(())
}

// Results

/// Every teacher in a form, or one of them, with the average of all answers.
pub async fn results(
    db: &PgPool,
    form_id: i64,
    teacher_id: Option<i64>,
) -> sqlx::Result<Vec<TeacherResult>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT t.id AS teacher_id, t.full_name AS teacher, count(DISTINCT p.student_id) AS students, \
         (SELECT count(*) FROM evaluation_responses r WHERE r.form_id = $1 AND r.teacher_id = t.id) AS responses, \
         (SELECT avg(a.score)::float8 FROM evaluation_answers a JOIN evaluation_responses r ON r.id = a.response_id \
         WHERE r.form_id = $1 AND r.teacher_id = t.id) AS average \
         FROM ({PAIRS}) p JOIN users t ON t.id = p.teacher_id WHERE p.form_id = $1 AND ($2 IS NULL OR t.id = $2) \
         GROUP BY t.id ORDER BY t.full_name"
    )))
    .bind(form_id)
    .bind(teacher_id)
    .fetch_all(db)
    .await
}

pub async fn question_results(
    db: &PgPool,
    form_id: i64,
    teacher_id: i64,
) -> sqlx::Result<Vec<QuestionResult>> {
    sqlx::query_as(
        "SELECT q.text, avg(a.score)::float8 AS average, ARRAY[count(*) FILTER (WHERE a.score = 1), count(*) FILTER (WHERE a.score = 2), \
         count(*) FILTER (WHERE a.score = 3), count(*) FILTER (WHERE a.score = 4), count(*) FILTER (WHERE a.score = 5)] AS counts \
         FROM evaluation_questions q LEFT JOIN (evaluation_answers a JOIN evaluation_responses r ON r.id = a.response_id AND r.teacher_id = $2) \
         ON a.question_id = q.id WHERE q.form_id = $1 GROUP BY q.id ORDER BY q.position",
    )
    .bind(form_id)
    .bind(teacher_id)
    .fetch_all(db)
    .await
}

/// Comments in an order that says nothing about who wrote them.
pub async fn comments(db: &PgPool, form_id: i64, teacher_id: i64) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT comment FROM evaluation_responses WHERE form_id = $1 AND teacher_id = $2 AND comment <> '' ORDER BY id",
    )
    .bind(form_id)
    .bind(teacher_id)
    .fetch_all(db)
    .await
}

/// Tells students about forms that have opened, once per form.
pub async fn announce(db: &PgPool, today: NaiveDate) -> sqlx::Result<u64> {
    let done = sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH opened AS (UPDATE evaluation_forms SET announced = true WHERE NOT announced AND $1 BETWEEN opens_on AND closes_on \
         RETURNING id, title, closes_on) \
         INSERT INTO notifications (user_id, title, body) SELECT DISTINCT s.user_id, 'Faculty evaluation open', \
         o.title || ': rate your teachers until ' || to_char(o.closes_on, 'FMMonth FMDD, YYYY') || '. Your answers are anonymous.' \
         FROM opened o JOIN ({PAIRS}) p ON p.form_id = o.id JOIN students s ON s.id = p.student_id WHERE s.user_id IS NOT NULL"
    )))
    .bind(today)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}
