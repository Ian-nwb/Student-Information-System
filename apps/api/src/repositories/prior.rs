use sqlx::PgPool;

use crate::{
    dto::prior as dto,
    models::prior::{PriorRecord, PriorSubject},
};

/// The student's earlier school years with their subjects, lowest grade level first.
pub async fn list(db: &PgPool, student_id: i64) -> sqlx::Result<Vec<PriorRecord>> {
    let mut records: Vec<PriorRecord> = sqlx::query_as(
        "SELECT p.id, p.school_name, p.deped_school_id, p.school_year, p.grade_level_id, g.name AS grade_level, \
         p.general_average, p.remarks FROM prior_records p JOIN grade_levels g ON g.id = p.grade_level_id \
         WHERE p.student_id = $1 ORDER BY p.grade_level_id, p.school_year, p.id",
    )
    .bind(student_id)
    .fetch_all(db)
    .await?;
    let subjects: Vec<PriorSubject> = sqlx::query_as(
        "SELECT s.record_id, s.subject_name, s.final_grade FROM prior_record_subjects s \
         JOIN prior_records p ON p.id = s.record_id WHERE p.student_id = $1 ORDER BY s.record_id, s.position",
    )
    .bind(student_id)
    .fetch_all(db)
    .await?;
    for s in subjects {
        if let Some(r) = records.iter_mut().find(|r| r.id == s.record_id) {
            r.subjects.push(s);
        }
    }
    Ok(records)
}

/// The student of a record, if it exists.
pub async fn student_of(db: &PgPool, id: i64) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT student_id FROM prior_records WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
}

/// Adds a record, or replaces one when `id` is given.
pub async fn save(
    db: &PgPool,
    id: Option<i64>,
    student_id: i64,
    r: &dto::PriorRecord,
    by: i64,
) -> sqlx::Result<i64> {
    let mut tx = db.begin().await?;
    let id: i64 = match id {
        Some(id) => {
            sqlx::query(
                "UPDATE prior_records SET school_name = $2, deped_school_id = $3, school_year = $4, grade_level_id = $5, \
                 general_average = $6, remarks = $7, entered_by = $8, entered_at = now() WHERE id = $1",
            )
            .bind(id)
            .bind(r.school_name.trim())
            .bind(r.deped_school_id.trim())
            .bind(r.school_year.trim())
            .bind(r.grade_level_id)
            .bind(r.general_average)
            .bind(r.remarks.trim())
            .bind(by)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM prior_record_subjects WHERE record_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            id
        }
        None => {
            sqlx::query_scalar(
                "INSERT INTO prior_records (student_id, school_name, deped_school_id, school_year, grade_level_id, \
                 general_average, remarks, entered_by) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
            )
            .bind(student_id)
            .bind(r.school_name.trim())
            .bind(r.deped_school_id.trim())
            .bind(r.school_year.trim())
            .bind(r.grade_level_id)
            .bind(r.general_average)
            .bind(r.remarks.trim())
            .bind(by)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    for (i, s) in r.subjects.iter().enumerate() {
        sqlx::query(
            "INSERT INTO prior_record_subjects (record_id, position, subject_name, final_grade) VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(i as i16)
        .bind(s.subject_name.trim())
        .bind(s.final_grade)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM prior_records WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
