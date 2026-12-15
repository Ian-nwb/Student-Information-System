use chrono::{NaiveDate, NaiveTime};
use sqlx::{PgConnection, PgPool};

use crate::{
    dto::hr::EmployeeDetails,
    models::hr::{Candidate, Employee, Holiday, Schedule, Shift, TimeEntry},
};

// Employees

const EMPLOYEE: &str = "SELECT e.id, e.user_id, u.full_name, u.email, e.employee_number, e.position, e.department, \
     e.employment_type, e.pay_basis, e.rate_centavos, e.allowance_centavos, e.rice_centavos, e.clothing_centavos, \
     e.laundry_centavos, e.medical_centavos, e.sss_number, e.philhealth_number, \
     e.pagibig_number, e.tin, e.bank_account, e.hired_on, e.separated_on, e.break_starts_at, e.break_ends_at \
     FROM employees e JOIN users u ON u.id = e.user_id";

/// Everyone, or the one employee with this id, with their work schedules.
pub async fn employees(db: &PgPool, id: Option<i64>) -> sqlx::Result<Vec<Employee>> {
    let mut rows: Vec<Employee> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EMPLOYEE} WHERE $1 IS NULL OR e.id = $1 ORDER BY u.full_name, e.id"
    )))
    .bind(id)
    .fetch_all(db)
    .await?;
    let schedules: Vec<(i64, NaiveDate)> = sqlx::query_as(
        "SELECT employee_id, starts_on FROM employee_schedules WHERE $1 IS NULL OR employee_id = $1 ORDER BY starts_on",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let shifts: Vec<(i64, NaiveDate, i16, NaiveTime, NaiveTime)> = sqlx::query_as(
        "SELECT employee_id, starts_on, day, starts_at, ends_at FROM employee_shifts WHERE $1 IS NULL OR employee_id = $1 ORDER BY day",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let today = crate::services::billing::today();
    for e in &mut rows {
        e.schedules = schedules
            .iter()
            .filter(|(employee, _)| *employee == e.id)
            .map(|&(_, starts_on)| Schedule {
                starts_on,
                shifts: shifts
                    .iter()
                    .filter(|s| s.0 == e.id && s.1 == starts_on)
                    .map(|&(_, _, day, starts_at, ends_at)| Shift {
                        day,
                        starts_at,
                        ends_at,
                    })
                    .collect(),
            })
            .collect();
        e.shifts = e.shifts_on(today).to_vec();
    }
    Ok(rows)
}

pub async fn employee_id_of(db: &PgPool, user_id: i64) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT id FROM employees WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await
}

/// Active staff accounts without an employee record.
pub async fn candidates(db: &PgPool) -> sqlx::Result<Vec<Candidate>> {
    sqlx::query_as(
        "SELECT u.id AS user_id, u.full_name, u.email, string_agg(r.name, ', ' ORDER BY r.id) AS roles FROM users u \
         JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id \
         WHERE u.active AND r.key NOT IN ('student', 'parent', 'superadmin') \
         AND NOT EXISTS (SELECT 1 FROM employees e WHERE e.user_id = u.id) GROUP BY u.id ORDER BY u.full_name, u.id",
    )
    .fetch_all(db)
    .await
}

pub struct Hours {
    pub day: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
}

pub async fn insert_employee(
    tx: &mut PgConnection,
    user_id: i64,
    d: &EmployeeDetails,
    meal: Option<(NaiveTime, NaiveTime)>,
) -> sqlx::Result<i64> {
    let id = sqlx::query_scalar(
        "INSERT INTO employees (user_id, employee_number, position, department, employment_type, pay_basis, rate_centavos, hired_on) \
         VALUES ($1, $2, '', '', $3, $4, 0, $5) RETURNING id",
    )
    .bind(user_id)
    .bind(d.employee_number.trim())
    .bind(&d.employment_type)
    .bind(&d.pay_basis)
    .bind(d.hired_on)
    .fetch_one(&mut *tx)
    .await?;
    update_employee(tx, id, d, meal).await?;
    Ok(id)
}

pub async fn update_employee(
    tx: &mut PgConnection,
    id: i64,
    d: &EmployeeDetails,
    meal: Option<(NaiveTime, NaiveTime)>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE employees SET employee_number = $2, position = $3, department = $4, employment_type = $5, pay_basis = $6, \
         rate_centavos = $7, allowance_centavos = $8, sss_number = $9, philhealth_number = $10, pagibig_number = $11, \
         tin = $12, bank_account = $13, hired_on = $14, separated_on = $15, break_starts_at = $16, break_ends_at = $17, \
         rice_centavos = $18, clothing_centavos = $19, laundry_centavos = $20, medical_centavos = $21 \
         WHERE id = $1",
    )
    .bind(id)
    .bind(d.employee_number.trim())
    .bind(d.position.trim())
    .bind(d.department.trim())
    .bind(&d.employment_type)
    .bind(&d.pay_basis)
    .bind(d.rate_centavos)
    .bind(d.allowance_centavos)
    .bind(d.sss_number.trim())
    .bind(d.philhealth_number.trim())
    .bind(d.pagibig_number.trim())
    .bind(d.tin.trim())
    .bind(d.bank_account.trim())
    .bind(d.hired_on)
    .bind(d.separated_on)
    .bind(meal.map(|m| m.0))
    .bind(meal.map(|m| m.1))
    .bind(d.rice_centavos)
    .bind(d.clothing_centavos)
    .bind(d.laundry_centavos)
    .bind(d.medical_centavos)
    .execute(tx)
    .await?;
    Ok(())
}

/// Starts a schedule on `from`. Schedules that start on or after that day give way to it;
/// earlier days keep theirs.
pub async fn replace_shifts(
    tx: &mut PgConnection,
    id: i64,
    from: NaiveDate,
    hours: &[Hours],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM employee_schedules WHERE employee_id = $1 AND starts_on >= $2")
        .bind(id)
        .bind(from)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO employee_schedules (employee_id, starts_on) VALUES ($1, $2)")
        .bind(id)
        .bind(from)
        .execute(&mut *tx)
        .await?;
    for h in hours {
        sqlx::query("INSERT INTO employee_shifts (employee_id, starts_on, day, starts_at, ends_at) VALUES ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(from)
            .bind(h.day)
            .bind(h.starts_at)
            .bind(h.ends_at)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

// Time entries

const ENTRY: &str = "SELECT t.id, t.employee_id, t.day, t.time_in, t.time_out, t.in_photo_id IS NOT NULL AS has_in_photo, \
     t.out_photo_id IS NOT NULL AS has_out_photo, t.void, u.full_name AS edited_by, t.edited_at, t.edit_reason \
     FROM time_entries t LEFT JOIN users u ON u.id = t.edited_by";

pub async fn entries(
    db: &PgPool,
    employee_id: Option<i64>,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<Vec<TimeEntry>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ENTRY} WHERE ($1 IS NULL OR t.employee_id = $1) AND t.day BETWEEN $2 AND $3 ORDER BY t.day, t.time_in, t.id"
    )))
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn entry(db: &PgPool, id: i64) -> sqlx::Result<Option<TimeEntry>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{ENTRY} WHERE t.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

/// Changes to one employee's time entries go one at a time.
pub async fn lock_employee(tx: &mut PgConnection, id: i64) -> sqlx::Result<()> {
    sqlx::query("SELECT 1 FROM employees WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Today's time in that has no time out yet.
pub async fn open_entry(
    db: impl sqlx::PgExecutor<'_>,
    employee_id: i64,
    day: NaiveDate,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "SELECT id FROM time_entries WHERE employee_id = $1 AND day = $2 AND time_out IS NULL AND NOT void",
    )
    .bind(employee_id)
    .bind(day)
    .fetch_optional(db)
    .await
}

/// The latest entry without a time out whose time in is after `since`.
pub async fn open_since(
    db: impl sqlx::PgExecutor<'_>,
    employee_id: i64,
    since: chrono::NaiveDateTime,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "SELECT id FROM time_entries WHERE employee_id = $1 AND time_out IS NULL AND NOT void \
         AND day >= $2::date AND day + time_in > $2 ORDER BY day DESC, time_in DESC LIMIT 1",
    )
    .bind(employee_id)
    .bind(since)
    .fetch_optional(db)
    .await
}

/// When an entry starts and ends. A time out at or before the time in is the next day, and
/// one without a time out runs for the longest time an entry can still be closed.
const ENTRY_RANGE: &str = "tsrange(day + time_in, CASE WHEN time_out IS NULL THEN day + time_in + interval '16 hours' \
     WHEN time_out > time_in THEN day + time_out ELSE day + 1 + time_out END)";

/// Whether another entry covers part of this time, on this day or the days next to it.
pub async fn overlaps(
    tx: &mut PgConnection,
    employee_id: i64,
    day: NaiveDate,
    time_in: NaiveTime,
    time_out: Option<NaiveTime>,
    except: Option<i64>,
) -> sqlx::Result<bool> {
    let starts = day.and_time(time_in);
    let ends = match time_out {
        None => starts + chrono::Duration::hours(crate::services::hr::LONGEST_ENTRY_HOURS),
        Some(out) if out > time_in => day.and_time(out),
        Some(out) => (day + chrono::Duration::days(1)).and_time(out),
    };
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM time_entries WHERE employee_id = $1 AND NOT void AND id IS DISTINCT FROM $4 \
         AND day BETWEEN $2::date - 1 AND $2::date + 1 AND {ENTRY_RANGE} && tsrange($5, $6))"
    )))
    .bind(employee_id)
    .bind(day)
    .bind(time_out)
    .bind(except)
    .bind(starts)
    .bind(ends)
    .fetch_one(&mut *tx)
    .await
}

pub async fn clock_in(
    tx: &mut PgConnection,
    employee_id: i64,
    day: NaiveDate,
    time: NaiveTime,
    photo: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO time_entries (employee_id, day, time_in, in_photo_id) VALUES ($1, $2, $3, $4)",
    )
    .bind(employee_id)
    .bind(day)
    .bind(time)
    .bind(photo)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn clock_out(
    tx: &mut PgConnection,
    id: i64,
    time: NaiveTime,
    photo: i64,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE time_entries SET time_out = $2, out_photo_id = $3 WHERE id = $1")
        .bind(id)
        .bind(time)
        .bind(photo)
        .execute(tx)
        .await?;
    Ok(())
}

pub struct Manual<'a> {
    pub time_in: NaiveTime,
    pub time_out: Option<NaiveTime>,
    pub void: bool,
    pub reason: &'a str,
    pub by: i64,
}

pub async fn insert_manual(
    tx: &mut PgConnection,
    employee_id: i64,
    day: NaiveDate,
    m: &Manual<'_>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO time_entries (employee_id, day, time_in, time_out, edit_reason, edited_by, edited_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now()) RETURNING id",
    )
    .bind(employee_id)
    .bind(day)
    .bind(m.time_in)
    .bind(m.time_out)
    .bind(m.reason)
    .bind(m.by)
    .fetch_one(tx)
    .await
}

pub async fn correct(tx: &mut PgConnection, id: i64, m: &Manual<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE time_entries SET time_in = $2, time_out = $3, void = $4, edit_reason = $5, edited_by = $6, edited_at = now() \
         WHERE id = $1",
    )
    .bind(id)
    .bind(m.time_in)
    .bind(m.time_out)
    .bind(m.void)
    .bind(m.reason)
    .bind(m.by)
    .execute(tx)
    .await?;
    Ok(())
}

/// The employee's user and the file of a time in or time out photo.
pub async fn photo(
    db: &PgPool,
    entry_id: i64,
    time_in: bool,
) -> sqlx::Result<Option<(i64, Option<i64>)>> {
    sqlx::query_as(
        "SELECT e.user_id, CASE WHEN $2 THEN t.in_photo_id ELSE t.out_photo_id END FROM time_entries t \
         JOIN employees e ON e.id = t.employee_id WHERE t.id = $1",
    )
    .bind(entry_id)
    .bind(time_in)
    .fetch_optional(db)
    .await
}

/// Photos from before a date, a batch at a time.
pub async fn photos_before(db: &PgPool, day: NaiveDate) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT in_photo_id FROM time_entries WHERE day < $1 AND in_photo_id IS NOT NULL \
         UNION ALL SELECT out_photo_id FROM time_entries WHERE day < $1 AND out_photo_id IS NOT NULL LIMIT 200",
    )
    .bind(day)
    .fetch_all(db)
    .await
}

// Holidays and settings

pub async fn holidays(db: &PgPool, from: NaiveDate, to: NaiveDate) -> sqlx::Result<Vec<Holiday>> {
    sqlx::query_as(
        "SELECT day, name, regular FROM holidays WHERE day BETWEEN $1 AND $2 ORDER BY day",
    )
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub async fn set_holiday(
    db: &PgPool,
    day: NaiveDate,
    name: &str,
    regular: bool,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO holidays (day, name, regular) VALUES ($1, $2, $3) ON CONFLICT (day) DO UPDATE SET name = excluded.name, regular = excluded.regular")
        .bind(day)
        .bind(name)
        .bind(regular)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete_holiday(db: &PgPool, day: NaiveDate) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM holidays WHERE day = $1")
        .bind(day)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}

pub async fn photo_days(db: &PgPool) -> sqlx::Result<i32> {
    sqlx::query_scalar("SELECT time_photo_days FROM settings")
        .fetch_one(db)
        .await
}

pub async fn set_photo_days(db: &PgPool, days: i32) -> sqlx::Result<()> {
    sqlx::query("UPDATE settings SET time_photo_days = $1")
        .bind(days)
        .execute(db)
        .await?;
    Ok(())
}
