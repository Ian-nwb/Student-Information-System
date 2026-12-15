//! Year-end figures for BIR Form 2316 and the alphalist (1604-C, Schedule 1), from the
//! approved and released payrolls of a calendar year.

use serde::Serialize;

use super::csv;
use crate::{App, error::Result, repositories::payroll as repo};

/// One employee's year, in centavos.
#[derive(sqlx::FromRow, Serialize)]
pub struct Year {
    pub employee_id: i64,
    pub employee_number: String,
    pub full_name: String,
    pub tin: String,
    pub position: String,
    pub hired_on: chrono::NaiveDate,
    pub separated_on: Option<chrono::NaiveDate>,
    pub cutoffs: i64,
    /// Earnings less absences, lates and undertime.
    pub gross: i64,
    /// 13th month pay and bonuses.
    pub benefits: i64,
    /// Rice, clothing, laundry and medical allowances within the tax-free limits.
    pub allowances: i64,
    /// The employee's SSS, PhilHealth and Pag-IBIG.
    pub contributions: i64,
    pub withheld: i64,
    #[sqlx(skip)]
    pub benefits_exempt: i64,
    #[sqlx(skip)]
    pub non_taxable: i64,
    #[sqlx(skip)]
    pub taxable: i64,
    #[sqlx(skip)]
    pub tax_due: i64,
    /// Tax due less tax withheld: to collect if above zero, to refund if below.
    #[sqlx(skip)]
    pub difference: i64,
}

#[derive(Serialize)]
pub struct Employer {
    pub name: String,
    pub address: String,
    pub tin: String,
}

#[derive(Serialize)]
pub struct YearEnd {
    pub year: i32,
    pub employer: Employer,
    /// The tax-free limit of 13th month pay and other benefits, in centavos.
    pub benefits_limit: i64,
    pub rows: Vec<Year>,
}

/// The annual graduated rates of the TRAIN law for 2023 onward, in centavos:
/// (over, base tax, percent of the excess).
const ANNUAL: [(i64, i64, i64); 6] = [
    (0, 0, 0),
    (25_000_000, 0, 15),
    (40_000_000, 2_250_000, 20),
    (80_000_000, 10_250_000, 25),
    (200_000_000, 40_250_000, 30),
    (800_000_000, 220_250_000, 35),
];

/// Income tax due on a year's taxable compensation, rounded to the centavo.
pub fn annual_tax(taxable: i64) -> i64 {
    let (over, base, rate) = ANNUAL
        .iter()
        .rev()
        .find(|(over, ..)| taxable > *over)
        .copied()
        .unwrap_or((0, 0, 0));
    base + ((taxable - over) * rate + 50) / 100
}

fn figure(mut y: Year, limit: i64) -> Year {
    y.benefits_exempt = y.benefits.min(limit);
    y.non_taxable = y.benefits_exempt + y.allowances + y.contributions;
    y.taxable = (y.gross - y.non_taxable).max(0);
    y.tax_due = annual_tax(y.taxable);
    y.difference = y.tax_due - y.withheld;
    y
}

pub async fn year(app: &App, year: i32, employee_id: Option<i64>) -> Result<YearEnd> {
    let (rates, employer, rows) = futures_util::try_join!(
        repo::rates(&app.db),
        repo::employer(&app.db),
        repo::year_end(&app.db, year, employee_id)
    )?;
    Ok(YearEnd {
        year,
        employer: Employer {
            name: employer.0,
            address: employer.1,
            tin: employer.2,
        },
        benefits_limit: rates.benefits_limit,
        rows: rows
            .into_iter()
            .map(|y| figure(y, rates.benefits_limit))
            .collect(),
    })
}

/// The alphalist of employees: one line per employee with the figures of Form 2316.
pub async fn alphalist_csv(app: &App, year: i32) -> Result<(String, String)> {
    let data = self::year(app, year, None).await?;
    let header = [
        "TIN",
        "Employee no.",
        "Name",
        "Position",
        "Hired",
        "Separated",
        "Gross compensation",
        "13th month pay and other benefits (tax-free)",
        "De minimis and tax-free allowances",
        "SSS, PhilHealth and Pag-IBIG (employee share)",
        "Total non-taxable",
        "Taxable compensation",
        "Tax due",
        "Tax withheld",
        "To collect",
        "To refund",
    ];
    let rows = data.rows.iter().map(|y| {
        vec![
            y.tin.clone(),
            y.employee_number.clone(),
            y.full_name.clone(),
            y.position.clone(),
            y.hired_on.to_string(),
            y.separated_on.map(|d| d.to_string()).unwrap_or_default(),
            csv::amount(y.gross),
            csv::amount(y.benefits_exempt),
            csv::amount(y.allowances),
            csv::amount(y.contributions),
            csv::amount(y.non_taxable),
            csv::amount(y.taxable),
            csv::amount(y.tax_due),
            csv::amount(y.withheld),
            csv::amount(y.difference.max(0)),
            csv::amount((-y.difference).max(0)),
        ]
    });
    Ok((format!("alphalist-{year}.csv"), csv::file(&header, rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annual_tax_follows_the_train_table() {
        assert_eq!(annual_tax(25_000_000), 0);
        // 15% of 50,000 over 250,000.
        assert_eq!(annual_tax(30_000_000), 750_000);
        // 22,500 and 20% of 100,000 over 400,000.
        assert_eq!(annual_tax(50_000_000), 4_250_000);
        assert_eq!(annual_tax(100_000_000), 15_250_000);
        assert_eq!(annual_tax(250_000_000), 55_250_000);
        assert_eq!(annual_tax(900_000_000), 255_250_000);
    }
}
