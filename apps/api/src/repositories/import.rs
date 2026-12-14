//! Saving many students at once. Each step is one statement, however many rows
//! there are, so a hosted database far away does not make an import take minutes.

use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::PgConnection;

#[derive(sqlx::FromRow)]
pub struct Section {
    pub id: i64,
    pub name: String,
    pub grade_level_id: i32,
    pub grade_level: String,
    pub strand: Option<String>,
    pub capacity: i32,
    pub filled: i64,
    /// The grade level's fees for the school year. None when they are not set.
    pub fees_centavos: Option<i64>,
}

const SECTIONS: &str = "SELECT s.id, s.name, s.grade_level_id, g.name AS grade_level, s.strand, s.capacity, \
     (SELECT count(*) FROM enrollments e WHERE e.section_id = s.id AND e.status IN ('registered', 'enrolled')) AS filled, \
     (SELECT sum(f.amount_centavos)::bigint FROM fee_items f WHERE f.school_year_id = s.school_year_id \
      AND f.grade_level_id = s.grade_level_id) AS fees_centavos \
     FROM sections s JOIN grade_levels g ON g.id = s.grade_level_id WHERE s.school_year_id = $1";

pub async fn sections(tx: &mut PgConnection, school_year_id: i64) -> sqlx::Result<Vec<Section>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SECTIONS} FOR UPDATE OF s")))
        .bind(school_year_id)
        .fetch_all(tx)
        .await
}

/// Students already registered here: their number, LRN, name in lower case, and birthdate.
pub async fn registered(
    tx: &mut PgConnection,
) -> sqlx::Result<Vec<(String, Option<String>, String, NaiveDate)>> {
    sqlx::query_as(
        "SELECT student_number, lrn, lower(last_name || '|' || first_name), birthdate FROM students \
         WHERE student_number IS NOT NULL",
    )
    .fetch_all(tx)
    .await
}

/// Accounts by email, and whether they can be a guardian's.
pub async fn accounts(
    tx: &mut PgConnection,
    emails: &[String],
) -> sqlx::Result<HashMap<String, (i64, bool)>> {
    let rows: Vec<(String, i64, bool)> = sqlx::query_as(
        "SELECT u.email, u.id, NOT EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id \
         WHERE ur.user_id = u.id AND r.key IN ('student', 'superadmin')) FROM users u WHERE u.email = ANY($1)",
    )
    .bind(emails)
    .fetch_all(tx)
    .await?;
    Ok(rows.into_iter().map(|(e, id, ok)| (e, (id, ok))).collect())
}

/// Reserves ids, so rows of different tables can point at each other before they are saved.
async fn ids(tx: &mut PgConnection, sequence: &str, n: usize) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar("SELECT nextval($1::regclass) FROM generate_series(1, $2)")
        .bind(sequence)
        .bind(n as i64)
        .fetch_all(tx)
        .await
}

pub async fn next_numbers(tx: &mut PgConnection, n: usize) -> sqlx::Result<Vec<i64>> {
    ids(tx, "student_number_seq", n).await
}

pub struct Student {
    pub student_number: String,
    pub lrn: Option<String>,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: String,
    pub suffix: String,
    pub sex: String,
    pub birthdate: NaiveDate,
    pub address: String,
    pub email: Option<String>,
    pub section_id: i64,
    pub grade_level_id: i32,
    pub strand: Option<String>,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_email: String,
    pub guardian_phone: String,
    pub paid_centavos: i64,
}

pub async fn save(
    tx: &mut PgConnection,
    school_year_id: i64,
    by: i64,
    students: &[Student],
    existing: &HashMap<String, (i64, bool)>,
) -> sqlx::Result<()> {
    let n = students.len();
    let text = |f: fn(&Student) -> &str| -> Vec<String> {
        students.iter().map(|s| f(s).to_owned()).collect()
    };

    // One account per guardian email, with the name on its first line.
    let mut guardians: Vec<(&str, &str)> = Vec::new();
    for s in students {
        if !existing.contains_key(&s.guardian_email)
            && !guardians.iter().any(|(e, _)| *e == s.guardian_email)
        {
            guardians.push((&s.guardian_email, &s.guardian_name));
        }
    }
    let new_ids = ids(tx, "users_id_seq", guardians.len()).await?;
    let mut guardian_ids: HashMap<&str, i64> = existing
        .iter()
        .map(|(e, (id, _))| (e.as_str(), *id))
        .collect();
    guardian_ids.extend(guardians.iter().zip(&new_ids).map(|((e, _), id)| (*e, *id)));
    sqlx::query("INSERT INTO users (id, email, full_name) SELECT * FROM unnest($1::bigint[], $2::text[], $3::text[])")
        .bind(&new_ids)
        .bind(guardians.iter().map(|g| g.0).collect::<Vec<_>>())
        .bind(guardians.iter().map(|g| g.1).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    let guardian_of: Vec<i64> = students
        .iter()
        .map(|s| guardian_ids[s.guardian_email.as_str()])
        .collect();

    let user_ids = ids(tx, "users_id_seq", n).await?;
    let student_ids = ids(tx, "students_id_seq", n).await?;
    let enrollment_ids = ids(tx, "enrollments_id_seq", n).await?;
    let emails: Vec<Option<String>> = students.iter().map(|s| s.email.clone()).collect();
    sqlx::query("INSERT INTO users (id, email, full_name) SELECT * FROM unnest($1::bigint[], $2::text[], $3::text[])")
        .bind(&user_ids)
        .bind(&emails)
        .bind(
            students
                .iter()
                .map(|s| format!("{} {}", s.first_name, s.last_name))
                .collect::<Vec<_>>(),
        )
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO user_roles (user_id, role_id) \
         SELECT DISTINCT x.id, r.id FROM unnest($1::bigint[]) AS x(id), roles r WHERE r.key = 'parent' \
         UNION SELECT x.id, r.id FROM unnest($2::bigint[]) AS x(id), roles r WHERE r.key = 'student' ON CONFLICT DO NOTHING",
    )
    .bind(&guardian_of)
    .bind(&user_ids)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO students (id, user_id, student_number, lrn, last_name, first_name, middle_name, suffix, sex, birthdate, address, email) \
         SELECT * FROM unnest($1::bigint[], $2::bigint[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[], \
         $9::text[], $10::date[], $11::text[], $12::text[])",
    )
    .bind(&student_ids)
    .bind(&user_ids)
    .bind(text(|s| &s.student_number))
    .bind(students.iter().map(|s| s.lrn.clone()).collect::<Vec<_>>())
    .bind(text(|s| &s.last_name))
    .bind(text(|s| &s.first_name))
    .bind(text(|s| &s.middle_name))
    .bind(text(|s| &s.suffix))
    .bind(text(|s| &s.sex))
    .bind(students.iter().map(|s| s.birthdate).collect::<Vec<_>>())
    .bind(text(|s| &s.address))
    .bind(&emails)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO student_guardians (student_id, user_id, relationship) \
         SELECT * FROM unnest($1::bigint[], $2::bigint[], $3::text[])",
    )
    .bind(&student_ids)
    .bind(&guardian_of)
    .bind(text(|s| &s.guardian_relationship))
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO enrollments (id, student_id, section_id, grade_level_id, strand, guardian_name, guardian_relationship, \
         guardian_email, guardian_phone, paid_before_centavos, school_year_id, kind, status, consent_at, decided_at, decided_by, \
         downpayment_centavos) \
         SELECT x.*, y.id, 'returning', 'enrolled', now(), now(), $12, y.downpayment_centavos \
         FROM unnest($1::bigint[], $2::bigint[], $3::bigint[], $4::int[], $5::text[], $6::text[], $7::text[], $8::text[], \
         $9::text[], $10::bigint[]) AS x, school_years y WHERE y.id = $11",
    )
    .bind(&enrollment_ids)
    .bind(&student_ids)
    .bind(students.iter().map(|s| s.section_id).collect::<Vec<_>>())
    .bind(
        students
            .iter()
            .map(|s| s.grade_level_id)
            .collect::<Vec<_>>(),
    )
    .bind(students.iter().map(|s| s.strand.clone()).collect::<Vec<_>>())
    .bind(text(|s| &s.guardian_name))
    .bind(text(|s| &s.guardian_relationship))
    .bind(text(|s| &s.guardian_email))
    .bind(text(|s| &s.guardian_phone))
    .bind(students.iter().map(|s| s.paid_centavos).collect::<Vec<_>>())
    .bind(school_year_id)
    .bind(by)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO enrollment_fees (enrollment_id, name, amount_centavos) SELECT e.id, f.name, f.amount_centavos \
         FROM enrollments e JOIN fee_items f ON f.school_year_id = e.school_year_id AND f.grade_level_id = e.grade_level_id \
         WHERE e.id = ANY($1) ORDER BY e.id, f.id",
    )
    .bind(&enrollment_ids)
    .execute(tx)
    .await?;
    Ok(())
}
