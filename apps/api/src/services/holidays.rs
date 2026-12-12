//! Philippine holidays from Google's public holiday calendar. It needs no key
//! and, unlike the free JSON services, has the Eid dates and All Souls' Day.

use chrono::{Datelike, NaiveDate};
use serde::Serialize;

use crate::{
    App,
    error::{AppError, Result},
    repositories::hr as repo,
};

const CALENDAR: &str = "https://calendar.google.com/calendar/ical/en.philippines%23holiday%40group.v.calendar.google.com/public/basic.ics";

/// Listed as public, but not a day off for every school.
const CHECK: [(&str, &str); 5] = [
    ("Isra", "Muslim areas only"),
    ("Amun Jadid", "Muslim areas only"),
    ("Maulid", "Muslim areas only"),
    ("People Power", "Usually a special working day"),
    ("al-Adha Holiday", "Second day, check the proclamation"),
];

/// Regular holidays by law. The rest are special non-working days.
const REGULAR: [&str; 11] = [
    "New Year's Day",
    "Maundy Thursday",
    "Good Friday",
    "Day of Valor",
    "Labor Day",
    "Independence Day",
    "National Heroes",
    "Bonifacio Day",
    "Christmas Day",
    "Rizal Day",
    "Eid al-",
];

#[derive(Serialize, Debug, PartialEq)]
pub struct Found {
    pub day: NaiveDate,
    pub name: String,
    pub regular: bool,
    /// Why someone should check this one before adding it.
    pub note: Option<&'static str>,
    pub added: bool,
}

/// The public holidays of a year in an iCalendar file, without observances.
fn parse(ics: &str, year: i32) -> Vec<Found> {
    // Long lines continue on the next one after a space.
    let text = ics.replace("\r\n", "\n").replace("\n ", "");
    let mut found: Vec<Found> = text
        .split("BEGIN:VEVENT")
        .skip(1)
        .filter_map(|event| {
            let field = |key: &str| event.lines().find_map(|l| l.strip_prefix(key));
            let day = field("DTSTART;VALUE=DATE:")?;
            let day = NaiveDate::parse_from_str(day, "%Y%m%d").ok()?;
            let about = field("DESCRIPTION:")?;
            if day.year() != year || !about.starts_with("Public holiday") {
                return None;
            }
            let name = field("SUMMARY:")?.replace('\\', "");
            let note = CHECK
                .iter()
                .find(|(part, _)| name.contains(part))
                .map(|c| c.1)
                .or(about.contains("tentative").then_some("Date not final"));
            let regular = REGULAR.iter().any(|r| name.contains(r)) && !name.contains("Lunar");
            Some(Found {
                day,
                regular,
                name: name.replace(" (tentative)", ""),
                note,
                added: false,
            })
        })
        .collect();
    found.sort_by_key(|f| f.day);
    found
}

/// The holidays of a year for review. Nothing is saved here.
pub async fn philippines(app: &App, year: i32) -> Result<Vec<Found>> {
    let fetch = async {
        app.http
            .get(CALENDAR)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await
    };
    let ics = fetch.await.map_err(|e| {
        log::warn!("could not read the holiday calendar: {e}");
        AppError::BadRequest(
            "The holiday calendar could not be reached. Try again later, or add holidays by hand."
                .into(),
        )
    })?;
    let mut found = parse(&ics, year);
    let first = NaiveDate::from_ymd_opt(year, 1, 1).ok_or(AppError::NotFound)?;
    let last = NaiveDate::from_ymd_opt(year, 12, 31).ok_or(AppError::NotFound)?;
    let saved = repo::holidays(&app.db, first, last).await?;
    for f in &mut found {
        f.added = saved.iter().any(|h| h.day == f.day);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_public_holidays_of_the_year() {
        let event = |day: &str, about: &str, name: &str| {
            format!(
                "BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:{day}\r\nDESCRIPTION:{about}\r\nSUMMARY:{name}\r\nEND:VEVENT\r\n"
            )
        };
        let ics = [
            event("20271225", "Public holiday", "Christmas Day"),
            event(
                "20270517",
                "Public holiday\\nDate is tenta\r\n tive and may change.",
                "Eid al-Adha (tentative)",
            ),
            event("20270225", "Public holiday", "People Power Anniversary"),
            event(
                "20270328",
                "Observance\\nTo hide observances",
                "Easter Sunday",
            ),
            event("20261225", "Public holiday", "Christmas Day"),
        ]
        .concat();
        let found = parse(&ics, 2027);
        let short: Vec<_> = found
            .iter()
            .map(|f| (f.day.to_string(), f.name.as_str(), f.regular, f.note))
            .collect();
        assert_eq!(
            short,
            [
                (
                    "2027-02-25".into(),
                    "People Power Anniversary",
                    false,
                    Some("Usually a special working day")
                ),
                (
                    "2027-05-17".into(),
                    "Eid al-Adha",
                    true,
                    Some("Date not final")
                ),
                ("2027-12-25".into(), "Christmas Day", true, None),
            ]
        );
        assert!(parse("<html>not a calendar</html>", 2027).is_empty());
    }
}
