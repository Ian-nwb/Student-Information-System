use sqlx::{PgConnection, PgPool};

use crate::{dto::checklist::Skill, models::checklist::*};

/// Every skill on the lists now, for all preschool levels.
pub async fn items(db: &PgPool) -> sqlx::Result<Vec<Item>> {
    sqlx::query_as(
        "SELECT id, grade_level_id, area, skill, active FROM checklist_items WHERE active ORDER BY grade_level_id, position, id",
    )
    .fetch_all(db)
    .await
}

/// Replaces the list of a grade level. A skill that was already rated is only taken off the list.
pub async fn set_items(
    tx: &mut PgConnection,
    grade_level_id: i32,
    skills: &[Skill],
) -> sqlx::Result<()> {
    let kept: Vec<i64> = skills.iter().filter_map(|s| s.id).collect();
    sqlx::query(
        "DELETE FROM checklist_items i WHERE grade_level_id = $1 AND id <> ALL($2) \
         AND NOT EXISTS (SELECT 1 FROM checklist_ratings r WHERE r.item_id = i.id)",
    )
    .bind(grade_level_id)
    .bind(&kept)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE checklist_items SET active = false WHERE grade_level_id = $1 AND id <> ALL($2)",
    )
    .bind(grade_level_id)
    .bind(&kept)
    .execute(&mut *tx)
    .await?;
    for (position, s) in (1..).zip(skills) {
        let query = match s.id {
            Some(id) => sqlx::query(
                "UPDATE checklist_items SET area = $2, skill = $3, position = $4 WHERE grade_level_id = $1 AND id = $5 AND active",
            )
            .bind(grade_level_id)
            .bind(s.area.trim())
            .bind(s.skill.trim())
            .bind(position)
            .bind(id),
            None => sqlx::query(
                "INSERT INTO checklist_items (grade_level_id, area, skill, position) VALUES ($1, $2, $3, $4)",
            )
            .bind(grade_level_id)
            .bind(s.area.trim())
            .bind(s.skill.trim())
            .bind(position),
        };
        query.execute(&mut *tx).await?;
    }
    Ok(())
}

pub async fn section(db: &PgPool, id: i64) -> sqlx::Result<Option<ChecklistSection>> {
    sqlx::query_as(
        "SELECT s.id, s.name, s.grade_level_id, g.name AS grade_level, y.name AS school_year, y.periods, s.adviser_id, \
         u.full_name AS adviser FROM sections s JOIN grade_levels g ON g.id = s.grade_level_id \
         JOIN school_years y ON y.id = s.school_year_id LEFT JOIN users u ON u.id = s.adviser_id WHERE s.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn state(db: &PgPool, section_id: i64, period: i16) -> sqlx::Result<Option<State>> {
    sqlx::query_as(
        "SELECT status, returned_reason FROM checklists WHERE section_id = $1 AND period = $2",
    )
    .bind(section_id)
    .bind(period)
    .fetch_optional(db)
    .await
}

/// Starts the checklist if needed and holds it, so it is not submitted halfway through a save.
pub async fn lock(tx: &mut PgConnection, section_id: i64, period: i16) -> sqlx::Result<String> {
    sqlx::query_scalar(
        "INSERT INTO checklists (section_id, period) VALUES ($1, $2) \
         ON CONFLICT (section_id, period) DO UPDATE SET period = EXCLUDED.period RETURNING status",
    )
    .bind(section_id)
    .bind(period)
    .fetch_one(tx)
    .await
}

/// Skills on the list, and those taken off it that learners of the section have a rating for.
pub async fn section_items(db: &PgPool, section_id: i64, period: i16) -> sqlx::Result<Vec<Item>> {
    sqlx::query_as(
        "SELECT i.id, i.grade_level_id, i.area, i.skill, i.active FROM checklist_items i \
         JOIN sections s ON s.id = $1 AND s.grade_level_id = i.grade_level_id \
         WHERE i.active OR EXISTS (SELECT 1 FROM checklist_ratings r JOIN enrollments e ON e.id = r.enrollment_id \
           WHERE r.item_id = i.id AND r.period = $2 AND e.section_id = s.id) \
         ORDER BY i.position, i.id",
    )
    .bind(section_id)
    .bind(period)
    .fetch_all(db)
    .await
}

pub async fn learners(
    db: &PgPool,
    section_id: i64,
    period: i16,
) -> sqlx::Result<Vec<ChecklistLearner>> {
    sqlx::query_as(
        "SELECT e.id AS enrollment_id, concat(st.last_name, ', ', st.first_name, \
         CASE WHEN st.middle_name <> '' THEN ' ' || left(st.middle_name, 1) || '.' ELSE '' END) AS name, \
         st.student_number, coalesce(m.remarks, '') AS remarks \
         FROM enrollments e JOIN students st ON st.id = e.student_id \
         LEFT JOIN checklist_remarks m ON m.enrollment_id = e.id AND m.period = $2 \
         WHERE e.section_id = $1 AND e.status = 'enrolled' ORDER BY st.last_name, st.first_name, e.id",
    )
    .bind(section_id)
    .bind(period)
    .fetch_all(db)
    .await
}

pub async fn section_ratings(
    db: &PgPool,
    section_id: i64,
    period: i16,
) -> sqlx::Result<Vec<Rating>> {
    sqlx::query_as(
        "SELECT r.enrollment_id, r.period, r.item_id, r.rating FROM checklist_ratings r \
         JOIN enrollments e ON e.id = r.enrollment_id WHERE e.section_id = $1 AND r.period = $2",
    )
    .bind(section_id)
    .bind(period)
    .fetch_all(db)
    .await
}

/// Replaces a learner's ratings on the current list, and the remarks.
pub async fn save(
    tx: &mut PgConnection,
    enrollment_id: i64,
    period: i16,
    ratings: &[(i64, String)],
    remarks: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM checklist_ratings r USING checklist_items i \
         WHERE i.id = r.item_id AND i.active AND r.enrollment_id = $1 AND r.period = $2",
    )
    .bind(enrollment_id)
    .bind(period)
    .execute(&mut *tx)
    .await?;
    let (ids, marks): (Vec<i64>, Vec<String>) = ratings.iter().cloned().unzip();
    sqlx::query(
        "INSERT INTO checklist_ratings (enrollment_id, period, item_id, rating) \
         SELECT $1, $2, * FROM unnest($3::bigint[], $4::text[])",
    )
    .bind(enrollment_id)
    .bind(period)
    .bind(&ids)
    .bind(&marks)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO checklist_remarks (enrollment_id, period, remarks) VALUES ($1, $2, $3) \
         ON CONFLICT (enrollment_id, period) DO UPDATE SET remarks = EXCLUDED.remarks",
    )
    .bind(enrollment_id)
    .bind(period)
    .bind(remarks)
    .execute(tx)
    .await?;
    Ok(())
}

/// Moves a checklist on if it is still in one of the `from` states.
pub async fn set_status(
    db: &PgPool,
    section_id: i64,
    period: i16,
    from: &[&str],
    to: &str,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE checklists SET status = $4, returned_reason = $5, \
         submitted_at = CASE WHEN $4 = 'submitted' THEN now() ELSE submitted_at END, \
         released_at = CASE WHEN $4 = 'released' THEN now() END \
         WHERE section_id = $1 AND period = $2 AND status = ANY($3)",
    )
    .bind(section_id)
    .bind(period)
    .bind(from)
    .bind(to)
    .bind(reason)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn summaries(
    db: &PgPool,
    school_year_id: i64,
    period: i16,
) -> sqlx::Result<Vec<ChecklistSummary>> {
    sqlx::query_as(
        "SELECT s.id AS section_id, s.name AS section, g.name AS grade_level, u.full_name AS adviser, \
         coalesce(c.status, 'not_started') AS status, count(e.id) AS students, \
         count(e.id) FILTER (WHERE NOT EXISTS (SELECT 1 FROM checklist_items i WHERE i.active AND i.grade_level_id = g.id \
           AND NOT EXISTS (SELECT 1 FROM checklist_ratings r WHERE r.enrollment_id = e.id AND r.period = $2 AND r.item_id = i.id))) AS rated \
         FROM sections s JOIN grade_levels g ON g.id = s.grade_level_id LEFT JOIN users u ON u.id = s.adviser_id \
         LEFT JOIN checklists c ON c.section_id = s.id AND c.period = $2 \
         LEFT JOIN enrollments e ON e.section_id = s.id AND e.status = 'enrolled' \
         WHERE s.school_year_id = $1 AND g.id <= 0 GROUP BY s.id, g.id, u.full_name, c.status ORDER BY g.id, s.name",
    )
    .bind(school_year_id)
    .bind(period)
    .fetch_all(db)
    .await
}

/// A learner's ratings in the periods the section's checklist has reached one of `statuses`.
pub async fn card_ratings(
    db: &PgPool,
    enrollment_id: i64,
    section_id: i64,
    statuses: &[&str],
) -> sqlx::Result<Vec<Rating>> {
    sqlx::query_as(
        "SELECT r.enrollment_id, r.period, r.item_id, r.rating FROM checklist_ratings r \
         JOIN checklists c ON c.section_id = $2 AND c.period = r.period AND c.status = ANY($3) WHERE r.enrollment_id = $1",
    )
    .bind(enrollment_id)
    .bind(section_id)
    .bind(statuses)
    .fetch_all(db)
    .await
}

pub async fn card_remarks(
    db: &PgPool,
    enrollment_id: i64,
    section_id: i64,
    statuses: &[&str],
) -> sqlx::Result<Vec<(i16, String)>> {
    sqlx::query_as(
        "SELECT m.period, m.remarks FROM checklist_remarks m \
         JOIN checklists c ON c.section_id = $2 AND c.period = m.period AND c.status = ANY($3) \
         WHERE m.enrollment_id = $1 AND m.remarks <> '' ORDER BY m.period",
    )
    .bind(enrollment_id)
    .bind(section_id)
    .bind(statuses)
    .fetch_all(db)
    .await
}

/// The skills a learner's card can show: the list now, and any already rated.
pub async fn card_items(
    db: &PgPool,
    enrollment_id: i64,
    grade_level_id: i32,
) -> sqlx::Result<Vec<Item>> {
    sqlx::query_as(
        "SELECT i.id, i.grade_level_id, i.area, i.skill, i.active FROM checklist_items i WHERE i.grade_level_id = $2 \
         AND (i.active OR EXISTS (SELECT 1 FROM checklist_ratings r WHERE r.item_id = i.id AND r.enrollment_id = $1)) \
         ORDER BY i.position, i.id",
    )
    .bind(enrollment_id)
    .bind(grade_level_id)
    .fetch_all(db)
    .await
}
