use chrono::NaiveDate;
use sqlx::{PgConnection, PgPool};

use crate::{dto::academics as dto, models::academics::*};

const NAME: &str = "s.last_name || ', ' || s.first_name || CASE WHEN s.middle_name = '' THEN '' ELSE ' ' || s.middle_name END \
     || CASE WHEN s.suffix = '' THEN '' ELSE ' ' || s.suffix END";

const CLASS: &str = "SELECT o.id AS offering_id, sec.school_year_id, y.name AS school_year, y.periods, sec.id AS section_id, \
     sec.name AS section, sec.grade_level_id, g.name AS grade_level, sub.code AS subject_code, sub.name AS subject_name, \
     sub.grading_group, o.semester, o.teacher_id, t.full_name AS teacher, sec.adviser_id, \
     gr.passing_initial, gw.ww AS weight_ww, gw.pt AS weight_pt, gw.qa AS weight_qa \
     FROM class_offerings o JOIN sections sec ON sec.id = o.section_id JOIN school_years y ON y.id = sec.school_year_id \
     JOIN grade_levels g ON g.id = sec.grade_level_id JOIN subjects sub ON sub.id = o.subject_id \
     JOIN grading_rules gr ON gr.id = y.grading_rules_id \
     JOIN grading_weights gw ON gw.rules_id = gr.id AND gw.grading_group = sub.grading_group \
     LEFT JOIN users t ON t.id = o.teacher_id";

pub async fn class(db: &PgPool, offering_id: i64) -> sqlx::Result<Option<Class>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{CLASS} WHERE o.id = $1")))
        .bind(offering_id)
        .fetch_optional(db)
        .await
}

const SHEET: &str = "SELECT id, ww_max, pt_max, qa_max, status, returned_reason, submitted_at, locked_at, released_at \
     FROM grade_sheets";

pub async fn sheet(db: &PgPool, offering_id: i64, quarter: i16) -> sqlx::Result<Option<Sheet>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SHEET} WHERE offering_id = $1 AND quarter = $2"
    )))
    .bind(offering_id)
    .bind(quarter)
    .fetch_optional(db)
    .await
}

pub async fn lock_sheet(
    tx: &mut PgConnection,
    offering_id: i64,
    quarter: i16,
) -> sqlx::Result<Option<Sheet>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SHEET} WHERE offering_id = $1 AND quarter = $2 FOR UPDATE"
    )))
    .bind(offering_id)
    .bind(quarter)
    .fetch_optional(tx)
    .await
}

/// Enrolled learners of the class's section, with their entries for the sheet.
/// Someone who moved here keeps the grade submitted in the former section.
pub async fn sheet_rows(
    db: &PgPool,
    section_id: i64,
    sheet_id: Option<i64>,
    offering_id: i64,
    quarter: i16,
) -> sqlx::Result<Vec<SheetRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id AS enrollment_id, s.student_number, {NAME} AS name, s.sex, ge.ww, ge.pt, ge.qa, \
         ge.initial_grade, ge.grade, c.grade AS carried_grade, c.section AS carried_from \
         FROM enrollments e JOIN students s ON s.id = e.student_id \
         LEFT JOIN grade_entries ge ON ge.enrollment_id = e.id AND ge.sheet_id = $2 \
         LEFT JOIN LATERAL (SELECT x.grade, sec.name AS section FROM grade_entries x JOIN grade_sheets gs ON gs.id = x.sheet_id \
          JOIN class_offerings old ON old.id = gs.offering_id JOIN sections sec ON sec.id = old.section_id \
          JOIN class_offerings o ON o.id = $3 \
          WHERE x.enrollment_id = e.id AND x.grade IS NOT NULL AND gs.quarter = $4 AND gs.status <> 'draft' AND old.id <> o.id \
          AND old.subject_id = o.subject_id AND old.semester IS NOT DISTINCT FROM o.semester \
          ORDER BY gs.submitted_at DESC NULLS LAST LIMIT 1) c ON ge.grade IS NULL \
         WHERE e.section_id = $1 AND e.status = 'enrolled' ORDER BY s.sex DESC, s.last_name, s.first_name"
    )))
    .bind(section_id)
    .bind(sheet_id)
    .bind(offering_id)
    .bind(quarter)
    .fetch_all(db)
    .await
}

/// Enrollments enrolled in the section, to check submitted ids against.
pub async fn enrolled_ids(db: &PgPool, section_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar("SELECT id FROM enrollments WHERE section_id = $1 AND status = 'enrolled'")
        .bind(section_id)
        .fetch_all(db)
        .await
}

/// The activities of a class record with their scores, in order.
pub async fn activities(db: &PgPool, sheet_id: i64) -> sqlx::Result<Vec<dto::Activity>> {
    let rows: Vec<(i64, String, String, i32)> = sqlx::query_as(
        "SELECT id, component, title, max_score FROM grade_activities WHERE sheet_id = $1 ORDER BY component DESC, position",
    )
    .bind(sheet_id)
    .fetch_all(db)
    .await?;
    let scores: Vec<dto::ActivityScore> = sqlx::query_as(
        "SELECT s.activity_id, s.enrollment_id, s.score FROM activity_scores s \
         JOIN grade_activities a ON a.id = s.activity_id WHERE a.sheet_id = $1",
    )
    .bind(sheet_id)
    .fetch_all(db)
    .await?;
    let mut by_activity: std::collections::HashMap<i64, Vec<dto::ActivityScore>> =
        Default::default();
    for s in scores {
        by_activity.entry(s.activity_id).or_default().push(s);
    }
    Ok(rows
        .into_iter()
        .map(|(id, component, title, max_score)| dto::Activity {
            component,
            title,
            max_score,
            scores: by_activity.remove(&id).unwrap_or_default(),
        })
        .collect())
}

/// Replaces the activities of a class record and their scores.
pub async fn replace_activities(
    tx: &mut PgConnection,
    sheet_id: i64,
    activities: &[dto::Activity],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM grade_activities WHERE sheet_id = $1")
        .bind(sheet_id)
        .execute(&mut *tx)
        .await?;
    for (position, a) in activities.iter().enumerate() {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO grade_activities (sheet_id, component, position, title, max_score) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(sheet_id)
        .bind(&a.component)
        .bind(position as i16)
        .bind(a.title.trim())
        .bind(a.max_score)
        .fetch_one(&mut *tx)
        .await?;
        let (learners, scores): (Vec<i64>, Vec<i32>) =
            a.scores.iter().map(|s| (s.enrollment_id, s.score)).unzip();
        sqlx::query(
            "INSERT INTO activity_scores (activity_id, enrollment_id, score) SELECT $1, * FROM unnest($2::bigint[], $3::int[])",
        )
        .bind(id)
        .bind(learners)
        .bind(scores)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

pub async fn upsert_sheet(
    tx: &mut PgConnection,
    offering_id: i64,
    quarter: i16,
    max: [i32; 3],
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO grade_sheets (offering_id, quarter, ww_max, pt_max, qa_max) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (offering_id, quarter) DO UPDATE SET ww_max = $3, pt_max = $4, qa_max = $5 RETURNING id",
    )
    .bind(offering_id)
    .bind(quarter)
    .bind(max[0])
    .bind(max[1])
    .bind(max[2])
    .fetch_one(tx)
    .await
}

pub async fn upsert_entry(
    tx: &mut PgConnection,
    sheet_id: i64,
    enrollment_id: i64,
    scores: [Option<i32>; 3],
    computed: Option<(i32, i16)>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO grade_entries (sheet_id, enrollment_id, ww, pt, qa, initial_grade, grade) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (sheet_id, enrollment_id) \
         DO UPDATE SET ww = $3, pt = $4, qa = $5, initial_grade = $6, grade = $7",
    )
    .bind(sheet_id)
    .bind(enrollment_id)
    .bind(scores[0])
    .bind(scores[1])
    .bind(scores[2])
    .bind(computed.map(|c| c.0))
    .bind(computed.map(|c| c.1))
    .execute(tx)
    .await?;
    Ok(())
}

/// Moves a sheet between statuses, stamping who did it. Returns false if it
/// was not in one of the `from` statuses.
pub async fn set_status(
    db: &PgPool,
    sheet_id: i64,
    from: &[&str],
    to: &str,
    by: i64,
    reason: &str,
) -> sqlx::Result<bool> {
    // Every statement uses all five parameters, so Postgres can type them.
    let stamp = match to {
        "submitted" => "submitted_at = now(), submitted_by = $3, returned_reason = $5",
        "locked" => "locked_at = now(), locked_by = $3, returned_reason = $5",
        _ => {
            "returned_reason = $5, locked_at = NULL, locked_by = NULL, released_at = NULL, released_by = NULL"
        }
    };
    let done = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE grade_sheets SET status = $2, {stamp} WHERE id = $1 AND status = ANY($4) AND $3::bigint IS NOT NULL"
    )))
    .bind(sheet_id)
    .bind(to)
    .bind(by)
    .bind(from)
    .bind(reason)
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Every graded class of the school year for the quarter, with its sheet if started.
pub async fn sheets(
    db: &PgPool,
    school_year_id: i64,
    quarter: i16,
    status: &str,
) -> sqlx::Result<Vec<SheetSummary>> {
    sqlx::query_as(
        "SELECT o.id AS offering_id, sec.name AS section, g.name AS grade_level, sub.code AS subject_code, \
         sub.name AS subject_name, t.full_name AS teacher, o.semester, gs.status, gs.submitted_at, \
         (SELECT count(*) FROM enrollments e WHERE e.section_id = sec.id AND e.status = 'enrolled') AS students, \
         (SELECT count(*) FROM enrollments e WHERE e.section_id = sec.id AND e.status = 'enrolled' AND EXISTS ( \
          SELECT 1 FROM grade_entries ge JOIN grade_sheets x ON x.id = ge.sheet_id JOIN class_offerings xo ON xo.id = x.offering_id \
          WHERE ge.enrollment_id = e.id AND ge.grade IS NOT NULL AND x.quarter = $2 AND (x.id = gs.id OR (x.status <> 'draft' \
          AND xo.subject_id = o.subject_id AND xo.semester IS NOT DISTINCT FROM o.semester)))) AS graded \
         FROM class_offerings o JOIN sections sec ON sec.id = o.section_id JOIN school_years y ON y.id = sec.school_year_id \
         JOIN grade_levels g ON g.id = sec.grade_level_id JOIN subjects sub ON sub.id = o.subject_id LEFT JOIN users t ON t.id = o.teacher_id \
         LEFT JOIN grade_sheets gs ON gs.offering_id = o.id AND gs.quarter = $2 \
         WHERE sec.school_year_id = $1 AND sec.grade_level_id > 0 \
         AND (o.semester IS NULL OR o.semester = CASE WHEN y.periods = 4 THEN ($2 + 1) / 2 ELSE $2 END) \
         AND ($3 = '' OR coalesce(gs.status, 'not_started') = $3) \
         ORDER BY sec.grade_level_id, sec.name, sub.code",
    )
    .bind(school_year_id)
    .bind(quarter)
    .bind(status)
    .fetch_all(db)
    .await
}

/// Releases every locked sheet of the quarter. Returns the enrollments whose grades changed.
pub async fn release(
    db: &PgPool,
    school_year_id: i64,
    quarter: i16,
    by: i64,
) -> sqlx::Result<(u64, Vec<i64>)> {
    let mut tx = db.begin().await?;
    let sheets: Vec<i64> = sqlx::query_scalar(
        "UPDATE grade_sheets gs SET status = 'released', released_at = now(), released_by = $3 \
         FROM class_offerings o, sections sec WHERE o.id = gs.offering_id AND sec.id = o.section_id \
         AND sec.school_year_id = $1 AND gs.quarter = $2 AND gs.status = 'locked' RETURNING gs.id",
    )
    .bind(school_year_id)
    .bind(quarter)
    .bind(by)
    .fetch_all(&mut *tx)
    .await?;
    let enrollments = sqlx::query_scalar(
        "SELECT DISTINCT ge.enrollment_id FROM grade_entries ge JOIN enrollments e ON e.id = ge.enrollment_id \
         WHERE ge.sheet_id = ANY($1) AND e.status = 'enrolled'",
    )
    .bind(&sheets)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((sheets.len() as u64, enrollments))
}

// Faculty

pub async fn my_classes(
    db: &PgPool,
    teacher_id: i64,
    school_year_id: i64,
) -> sqlx::Result<Vec<MyClassRow>> {
    sqlx::query_as(
        "SELECT o.id AS offering_id, sub.code AS subject_code, sub.name AS subject_name, sec.id AS section_id, \
         sec.name AS section, sec.grade_level_id, g.name AS grade_level, o.semester, \
         (SELECT count(*) FROM enrollments e WHERE e.section_id = sec.id AND e.status = 'enrolled') AS students, \
         coalesce(array_agg(gs.status ORDER BY gs.quarter) FILTER (WHERE gs.id IS NOT NULL), '{}') AS statuses, \
         coalesce(array_agg(gs.quarter ORDER BY gs.quarter) FILTER (WHERE gs.id IS NOT NULL), '{}') AS quarters \
         FROM class_offerings o JOIN sections sec ON sec.id = o.section_id JOIN grade_levels g ON g.id = sec.grade_level_id \
         JOIN subjects sub ON sub.id = o.subject_id LEFT JOIN grade_sheets gs ON gs.offering_id = o.id \
         WHERE o.teacher_id = $1 AND sec.school_year_id = $2 \
         GROUP BY o.id, sub.code, sub.name, sec.id, sec.name, sec.grade_level_id, g.name, o.semester \
         ORDER BY o.semester NULLS FIRST, sec.grade_level_id, sec.name, sub.code",
    )
    .bind(teacher_id)
    .bind(school_year_id)
    .fetch_all(db)
    .await
}

pub async fn advisory(
    db: &PgPool,
    adviser_id: i64,
    school_year_id: i64,
) -> sqlx::Result<Vec<Advisory>> {
    sqlx::query_as(
        "SELECT sec.id AS section_id, sec.name AS section, g.id AS grade_level_id, g.name AS grade_level, \
         (SELECT count(*) FROM enrollments e WHERE e.section_id = sec.id AND e.status = 'enrolled') AS students \
         FROM sections sec JOIN grade_levels g ON g.id = sec.grade_level_id \
         WHERE sec.adviser_id = $1 AND sec.school_year_id = $2 ORDER BY sec.grade_level_id, sec.name",
    )
    .bind(adviser_id)
    .bind(school_year_id)
    .fetch_all(db)
    .await
}

// Attendance

pub async fn section(db: &PgPool, id: i64) -> sqlx::Result<Option<SectionInfo>> {
    sqlx::query_as(
        "SELECT sec.id, sec.name, g.name AS grade_level, y.name AS school_year, y.starts_on, y.ends_on, \
         sec.adviser_id, u.full_name AS adviser FROM sections sec JOIN grade_levels g ON g.id = sec.grade_level_id \
         JOIN school_years y ON y.id = sec.school_year_id LEFT JOIN users u ON u.id = sec.adviser_id WHERE sec.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// The section's learners with the day's marks: those of one class, or the adviser's daily record.
pub async fn attendance(
    db: &PgPool,
    section_id: i64,
    offering_id: Option<i64>,
    day: NaiveDate,
) -> sqlx::Result<Vec<AttendanceRow>> {
    let marks = if offering_id.is_some() {
        "class_attendance a ON a.offering_id = $3 AND"
    } else {
        "student_attendance a ON $3::bigint IS NULL AND"
    };
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id AS enrollment_id, s.student_number, s.lrn, {NAME} AS name, s.sex, a.status \
         FROM enrollments e JOIN students s ON s.id = e.student_id \
         LEFT JOIN {marks} a.enrollment_id = e.id AND a.day = $2 \
         WHERE e.section_id = $1 AND e.status = 'enrolled' ORDER BY s.sex DESC, s.last_name, s.first_name"
    )))
    .bind(section_id)
    .bind(day)
    .bind(offering_id)
    .fetch_all(db)
    .await
}

/// What the subject teachers of the section marked on the day.
pub async fn class_marks(
    db: &PgPool,
    section_id: i64,
    day: NaiveDate,
) -> sqlx::Result<Vec<ClassMark>> {
    sqlx::query_as(
        "SELECT a.offering_id, a.enrollment_id, sub.name AS subject_name, a.status FROM class_attendance a \
         JOIN class_offerings o ON o.id = a.offering_id JOIN subjects sub ON sub.id = o.subject_id \
         WHERE o.section_id = $1 AND a.day = $2 ORDER BY sub.name, o.id",
    )
    .bind(section_id)
    .bind(day)
    .fetch_all(db)
    .await
}

/// Marks a learner in one class, or in the adviser's daily record.
pub async fn mark(
    tx: &mut PgConnection,
    offering_id: Option<i64>,
    enrollment_id: i64,
    day: NaiveDate,
    status: &str,
    by: i64,
) -> sqlx::Result<()> {
    let query = match offering_id {
        Some(offering_id) => sqlx::query(
            "INSERT INTO class_attendance (enrollment_id, day, status, recorded_by, offering_id) VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (offering_id, enrollment_id, day) DO UPDATE SET status = $3, recorded_by = $4, recorded_at = now()",
        )
        .bind(enrollment_id)
        .bind(day)
        .bind(status)
        .bind(by)
        .bind(offering_id),
        None => sqlx::query(
            "INSERT INTO student_attendance (enrollment_id, day, status, recorded_by) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (enrollment_id, day) DO UPDATE SET status = $3, recorded_by = $4, recorded_at = now()",
        )
        .bind(enrollment_id)
        .bind(day)
        .bind(status)
        .bind(by),
    };
    query.execute(tx).await?;
    Ok(())
}

pub async fn mapping(db: &PgPool, source: &str) -> sqlx::Result<Option<serde_json::Value>> {
    sqlx::query_scalar("SELECT mapping FROM csv_mappings WHERE source = $1")
        .bind(source)
        .fetch_optional(db)
        .await
}

pub async fn save_mapping(
    tx: &mut PgConnection,
    source: &str,
    mapping: &serde_json::Value,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO csv_mappings (source, mapping) VALUES ($1, $2) \
         ON CONFLICT (source) DO UPDATE SET mapping = $2, updated_at = now()",
    )
    .bind(source)
    .bind(mapping)
    .execute(tx)
    .await?;
    Ok(())
}

// Printed records

pub async fn record_student(db: &PgPool, id: i64) -> sqlx::Result<Option<RecordStudent>> {
    sqlx::query_as(
        "SELECT s.id, s.last_name, s.first_name, s.middle_name, s.suffix, s.sex, s.birthdate, s.lrn, s.student_number, s.address, \
         coalesce((SELECT e.previous_school FROM enrollments e WHERE e.student_id = s.id AND e.previous_school <> '' \
          ORDER BY e.submitted_at LIMIT 1), '') AS previous_school, \
         (SELECT y.name FROM enrollments e JOIN school_years y ON y.id = e.school_year_id WHERE e.student_id = s.id \
          AND e.status IN ('enrolled', 'withdrawn') ORDER BY y.starts_on LIMIT 1) AS first_enrolled \
         FROM students s WHERE s.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// The enrollments that make up a student's record, the earliest school year first.
pub async fn record_enrollments(db: &PgPool, student_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT e.id FROM enrollments e JOIN school_years y ON y.id = e.school_year_id \
         WHERE e.student_id = $1 AND e.status IN ('enrolled', 'withdrawn') AND e.section_id IS NOT NULL ORDER BY y.starts_on",
    )
    .bind(student_id)
    .fetch_all(db)
    .await
}

// Report card

pub async fn learner(db: &PgPool, enrollment_id: i64) -> sqlx::Result<Option<Learner>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id AS enrollment_id, {NAME} AS name, s.lrn, s.student_number, s.sex, s.birthdate, \
         e.grade_level_id, g.name AS grade_level, e.strand, sec.id AS section_id, sec.name AS section, \
         sec.adviser_id, u.full_name AS adviser, y.name AS school_year, y.periods, e.status \
         FROM enrollments e JOIN students s ON s.id = e.student_id JOIN grade_levels g ON g.id = e.grade_level_id \
         JOIN school_years y ON y.id = e.school_year_id LEFT JOIN sections sec ON sec.id = e.section_id \
         LEFT JOIN users u ON u.id = sec.adviser_id WHERE e.id = $1"
    )))
    .bind(enrollment_id)
    .fetch_optional(db)
    .await
}

/// The section's subjects with the learner's quarterly grades from sheets in `statuses`.
/// Grades from a section the learner moved out of count too, matched by subject.
pub async fn grades(
    db: &PgPool,
    enrollment_id: i64,
    section_id: i64,
    statuses: &[&str],
) -> sqlx::Result<Vec<GradeRow>> {
    sqlx::query_as(
        "SELECT o.id AS offering_id, sub.id AS subject_id, w.id AS whole_id, w.code AS whole_code, w.name AS whole_name, \
         sub.code AS subject_code, sub.name AS subject_name, o.semester, \
         q.quarter, q.grade FROM class_offerings o JOIN subjects sub ON sub.id = o.subject_id \
         LEFT JOIN subjects w ON w.id = sub.part_of \
         LEFT JOIN LATERAL (SELECT DISTINCT ON (gs.quarter) gs.quarter, ge.grade FROM grade_entries ge \
          JOIN grade_sheets gs ON gs.id = ge.sheet_id JOIN class_offerings x ON x.id = gs.offering_id \
          WHERE ge.enrollment_id = $1 AND ge.grade IS NOT NULL AND gs.status = ANY($3) \
          AND x.subject_id = o.subject_id AND x.semester IS NOT DISTINCT FROM o.semester \
          ORDER BY gs.quarter, (x.id = o.id) DESC, gs.submitted_at DESC NULLS LAST) q ON true \
         WHERE o.section_id = $2 ORDER BY o.semester NULLS FIRST, o.id, q.quarter",
    )
    .bind(enrollment_id)
    .bind(section_id)
    .bind(statuses)
    .fetch_all(db)
    .await
}

/// Per month: the section's school days (days attendance was taken) and the learner's record.
/// Late counts as present; excused counts as absent, as on the SF9.
pub async fn attendance_months(
    db: &PgPool,
    enrollment_id: i64,
    section_id: i64,
) -> sqlx::Result<Vec<AttendanceMonth>> {
    sqlx::query_as(
        "SELECT to_char(d.month, 'YYYY-MM') AS month, d.school_days, \
         count(a.day) FILTER (WHERE a.status IN ('present', 'late')) AS present, \
         count(a.day) FILTER (WHERE a.status IN ('absent', 'excused')) AS absent, \
         count(a.day) FILTER (WHERE a.status = 'late') AS late \
         FROM (SELECT date_trunc('month', a.day) AS month, count(DISTINCT a.day) AS school_days \
               FROM student_attendance a JOIN enrollments e ON e.id = a.enrollment_id \
               WHERE e.section_id = $2 GROUP BY 1) d \
         LEFT JOIN student_attendance a ON a.enrollment_id = $1 AND date_trunc('month', a.day) = d.month \
         GROUP BY d.month, d.school_days ORDER BY d.month",
    )
    .bind(enrollment_id)
    .bind(section_id)
    .fetch_all(db)
    .await
}
