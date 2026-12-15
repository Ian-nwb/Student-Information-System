use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::{
    dto::payroll::{Extras, NewLoan},
    models::{
        hr::Employee,
        payroll::{Bracket, Line, Loan, Payslip, Rates, Run},
    },
};

// Rates

pub async fn rates(db: impl PgExecutor<'_>) -> sqlx::Result<Rates> {
    sqlx::query_as("SELECT * FROM payroll_rates")
        .fetch_one(db)
        .await
}

pub async fn brackets(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Bracket>> {
    sqlx::query_as("SELECT * FROM tax_brackets ORDER BY over_centavos")
        .fetch_all(db)
        .await
}

pub async fn set_rates(tx: &mut PgConnection, r: &Rates, brackets: &[Bracket]) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE payroll_rates SET sss_employee = $1, sss_employer = $2, sss_min_credit = $3, sss_max_credit = $4, \
         sss_ec_low = $5, sss_ec_high = $6, sss_ec_from = $7, philhealth = $8, philhealth_min_salary = $9, \
         philhealth_max_salary = $10, pagibig_employee = $11, pagibig_employer = $12, pagibig_max_salary = $13, \
         night_rate = $14, rice_limit = $15, clothing_limit = $16, laundry_limit = $17, medical_limit = $18, benefits_limit = $19, updated_at = now()",
    )
    .bind(r.sss_employee)
    .bind(r.sss_employer)
    .bind(r.sss_min_credit)
    .bind(r.sss_max_credit)
    .bind(r.sss_ec_low)
    .bind(r.sss_ec_high)
    .bind(r.sss_ec_from)
    .bind(r.philhealth)
    .bind(r.philhealth_min_salary)
    .bind(r.philhealth_max_salary)
    .bind(r.pagibig_employee)
    .bind(r.pagibig_employer)
    .bind(r.pagibig_max_salary)
    .bind(r.night_rate)
    .bind(r.rice_limit)
    .bind(r.clothing_limit)
    .bind(r.laundry_limit)
    .bind(r.medical_limit)
    .bind(r.benefits_limit)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM tax_brackets")
        .execute(&mut *tx)
        .await?;
    for b in brackets {
        sqlx::query("INSERT INTO tax_brackets VALUES ($1, $2, $3)")
            .bind(b.over_centavos)
            .bind(b.base_centavos)
            .bind(b.rate)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

// Loans

const LOAN: &str = "SELECT l.id, l.employee_id, u.full_name, l.name, l.total_centavos, l.per_cutoff_centavos, l.stopped, \
     coalesce((SELECT sum(p.amount_centavos)::bigint FROM payslip_lines p JOIN payslips s ON s.id = p.payslip_id \
     WHERE p.loan_id = l.id AND s.run_id IS DISTINCT FROM $1), 0) AS paid_centavos \
     FROM employee_loans l JOIN employees e ON e.id = l.employee_id JOIN users u ON u.id = e.user_id";

/// Loans with what was taken so far, not counting the payroll being computed.
pub async fn loans(db: impl PgExecutor<'_>, except_run: Option<i64>) -> sqlx::Result<Vec<Loan>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{LOAN} ORDER BY l.stopped, u.full_name, l.id"
    )))
    .bind(except_run)
    .fetch_all(db)
    .await
}

pub async fn insert_loan(db: &PgPool, l: &NewLoan) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO employee_loans (employee_id, name, total_centavos, per_cutoff_centavos) VALUES ($1, $2, $3, $4)",
    )
    .bind(l.employee_id)
    .bind(l.name.trim())
    .bind(l.total_centavos)
    .bind(l.per_cutoff_centavos)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_loan_stopped(db: &PgPool, id: i64, stopped: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE employee_loans SET stopped = $2 WHERE id = $1")
        .bind(id)
        .bind(stopped)
        .execute(db)
        .await?;
    Ok(())
}

// Overtime

pub async fn set_overtime(
    db: &PgPool,
    employee_id: i64,
    day: NaiveDate,
    minutes: i32,
    by: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO overtime_approvals (employee_id, day, minutes, approved_by) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (employee_id, day) DO UPDATE SET minutes = excluded.minutes, approved_by = excluded.approved_by, approved_at = now()",
    )
    .bind(employee_id)
    .bind(day)
    .bind(minutes)
    .bind(by)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn overtime(
    db: &PgPool,
    employee_id: Option<i64>,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<HashMap<(i64, NaiveDate), i32>> {
    let rows: Vec<(i64, NaiveDate, i32)> = sqlx::query_as(
        "SELECT employee_id, day, minutes FROM overtime_approvals \
         WHERE ($1 IS NULL OR employee_id = $1) AND day BETWEEN $2 AND $3",
    )
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(e, d, m)| ((e, d), m)).collect())
}

/// Whether the payroll of this day was already sent for approval.
pub async fn locked(db: &PgPool, day: NaiveDate) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM payroll_runs WHERE $1 BETWEEN starts_on AND ends_on AND status <> 'draft')",
    )
    .bind(day)
    .fetch_one(db)
    .await
}

// Runs

const RUN: &str = "SELECT r.id, r.starts_on, r.ends_on, r.status, p.full_name AS prepared_by, a.full_name AS approved_by, \
     r.approved_at, r.released_at, r.note, \
     r.thirteenth, r.bonus_label, r.bonus_percent, r.bonus_centavos, t.* FROM payroll_runs r JOIN users p ON p.id = r.prepared_by \
     LEFT JOIN users a ON a.id = r.approved_by CROSS JOIN LATERAL (SELECT count(*) AS employees, \
     coalesce(sum(gross_centavos), 0)::bigint AS gross_centavos, coalesce(sum(deductions_centavos), 0)::bigint AS deductions_centavos, \
     coalesce(sum(net_centavos), 0)::bigint AS net_centavos, count(*) FILTER (WHERE problem <> '') AS problems \
     FROM payslips s WHERE s.run_id = r.id) t";

pub async fn runs(db: &PgPool) -> sqlx::Result<Vec<Run>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{RUN} ORDER BY r.starts_on DESC LIMIT 120"
    )))
    .fetch_all(db)
    .await
}

pub async fn run(db: &PgPool, id: i64) -> sqlx::Result<Option<Run>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{RUN} WHERE r.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

/// The first payroll before this date that is not approved yet.
pub async fn unfinished_before(
    db: &PgPool,
    day: NaiveDate,
) -> sqlx::Result<Option<(NaiveDate, NaiveDate)>> {
    sqlx::query_as(
        "SELECT starts_on, ends_on FROM payroll_runs WHERE starts_on < $1 AND status IN ('draft', 'for_approval') \
         ORDER BY starts_on LIMIT 1",
    )
    .bind(day)
    .fetch_optional(db)
    .await
}

pub async fn later_run_exists(db: &PgPool, day: NaiveDate) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM payroll_runs WHERE starts_on > $1)")
        .bind(day)
        .fetch_one(db)
        .await
}

pub async fn insert_run(db: &PgPool, from: NaiveDate, to: NaiveDate, by: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO payroll_runs (starts_on, ends_on, prepared_by) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(from)
    .bind(to)
    .bind(by)
    .fetch_one(db)
    .await
}

pub async fn set_extras(db: &PgPool, id: i64, e: &Extras) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE payroll_runs SET thirteenth = $2, bonus_label = $3, bonus_percent = $4, bonus_centavos = $5 \
         WHERE id = $1 AND status = 'draft'",
    )
    .bind(id)
    .bind(e.thirteenth)
    .bind(e.bonus_label.trim())
    .bind(e.bonus_percent)
    .bind(e.bonus_centavos)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

pub async fn delete_draft(db: &PgPool, id: i64) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM payroll_runs WHERE id = $1 AND status = 'draft'")
        .bind(id)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}

/// The status, with the run locked against other changes.
pub async fn lock_run(tx: &mut PgConnection, id: i64) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT status FROM payroll_runs WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_optional(tx)
        .await
}

pub async fn set_status(
    tx: &mut PgConnection,
    id: i64,
    status: &str,
    by: i64,
    note: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE payroll_runs SET status = $2, note = $4, \
         approved_by = CASE $2 WHEN 'approved' THEN $3 WHEN 'released' THEN approved_by END, \
         approved_at = CASE $2 WHEN 'approved' THEN now() WHEN 'released' THEN approved_at END, \
         released_at = CASE $2 WHEN 'released' THEN now() END WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(by)
    .bind(note)
    .execute(tx)
    .await?;
    Ok(())
}

// Payslips

const PAYSLIP: &str = "SELECT s.id, s.run_id, s.employee_id, e.user_id, r.starts_on, r.ends_on, r.status, s.full_name, \
     s.employee_number, s.position, s.department, s.bank_account, s.pay_basis, s.rate_centavos, s.gross_centavos, \
     s.deductions_centavos, s.net_centavos, s.problem, s.note \
     FROM payslips s JOIN payroll_runs r ON r.id = s.run_id JOIN employees e ON e.id = s.employee_id";

/// Payslips of a run, with their lines.
pub async fn payslips(db: &PgPool, run_id: i64) -> sqlx::Result<Vec<Payslip>> {
    let mut slips: Vec<Payslip> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PAYSLIP} WHERE s.run_id = $1 ORDER BY s.full_name, s.id"
    )))
    .bind(run_id)
    .fetch_all(db)
    .await?;
    let lines: Vec<Line> = sqlx::query_as(
        "SELECT l.* FROM payslip_lines l JOIN payslips s ON s.id = l.payslip_id WHERE s.run_id = $1 ORDER BY l.manual, l.id",
    )
    .bind(run_id)
    .fetch_all(db)
    .await?;
    let mut by_slip = HashMap::<i64, Vec<Line>>::new();
    for l in lines {
        by_slip.entry(l.payslip_id).or_default().push(l);
    }
    for s in &mut slips {
        s.lines = by_slip.remove(&s.id).unwrap_or_default();
    }
    Ok(slips)
}

pub async fn payslip(db: &PgPool, id: i64) -> sqlx::Result<Option<Payslip>> {
    let slip: Option<Payslip> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PAYSLIP} WHERE s.id = $1")))
            .bind(id)
            .fetch_optional(db)
            .await?;
    let Some(mut slip) = slip else {
        return Ok(None);
    };
    slip.lines =
        sqlx::query_as("SELECT * FROM payslip_lines WHERE payslip_id = $1 ORDER BY manual, id")
            .bind(id)
            .fetch_all(db)
            .await?;
    Ok(Some(slip))
}

/// A user's own payslips, once released.
pub async fn payslips_of(db: &PgPool, user_id: i64) -> sqlx::Result<Vec<Payslip>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PAYSLIP} WHERE e.user_id = $1 AND r.status = 'released' ORDER BY r.starts_on DESC LIMIT 100"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub struct Amounts<'a> {
    pub base: i64,
    pub gross: i64,
    pub deductions: i64,
    pub net: i64,
    pub problem: &'a str,
    pub note: &'a str,
}

/// Saves a computed payslip over the previous one. Lines added by HR stay.
pub async fn save_payslip(
    tx: &mut PgConnection,
    run_id: i64,
    e: &Employee,
    a: &Amounts<'_>,
    lines: &[Line],
) -> sqlx::Result<()> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO payslips (run_id, employee_id, full_name, employee_number, position, department, bank_account, pay_basis, \
         rate_centavos, base_centavos, gross_centavos, deductions_centavos, net_centavos, problem, note) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
         ON CONFLICT (run_id, employee_id) DO UPDATE SET full_name = excluded.full_name, employee_number = excluded.employee_number, \
         position = excluded.position, department = excluded.department, bank_account = excluded.bank_account, \
         pay_basis = excluded.pay_basis, rate_centavos = excluded.rate_centavos, base_centavos = excluded.base_centavos, \
         gross_centavos = excluded.gross_centavos, deductions_centavos = excluded.deductions_centavos, \
         net_centavos = excluded.net_centavos, problem = excluded.problem, note = excluded.note RETURNING id",
    )
    .bind(run_id)
    .bind(e.id)
    .bind(&e.full_name)
    .bind(&e.employee_number)
    .bind(&e.position)
    .bind(&e.department)
    .bind(&e.bank_account)
    .bind(&e.pay_basis)
    .bind(e.rate_centavos)
    .bind(a.base)
    .bind(a.gross)
    .bind(a.deductions)
    .bind(a.net)
    .bind(a.problem)
    .bind(a.note)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM payslip_lines WHERE payslip_id = $1 AND NOT manual")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for l in lines.iter().filter(|l| !l.manual) {
        sqlx::query(
            "INSERT INTO payslip_lines (payslip_id, kind, code, label, detail, amount_centavos, taxable, loan_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(&l.kind)
        .bind(&l.code)
        .bind(&l.label)
        .bind(&l.detail)
        .bind(l.amount_centavos)
        .bind(l.taxable)
        .bind(l.loan_id)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Removes payslips of people no longer in the run, for example after a hiring date was corrected.
pub async fn keep_only(tx: &mut PgConnection, run_id: i64, employees: &[i64]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM payslips WHERE run_id = $1 AND employee_id <> ALL($2)")
        .bind(run_id)
        .bind(employees)
        .execute(tx)
        .await?;
    Ok(())
}

/// Lines HR added to a run, per employee.
pub async fn manual_lines(
    tx: &mut PgConnection,
    run_id: i64,
) -> sqlx::Result<HashMap<i64, Vec<Line>>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        employee_id: i64,
        #[sqlx(flatten)]
        line: Line,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.employee_id, l.* FROM payslip_lines l JOIN payslips s ON s.id = l.payslip_id \
         WHERE s.run_id = $1 AND l.manual ORDER BY l.id",
    )
    .bind(run_id)
    .fetch_all(tx)
    .await?;
    let mut out = HashMap::<i64, Vec<Line>>::new();
    for r in rows {
        out.entry(r.employee_id).or_default().push(r.line);
    }
    Ok(out)
}

/// What the first payroll of the month already counted: pay, and each contribution.
pub async fn earlier_in_month(
    tx: &mut PgConnection,
    month: NaiveDate,
    before: NaiveDate,
) -> sqlx::Result<(HashMap<i64, i64>, HashMap<(i64, String), i64>)> {
    let bases: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT s.employee_id, s.base_centavos FROM payslips s JOIN payroll_runs r ON r.id = s.run_id \
         WHERE r.starts_on >= $1 AND r.starts_on < $2",
    )
    .bind(month)
    .bind(before)
    .fetch_all(&mut *tx)
    .await?;
    let lines: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT s.employee_id, l.code, sum(l.amount_centavos)::bigint FROM payslip_lines l \
         JOIN payslips s ON s.id = l.payslip_id JOIN payroll_runs r ON r.id = s.run_id \
         WHERE r.starts_on >= $1 AND r.starts_on < $2 AND l.code ~ '^(sss|philhealth|pagibig)' GROUP BY 1, 2",
    )
    .bind(month)
    .bind(before)
    .fetch_all(tx)
    .await?;
    Ok((
        bases.into_iter().collect(),
        lines.into_iter().map(|(e, c, a)| ((e, c), a)).collect(),
    ))
}

/// What an employee was already paid in the year.
#[derive(sqlx::FromRow, Default, Clone)]
pub struct Year {
    pub employee_id: i64,
    /// Basic pay less absences, lates and unpaid leave.
    pub basic: i64,
    pub thirteenth: i64,
    /// 13th month pay and everything else under the yearly tax-free limit.
    pub benefits: i64,
}

pub async fn earlier_in_year(tx: &mut PgConnection, before: NaiveDate) -> sqlx::Result<Vec<Year>> {
    sqlx::query_as(
        "SELECT s.employee_id, \
         coalesce(sum(CASE WHEN l.code = 'basic' THEN l.amount_centavos WHEN l.kind = 'time' THEN -l.amount_centavos END), 0)::bigint AS basic, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.code = 'thirteenth'), 0)::bigint AS thirteenth, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.code IN ('thirteenth', 'bonus')), 0)::bigint AS benefits \
         FROM payslip_lines l JOIN payslips s ON s.id = l.payslip_id JOIN payroll_runs r ON r.id = s.run_id \
         WHERE r.starts_on >= date_trunc('year', $1::date)::date AND r.starts_on < $1 GROUP BY 1",
    )
    .bind(before)
    .fetch_all(tx)
    .await
}

pub async fn add_line(db: &PgPool, payslip_id: i64, l: &Line) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO payslip_lines (payslip_id, kind, code, label, amount_centavos, taxable, manual) \
         VALUES ($1, $2, $3, $4, $5, $6, true)",
    )
    .bind(payslip_id)
    .bind(&l.kind)
    .bind(&l.code)
    .bind(&l.label)
    .bind(l.amount_centavos)
    .bind(l.taxable)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn payslip_of_manual_line(db: &PgPool, line_id: i64) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT payslip_id FROM payslip_lines WHERE id = $1 AND manual")
        .bind(line_id)
        .fetch_optional(db)
        .await
}

pub async fn delete_line(db: &PgPool, line_id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM payslip_lines WHERE id = $1 AND manual")
        .bind(line_id)
        .execute(db)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct Remitted {
    pub full_name: String,
    pub number: String,
    pub employee: i64,
    pub employer: i64,
    pub ec: i64,
}

/// Contributions of a month's approved payrolls. `number` is a column of employees and `code` a line code.
pub async fn remittance(
    db: &PgPool,
    number: &'static str,
    code: &'static str,
    from: NaiveDate,
    to: NaiveDate,
) -> sqlx::Result<Vec<Remitted>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT u.full_name, e.{number} AS number, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.code = '{code}'), 0)::bigint AS employee, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.code = '{code}_employer'), 0)::bigint AS employer, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.code = '{code}_ec'), 0)::bigint AS ec \
         FROM payslip_lines l JOIN payslips s ON s.id = l.payslip_id JOIN payroll_runs r ON r.id = s.run_id \
         JOIN employees e ON e.id = s.employee_id JOIN users u ON u.id = e.user_id \
         WHERE r.status IN ('approved', 'released') AND r.starts_on BETWEEN $1 AND $2 AND l.code LIKE '{code}%' \
         GROUP BY e.id, u.full_name ORDER BY u.full_name"
    )))
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

/// The school as employer: name, address and TIN.
pub async fn employer(db: &PgPool) -> sqlx::Result<(String, String, String)> {
    sqlx::query_as("SELECT school_name, address, receipt_tin FROM settings")
        .fetch_one(db)
        .await
}

/// Each employee's totals from the approved and released payrolls whose cutoff ends in `year`.
pub async fn year_end(
    db: &PgPool,
    year: i32,
    employee_id: Option<i64>,
) -> sqlx::Result<Vec<crate::services::year_end::Year>> {
    sqlx::query_as(
        "SELECT e.id AS employee_id, e.employee_number, u.full_name, e.tin, e.position, e.hired_on, e.separated_on, \
         count(DISTINCT p.run_id) AS cutoffs, \
         (coalesce(sum(l.amount_centavos) FILTER (WHERE l.kind = 'earning'), 0) \
          - coalesce(sum(l.amount_centavos) FILTER (WHERE l.kind = 'time'), 0))::bigint AS gross, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.kind = 'earning' AND l.code IN ('thirteenth', 'bonus')), 0)::bigint AS benefits, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.kind = 'earning' AND NOT l.taxable \
          AND l.code NOT IN ('thirteenth', 'bonus')), 0)::bigint AS allowances, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.kind = 'deduction' AND l.code IN ('sss', 'philhealth', 'pagibig')), 0)::bigint AS contributions, \
         coalesce(sum(l.amount_centavos) FILTER (WHERE l.kind = 'deduction' AND l.code = 'tax'), 0)::bigint AS withheld \
         FROM payslips p JOIN payroll_runs r ON r.id = p.run_id JOIN payslip_lines l ON l.payslip_id = p.id \
         JOIN employees e ON e.id = p.employee_id JOIN users u ON u.id = e.user_id \
         WHERE r.status IN ('approved', 'released') AND extract(year FROM r.ends_on) = $1 \
         AND ($2::bigint IS NULL OR e.id = $2) \
         GROUP BY e.id, u.full_name ORDER BY u.full_name, e.id",
    )
    .bind(year)
    .bind(employee_id)
    .fetch_all(db)
    .await
}

/// The employee record of a user, if any.
pub async fn employee_of(db: &PgPool, user_id: i64) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT id FROM employees WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await
}
