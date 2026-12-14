//! Students a school already has, from a file. Every line is checked the way the
//! application form is, and all problems are reported together.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use validator::ValidateEmail;

use crate::{
    App,
    dto::import::{Import, Row},
    error::{AppError, Result},
    models::User,
    repositories::{
        audit,
        import::{self as repo, Section, Student},
        setup,
    },
    services::{academics::parse_day, billing::peso, billing::today, enrollment::normalize_phone},
};

const MOST_ROWS: usize = 1000;

#[derive(Serialize)]
pub struct Problem {
    pub line: i32,
    pub reason: String,
}

#[derive(Serialize, Default)]
pub struct Checked {
    /// Lines that can be imported, or that were.
    pub ready: usize,
    pub saved: bool,
    /// How many of them are in each section, for a last look.
    pub sections: Vec<(String, usize)>,
    pub problems: Vec<Problem>,
}

/// "Grade 7", "g7" and "7" are 7. Nursery is -2, Kinder 1 is -1, and Kinder 2, also
/// written Kinder, K or Prep, is 0.
fn parse_grade(text: &str) -> Option<i32> {
    let text = text.trim().to_lowercase();
    let plain: String = text.chars().filter(|c| c.is_alphanumeric()).collect();
    match plain.as_str() {
        "nursery" | "n" => return Some(-2),
        "kinder1" | "kindergarten1" | "k1" => return Some(-1),
        "k" | "kinder" | "kindergarten" | "kinder2" | "kindergarten2" | "k2" | "prep"
        | "preparatory" | "kinder2prep" | "kinder2preparatory" => return Some(0),
        _ => {}
    }
    let number = text.trim_start_matches("grade").trim_start_matches('g');
    number.trim().parse().ok().filter(|n| (1..=12).contains(n))
}

/// "12,500.50" as centavos.
fn parse_amount(text: &str) -> Option<i64> {
    let plain: String = text
        .trim()
        .trim_start_matches(['₱', 'P'])
        .replace([',', ' '], "");
    let (whole, cents) = plain.split_once('.').unwrap_or((&plain, ""));
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || whole.len() > 9 || cents.len() > 2 || !(cents.is_empty() || digits(cents))
    {
        return None;
    }
    Some(whole.parse::<i64>().ok()? * 100 + format!("{cents:0<2}").parse::<i64>().ok()?)
}

/// A spreadsheet drops the first 0 of a mobile number.
fn parse_phone(text: &str) -> Option<String> {
    let text = text.trim();
    let padded = if text.starts_with('9') && text.len() == 10 {
        format!("0{text}")
    } else {
        text.to_owned()
    };
    normalize_phone(&padded)
}

/// What the lines are checked against, and what earlier lines already took.
struct Known<'a> {
    sections: &'a [Section],
    numbers: HashSet<String>,
    lrns: HashMap<String, String>,
    people: HashMap<(String, NaiveDate), String>,
    emails: HashSet<String>,
    places: HashMap<i64, i64>,
}

fn check(
    row: &Row,
    known: &mut Known,
    today: NaiveDate,
) -> std::result::Result<Student, Vec<String>> {
    let mut wrong: Vec<String> = Vec::new();
    let mut need = |value: &str, name: &str, min: usize, max: usize| -> String {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() && min > 0 {
            wrong.push(format!("{name} is blank"));
        } else if value.chars().count() < min || value.chars().count() > max {
            wrong.push(format!(
                "{name} is too {}",
                if value.len() < min { "short" } else { "long" }
            ));
        }
        value
    };
    let last_name = need(&row.last_name, "Last name", 1, 60);
    let first_name = need(&row.first_name, "First name", 1, 60);
    let middle_name = need(&row.middle_name, "Middle name", 0, 60);
    let suffix = need(&row.suffix, "Suffix", 0, 10);
    let address = need(&row.address, "Address", 5, 200);
    let guardian_name = need(&row.guardian_name, "Guardian name", 2, 120);
    let guardian_relationship = need(&row.guardian_relationship, "Relationship", 2, 40);

    let sex = match row.sex.trim().to_lowercase().as_str() {
        "m" | "male" => "male",
        "f" | "female" => "female",
        _ => {
            wrong.push("Sex must be Male or Female".into());
            ""
        }
    };
    let birthdate = parse_day(&row.birthdate)
        .filter(|d| (3..=25).contains(&today.years_since(*d).unwrap_or(0)));
    if birthdate.is_none() {
        wrong.push("Birthdate must be a date such as 2014-03-25 or 03/25/2014".into());
    }
    let lrn = row.lrn.trim().trim_start_matches('\'');
    let lrn = (!lrn.is_empty()).then(|| lrn.to_owned());
    if let Some(l) = &lrn {
        if l.len() != 12 || !l.chars().all(|c| c.is_ascii_digit()) {
            wrong.push(
                "LRN must have 12 digits. In a spreadsheet, format the column as text".into(),
            );
        } else if let Some(other) = known.lrns.get(l) {
            wrong.push(format!("LRN is already used by {other}"));
        }
    }
    let number = row.student_number.trim().to_owned();
    if number.len() > 30 || number.contains('@') {
        wrong.push("Student number is not valid".into());
    } else if !number.is_empty() && known.numbers.contains(&number) {
        wrong.push("Student number is already used".into());
    }
    let guardian_email = row.guardian_email.trim().to_lowercase();
    if !guardian_email.validate_email() {
        wrong.push("Guardian email is missing or not valid".into());
    }
    let email = row.student_email.trim().to_lowercase();
    let email = (!email.is_empty()).then_some(email);
    if let Some(e) = &email {
        if !e.validate_email() {
            wrong.push("Student email is not valid".into());
        } else if known.emails.contains(e) || *e == guardian_email {
            wrong.push("Student email is already used by another person".into());
        }
    }
    let guardian_phone = parse_phone(&row.guardian_phone).unwrap_or_else(|| {
        wrong.push("Guardian mobile must be a number such as 0917 123 4567".into());
        String::new()
    });

    let wanted = row.section.trim().to_lowercase();
    let section = known
        .sections
        .iter()
        .find(|s| s.name.to_lowercase() == wanted);
    let mut paid_centavos = 0;
    match section {
        None if wanted.is_empty() => wrong.push("Section is blank".into()),
        None => wrong.push(format!(
            "There is no section {} in this school year",
            row.section.trim()
        )),
        Some(s) => {
            if parse_grade(&row.grade_level) != Some(s.grade_level_id) {
                wrong.push(format!("Section {} is for {}", s.name, s.grade_level));
            }
            match (s.fees_centavos, parse_amount(&row.paid)) {
                (None, _) => wrong.push(format!("Set the fees of {} first", s.grade_level)),
                (_, None) => wrong.push("Paid so far must be an amount, or 0".into()),
                (Some(fees), Some(paid)) if paid > fees => wrong.push(format!(
                    "Paid so far is more than the {} fees of {}",
                    peso(fees),
                    s.grade_level
                )),
                (_, Some(paid)) => paid_centavos = paid,
            }
        }
    }
    let person = birthdate.map(|d| (format!("{last_name}|{first_name}").to_lowercase(), d));
    if let Some(other) = person.as_ref().and_then(|p| known.people.get(p)) {
        wrong.push(format!("The same name and birthdate is already {other}"));
    }
    if wrong.is_empty()
        && let Some(s) = section
    {
        let taken = known.places.entry(s.id).or_insert(s.filled);
        if *taken >= i64::from(s.capacity) {
            wrong.push(format!(
                "Section {} has no more places ({})",
                s.name, s.capacity
            ));
        } else {
            *taken += 1;
        }
    }
    let (true, Some(section), Some(birthdate), Some(person)) =
        (wrong.is_empty(), section, birthdate, person)
    else {
        return Err(wrong);
    };

    // Later lines cannot repeat what this one uses.
    let here = format!("line {}", row.line);
    if !number.is_empty() {
        known.numbers.insert(number.clone());
    }
    if let Some(l) = &lrn {
        known.lrns.insert(l.clone(), here.clone());
    }
    if let Some(e) = &email {
        known.emails.insert(e.clone());
    }
    known.people.insert(person, here);
    Ok(Student {
        student_number: number,
        lrn,
        last_name,
        first_name,
        middle_name,
        suffix,
        sex: sex.into(),
        birthdate,
        address,
        email,
        section_id: section.id,
        grade_level_id: section.grade_level_id,
        strand: section.strand.clone(),
        guardian_name,
        guardian_relationship,
        guardian_email,
        guardian_phone,
        paid_centavos,
    })
}

/// Checks the lines and, with `save`, imports those without problems together.
/// Nobody is emailed: families set their first password from the sign-in page.
pub async fn students(app: &App, actor: &User, input: Import) -> Result<Checked> {
    if input.rows.is_empty() || input.rows.len() > MOST_ROWS {
        return Err(AppError::BadRequest(format!(
            "The file needs at least one student, and at most {MOST_ROWS} at a time"
        )));
    }
    if input.save && !input.consent {
        return Err(AppError::BadRequest(
            "Confirm that the school has the families' consent".into(),
        ));
    }
    let year = setup::school_year(&app.db, input.school_year_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let mut tx = app.db.begin().await?;
    let sections = repo::sections(&mut tx, year.id).await?;
    let registered = repo::registered(&mut tx).await?;
    let emails: Vec<String> = input
        .rows
        .iter()
        .flat_map(|r| [&r.guardian_email, &r.student_email])
        .map(|e| e.trim().to_lowercase())
        .filter(|e| !e.is_empty())
        .collect();
    let accounts = repo::accounts(&mut tx, &emails).await?;

    let mut known = Known {
        sections: &sections,
        numbers: registered.iter().map(|r| r.0.clone()).collect(),
        lrns: registered
            .iter()
            .filter_map(|r| Some((r.1.clone()?, format!("student no. {}", r.0))))
            .collect(),
        people: registered
            .iter()
            .map(|r| ((r.2.clone(), r.3), format!("student no. {}", r.0)))
            .collect(),
        emails: accounts.keys().cloned().collect(),
        places: HashMap::new(),
    };
    // A guardian's email cannot also be a student's, on whichever line it comes.
    known.emails.extend(
        input
            .rows
            .iter()
            .map(|r| r.guardian_email.trim().to_lowercase()),
    );
    let student_emails: HashSet<String> = input
        .rows
        .iter()
        .map(|r| r.student_email.trim().to_lowercase())
        .filter(|e| !e.is_empty())
        .collect();

    let mut out = Checked::default();
    let mut good = Vec::new();
    for row in &input.rows {
        let email = row.guardian_email.trim().to_lowercase();
        if student_emails.contains(&email) || accounts.get(&email).is_some_and(|(_, ok)| !ok) {
            out.problems.push(Problem {
                line: row.line,
                reason: "Guardian email belongs to a student or system account".into(),
            });
            continue;
        }
        match check(row, &mut known, today()) {
            Ok(s) => good.push(s),
            Err(reasons) => out
                .problems
                .extend(reasons.into_iter().map(|reason| Problem {
                    line: row.line,
                    reason,
                })),
        }
    }
    out.ready = good.len();
    for s in &sections {
        let n = good.iter().filter(|g| g.section_id == s.id).count();
        if n > 0 {
            out.sections
                .push((format!("{} {}", s.grade_level, s.name), n));
        }
    }
    if !input.save || good.is_empty() {
        return Ok(out);
    }

    // Students without a number of their own get the next free ones.
    let mut missing = good.iter().filter(|s| s.student_number.is_empty()).count();
    let mut free = Vec::new();
    while missing > 0 {
        for n in repo::next_numbers(&mut tx, missing).await? {
            let number = format!("{}-{n:05}", year.starts_on.year());
            if !known.numbers.contains(&number) {
                free.push(number);
                missing -= 1;
            }
        }
    }
    let mut free = free.into_iter();
    for s in good.iter_mut().filter(|s| s.student_number.is_empty()) {
        s.student_number = free.next().unwrap_or_default();
    }
    repo::save(&mut tx, year.id, actor.id, &good, &accounts).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "enrollment.import",
        &format!("{} students into {}", good.len(), year.name),
    )
    .await?;
    out.saved = true;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_spreadsheets_export() {
        assert_eq!(parse_grade("Grade 7"), Some(7));
        assert_eq!(parse_grade(" g10 "), Some(10));
        assert_eq!(parse_grade("Kinder"), Some(0));
        assert_eq!(parse_grade("Kinder 2 (Prep)"), Some(0));
        assert_eq!(parse_grade("Kinder 2/Preparatory"), Some(0));
        assert_eq!(parse_grade("kinder 1"), Some(-1));
        assert_eq!(parse_grade("Nursery"), Some(-2));
        assert_eq!(parse_grade("13"), None);
        assert_eq!(parse_amount("₱12,500.5"), Some(1250050));
        assert_eq!(parse_amount("0"), Some(0));
        assert_eq!(parse_amount(""), None);
        assert_eq!(parse_amount("-5"), None);
        assert_eq!(parse_amount("1.234"), None);
        assert_eq!(parse_phone("9171234567").as_deref(), Some("09171234567"));
        assert_eq!(parse_phone("123"), None);
    }
}
