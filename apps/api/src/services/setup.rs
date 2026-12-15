use chrono::NaiveTime;

use crate::{
    App,
    dto::setup as dto,
    error::{AppError, Result},
    models::{
        User,
        setup::{GradeLevel, SchoolYear},
    },
    repositories::{
        audit, settings,
        setup::{self as repo, Booking, Clash, Table},
    },
    services::academics,
};

pub const STRANDS: [&str; 5] = ["STEM", "ABM", "HUMSS", "GAS", "TVL"];

const DAYS: [&str; 6] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn bad(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

fn found(rows: u64) -> Result<()> {
    if rows == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(())
    }
}

fn is_senior_high(grade_level_id: i32) -> bool {
    grade_level_id >= 11
}

pub async fn current_school_year(app: &App) -> Result<SchoolYear> {
    repo::current_school_year(&app.db)
        .await?
        .ok_or_else(|| bad("Set up a school year first"))
}

// School years

fn check_dates(y: &dto::SchoolYear) -> Result<()> {
    if y.ends_on <= y.starts_on {
        return Err(bad("The end date must be after the start date"));
    }
    let starts = &y.period_starts;
    if starts.is_empty() {
        return Ok(());
    }
    if starts.len() != usize::try_from(y.periods - 1).unwrap_or(0) {
        return Err(bad(
            "Enter the start of every grading period after the first, or none",
        ));
    }
    let mut before = y.starts_on;
    for &day in starts {
        if day <= before || day > y.ends_on {
            return Err(bad(
                "Each grading period must start after the one before it and within the school year",
            ));
        }
        before = day;
    }
    Ok(())
}

pub async fn create_school_year(app: &App, actor: &User, y: dto::SchoolYear) -> Result<i64> {
    check_dates(&y)?;
    let id = repo::insert_school_year(&app.db, &y).await?;
    audit::insert(&app.db, actor.id, "setup.school_year.create", y.name.trim()).await?;
    Ok(id)
}

pub async fn update_school_year(
    app: &App,
    actor: &User,
    id: i64,
    y: dto::SchoolYear,
) -> Result<()> {
    check_dates(&y)?;
    let before = repo::school_year(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if before.periods != y.periods && repo::periods_in_use(&app.db, id).await? {
        return Err(bad(
            "This school year already has grades or Senior High subjects, so its grading periods can no longer change",
        ));
    }
    if before.grading_rules_id != y.grading_rules_id && repo::has_grades(&app.db, id).await? {
        return Err(bad(
            "This school year already has class records, so its grading rules can no longer change",
        ));
    }
    found(repo::update_school_year(&app.db, id, &y).await?)?;
    audit::insert(&app.db, actor.id, "setup.school_year.update", y.name.trim()).await?;
    Ok(())
}

/// Corrects a set of grading rules, as long as no grade was submitted under it.
pub async fn set_grading_rules(
    app: &App,
    actor: &User,
    id: i32,
    r: dto::GradingRules,
) -> Result<()> {
    let rules = repo::grading_rules(&app.db).await?;
    let before = rules
        .iter()
        .find(|b| b.id == id)
        .ok_or(AppError::NotFound)?;
    if id == 1 {
        return Err(bad("The rules of 2015 are official and stay as they are"));
    }
    if before.in_use {
        return Err(bad(
            "Grades were already submitted under these rules, so they can no longer change",
        ));
    }
    for w in &r.weights {
        if w.ww < 0 || w.pt < 0 || w.qa < 0 || w.ww + w.pt + w.qa != 100 {
            return Err(bad("The three weights of each group must add up to 100"));
        }
    }
    let mut tx = app.db.begin().await?;
    repo::set_grading_rules(&mut tx, id, &r).await?;
    tx.commit().await?;
    let status = if r.confirmed {
        "confirmed"
    } else {
        "provisional"
    };
    audit::insert(
        &app.db,
        actor.id,
        "setup.grading_rules.update",
        &format!("{}, {status}", before.name),
    )
    .await?;
    Ok(())
}

pub async fn set_current_school_year(app: &App, actor: &User, id: i64) -> Result<()> {
    let mut tx = app.db.begin().await?;
    found(repo::set_current_school_year(&mut tx, id).await?)?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.school_year.current",
        &id.to_string(),
    )
    .await?;
    Ok(())
}

// Subjects and rooms

pub async fn save_subject(
    app: &App,
    actor: &User,
    id: Option<i64>,
    mut s: dto::Subject,
) -> Result<i64> {
    let senior = is_senior_high(s.grade_level_id);
    if s.grading_group.is_empty() {
        s.grading_group = if senior { "shs_core" } else { "languages" }.into();
    }
    match academics::GROUPS.contains(&s.grading_group.as_str()) {
        false => return Err(bad("Choose the grading group")),
        true if senior != s.grading_group.starts_with("shs_") => {
            return Err(bad(if senior {
                "Choose a Senior High grading group"
            } else {
                "Senior High grading groups are only for Grades 11 and 12"
            }));
        }
        _ => {}
    }
    if let Some(whole) = s.part_of {
        let whole = repo::subject(&app.db, whole)
            .await?
            .ok_or_else(|| bad("Choose the subject this is a part of"))?;
        if Some(whole.id) == id || whole.grade_level_id != s.grade_level_id {
            return Err(bad(
                "A part belongs to another subject of the same grade level",
            ));
        }
        if whole.part_of.is_some() {
            return Err(bad(
                "That subject is itself a part. Choose the whole subject, such as MAPEH",
            ));
        }
        if let Some(id) = id
            && repo::has_parts(&app.db, id).await?
        {
            return Err(bad(
                "This subject has parts of its own, so it cannot be a part",
            ));
        }
    }
    let id = match id {
        Some(id) => {
            found(repo::update_subject(&app.db, id, &s).await?)?;
            id
        }
        None => repo::insert_subject(&app.db, &s).await?,
    };
    audit::insert(
        &app.db,
        actor.id,
        "setup.subject.save",
        &format!("{} {}", s.code.trim(), s.name.trim()),
    )
    .await?;
    Ok(id)
}

pub async fn save_room(app: &App, actor: &User, id: Option<i64>, r: dto::Room) -> Result<i64> {
    let name = r.name.trim();
    let id = match id {
        Some(id) => {
            found(repo::update_room(&app.db, id, name).await?)?;
            id
        }
        None => repo::insert_room(&app.db, name).await?,
    };
    audit::insert(&app.db, actor.id, "setup.room.save", name).await?;
    Ok(id)
}

pub async fn delete(app: &App, actor: &User, table: Table, id: i64) -> Result<()> {
    found(repo::delete(&app.db, table, id).await?)?;
    let name = match table {
        Table::Subject => "subject",
        Table::Room => "room",
        Table::Section => "section",
        Table::Offering => "offering",
        Table::Slot => "slot",
        Table::Fee => "fee",
    };
    audit::insert(
        &app.db,
        actor.id,
        &format!("setup.{name}.delete"),
        &id.to_string(),
    )
    .await?;
    Ok(())
}

// Sections

async fn check_section(app: &App, grade_level_id: i32, d: &dto::SectionDetails) -> Result<()> {
    match (&d.strand, is_senior_high(grade_level_id)) {
        (None, true) => return Err(bad("Choose a strand for a Senior High section")),
        (Some(_), false) => return Err(bad("Only Senior High sections have a strand")),
        (Some(s), true) if !STRANDS.contains(&s.as_str()) => return Err(bad("Unknown strand")),
        _ => {}
    }
    if let Some(adviser) = d.adviser_id
        && !repo::is_active_faculty(&app.db, adviser).await?
    {
        return Err(bad("The adviser must be an active faculty member"));
    }
    Ok(())
}

/// Turning a level off hides it from new applications, re-enrollment and new
/// sections. Its records stay, and so do the students already in it.
pub async fn set_grade_levels(app: &App, actor: &User, o: dto::Offered) -> Result<()> {
    let names: Vec<_> = repo::grade_levels(&app.db)
        .await?
        .into_iter()
        .filter(|g| o.offered.contains(&g.id))
        .map(|g| g.name)
        .collect();
    if names.is_empty() {
        return Err(bad("Choose at least one grade level"));
    }
    // In the usual order, each once.
    let strands: Option<Vec<String>> = o.strands.map(|chosen| {
        STRANDS
            .iter()
            .filter(|s| chosen.iter().any(|c| c == *s))
            .map(|s| s.to_string())
            .collect()
    });
    if strands.as_ref().is_some_and(Vec::is_empty) {
        return Err(bad("Choose at least one strand"));
    }
    repo::set_offered(&app.db, &o.offered, strands.as_deref()).await?;
    let strands = strands.map_or(String::new(), |s| format!(". Strands: {}", s.join(", ")));
    audit::insert(
        &app.db,
        actor.id,
        "setup.grade_levels",
        &format!("Offered: {}{strands}", names.join(", ")),
    )
    .await?;
    Ok(())
}

/// Refuses a strand the school does not offer.
pub async fn offers_strand(app: &App, strand: Option<&str>) -> Result<()> {
    match strand {
        Some(s) if !settings::strands(&app.db).await?.iter().any(|o| o == s) => {
            Err(bad("The school does not offer this strand"))
        }
        _ => Ok(()),
    }
}

/// The grade level, if the school offers it.
pub async fn offered(app: &App, grade_level_id: i32) -> Result<GradeLevel> {
    repo::offered_grade_level(&app.db, grade_level_id)
        .await?
        .ok_or_else(|| bad("The school does not offer this grade level"))
}

pub async fn create_section(app: &App, actor: &User, s: dto::NewSection) -> Result<i64> {
    offered(app, s.grade_level_id).await?;
    offers_strand(app, s.details.strand.as_deref()).await?;
    check_section(app, s.grade_level_id, &s.details).await?;
    let id = repo::insert_section(&app.db, &s).await?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.section.create",
        s.details.name.trim(),
    )
    .await?;
    Ok(id)
}

pub async fn update_section(
    app: &App,
    actor: &User,
    id: i64,
    d: dto::SectionDetails,
) -> Result<()> {
    let section = repo::section(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_section(app, section.grade_level_id, &d).await?;
    // A section keeps a strand that was turned off since.
    if d.strand != section.strand {
        offers_strand(app, d.strand.as_deref()).await?;
    }
    repo::update_section(&app.db, id, &d).await?;
    audit::insert(&app.db, actor.id, "setup.section.update", d.name.trim()).await?;
    Ok(())
}

// Offerings (teaching loads) and the weekly schedule

async fn check_offering(
    app: &App,
    school_year_id: i64,
    grade_level_id: i32,
    d: &dto::OfferingDetails,
) -> Result<()> {
    let periods = repo::school_year(&app.db, school_year_id)
        .await?
        .ok_or(AppError::NotFound)?
        .periods;
    let parts = if periods == 3 { 3 } else { 2 };
    match (d.semester, is_senior_high(grade_level_id)) {
        // With terms, Senior High subjects can also run the whole year.
        (None, true) if periods != 3 => {
            return Err(bad("Choose the semester for a Senior High subject"));
        }
        (Some(_), false) => {
            return Err(bad("Only Senior High subjects run for a part of the year"));
        }
        (Some(s), true) if !(1..=parts).contains(&s) => {
            return Err(bad("The school year does not have that semester or term"));
        }
        _ => {}
    }
    if let Some(teacher) = d.teacher_id
        && !repo::is_active_faculty(&app.db, teacher).await?
    {
        return Err(bad("The teacher must be an active faculty member"));
    }
    Ok(())
}

pub async fn create_offering(app: &App, actor: &User, o: dto::NewOffering) -> Result<i64> {
    let section = repo::section(&app.db, o.section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let subject = repo::subject(&app.db, o.subject_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if subject.grade_level_id != section.grade_level_id {
        return Err(bad("That subject belongs to a different grade level"));
    }
    check_offering(
        app,
        section.school_year_id,
        section.grade_level_id,
        &o.details,
    )
    .await?;
    let id = repo::insert_offering(&app.db, &o)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => {
                bad("This section already has that subject for that part of the year")
            }
            other => other,
        })?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.offering.create",
        &format!("{} {}", section.name, subject.code),
    )
    .await?;
    Ok(id)
}

/// Changing the teacher or semester can create clashes in existing slots, so
/// every slot is re-checked before the change is saved.
pub async fn update_offering(
    app: &App,
    actor: &User,
    id: i64,
    d: dto::OfferingDetails,
) -> Result<()> {
    let offering = repo::offering(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let section = repo::section(&app.db, offering.section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    check_offering(app, section.school_year_id, section.grade_level_id, &d).await?;

    let mut tx = app.db.begin().await?;
    repo::lock_schedule(&mut tx, section.school_year_id).await?;
    for slot in repo::offering_slots(&mut tx, id).await? {
        let booking = Booking {
            school_year_id: section.school_year_id,
            section_id: section.id,
            teacher_id: d.teacher_id,
            semester: d.semester,
            day: slot.day,
            starts_at: slot.starts_at,
            ends_at: slot.ends_at,
            room_id: slot.room_id,
            slot_id: Some(slot.id),
        };
        if let Some(clash) = repo::find_clash(&mut tx, &booking).await? {
            return Err(AppError::BadRequest(describe(&clash)));
        }
    }
    repo::update_offering(&mut tx, id, &d).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.offering.update",
        &format!("{} {}", section.name, offering.subject_code),
    )
    .await?;
    Ok(())
}

pub fn parse_time(value: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(value, "%H:%M").map_err(|_| bad("Enter times as HH:MM"))
}

pub fn describe(c: &Clash) -> String {
    let mut shared = Vec::new();
    if c.same_section {
        shared.push("the same section");
    }
    if c.same_teacher {
        shared.push("the same teacher");
    }
    if c.same_room {
        shared.push("the same room");
    }
    format!(
        "This overlaps {} ({}) on {} {}-{}, which has {}",
        c.subject,
        c.section,
        DAYS[(c.day - 1) as usize],
        c.starts_at.format("%H:%M"),
        c.ends_at.format("%H:%M"),
        shared.join(" and ")
    )
}

pub async fn add_slot(app: &App, actor: &User, offering_id: i64, s: dto::Slot) -> Result<i64> {
    let (starts_at, ends_at) = (parse_time(&s.starts_at)?, parse_time(&s.ends_at)?);
    if ends_at <= starts_at {
        return Err(bad("The end time must be after the start time"));
    }
    let offering = repo::offering(&app.db, offering_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let section = repo::section(&app.db, offering.section_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let booking = Booking {
        school_year_id: section.school_year_id,
        section_id: section.id,
        teacher_id: offering.teacher_id,
        semester: offering.semester,
        day: s.day,
        starts_at,
        ends_at,
        room_id: s.room_id,
        slot_id: None,
    };

    let mut tx = app.db.begin().await?;
    repo::lock_schedule(&mut tx, section.school_year_id).await?;
    if let Some(clash) = repo::find_clash(&mut tx, &booking).await? {
        return Err(AppError::BadRequest(describe(&clash)));
    }
    let id = repo::insert_slot(&mut tx, offering_id, &booking).await?;
    tx.commit().await?;
    let detail = format!(
        "{} {} {} {}",
        section.name,
        offering.subject_code,
        DAYS[(s.day - 1) as usize],
        s.starts_at
    );
    audit::insert(&app.db, actor.id, "setup.slot.create", &detail).await?;
    Ok(id)
}

// Fees

pub async fn create_fee(app: &App, actor: &User, f: dto::NewFee) -> Result<i64> {
    let id = repo::insert_fee(&app.db, &f).await?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.fee.create",
        &format!("{} {}", f.details.name.trim(), f.details.amount_centavos),
    )
    .await?;
    Ok(id)
}

pub async fn update_fee(app: &App, actor: &User, id: i64, d: dto::FeeDetails) -> Result<()> {
    found(repo::update_fee(&app.db, id, &d).await?)?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.fee.update",
        &format!("{} {}", d.name.trim(), d.amount_centavos),
    )
    .await?;
    Ok(())
}
