//! Nursery and Kinder progress: the adviser rates each learner on a list of
//! skills, the Registrar checks and releases it, and it prints on the report card.

use std::collections::HashMap;

use futures_util::try_join;

use crate::{
    App, dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{User, checklist::*},
    repositories::{audit, billing as billing_repo, checklist as repo, notifications},
    services::{
        academics::{self, period_name},
        email,
    },
};

/// Beginning, Developing, Consistent.
const RATINGS: [&str; 3] = ["B", "D", "C"];

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

async fn section_for(
    app: &App,
    auth: &Auth,
    id: i64,
    period: i16,
) -> Result<(ChecklistSection, bool)> {
    let section = repo::section(&app.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let adviser = section.adviser_id == Some(auth.user.id);
    if !adviser && !auth.can("grades.view") {
        return Err(AppError::NotFound);
    }
    if section.grade_level_id > 0 {
        return Err(bad("Only Nursery and Kinder are reported on a checklist"));
    }
    if !(1..=section.periods).contains(&period) {
        return Err(bad("The school year does not have that grading period"));
    }
    Ok((section, adviser))
}

fn label(s: &ChecklistSection, period: i16) -> String {
    format!(
        "{} {} checklist, {}",
        s.grade_level,
        s.name,
        period_name(s.periods, period)
    )
}

pub async fn view(app: &App, auth: &Auth, section_id: i64, period: i16) -> Result<ChecklistView> {
    let (section, adviser) = section_for(app, auth, section_id, period).await?;
    let (state, items, mut learners, ratings) = try_join!(
        repo::state(&app.db, section_id, period),
        repo::section_items(&app.db, section_id, period),
        repo::learners(&app.db, section_id, period),
        repo::section_ratings(&app.db, section_id, period),
    )?;
    let mut by_learner: HashMap<i64, HashMap<i64, String>> = HashMap::new();
    for r in ratings {
        by_learner
            .entry(r.enrollment_id)
            .or_default()
            .insert(r.item_id, r.rating);
    }
    for l in &mut learners {
        l.ratings = by_learner.remove(&l.enrollment_id).unwrap_or_default();
    }
    let (status, returned_reason) = state.map_or_else(
        || ("not_started".into(), String::new()),
        |s| (s.status, s.returned_reason),
    );
    Ok(ChecklistView {
        can_edit: adviser && ["not_started", "draft"].contains(&status.as_str()),
        can_manage: auth.can("grades.manage"),
        section,
        period,
        status,
        returned_reason,
        items,
        learners,
    })
}

pub async fn save(
    app: &App,
    auth: &Auth,
    section_id: i64,
    period: i16,
    enrollment_id: i64,
    d: dto::checklist::LearnerRatings,
) -> Result<()> {
    let v = view(app, auth, section_id, period).await?;
    if v.section.adviser_id != Some(auth.user.id) {
        return Err(AppError::Forbidden(
            "Only the adviser fills in the checklist",
        ));
    }
    if !v.learners.iter().any(|l| l.enrollment_id == enrollment_id) {
        return Err(bad(
            "The learner is no longer enrolled in this section. Reload the page.",
        ));
    }
    for (id, rating) in &d.ratings {
        if !RATINGS.contains(&rating.as_str()) {
            return Err(bad("Choose Beginning, Developing or Consistent"));
        }
        if !v.items.iter().any(|i| i.id == *id && i.active) {
            return Err(bad("The list of skills has changed. Reload the page."));
        }
    }
    let ratings: Vec<(i64, String)> = d.ratings.into_iter().collect();
    let mut tx = app.db.begin().await?;
    if repo::lock(&mut tx, section_id, period).await? != "draft" {
        return Err(bad(
            "This checklist was submitted. Ask the Registrar to return it for changes.",
        ));
    }
    repo::save(&mut tx, enrollment_id, period, &ratings, d.remarks.trim()).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn submit(app: &App, auth: &Auth, section_id: i64, period: i16) -> Result<()> {
    let v = view(app, auth, section_id, period).await?;
    if v.section.adviser_id != Some(auth.user.id) {
        return Err(AppError::Forbidden(
            "Only the adviser submits the checklist",
        ));
    }
    if v.learners.is_empty() {
        return Err(bad("No learners are enrolled in this section yet"));
    }
    let missing = v
        .learners
        .iter()
        .filter(|l| {
            v.items
                .iter()
                .any(|i| i.active && !l.ratings.contains_key(&i.id))
        })
        .count();
    if missing > 0 {
        return Err(bad(format!(
            "{missing} learner{} skills that are not rated yet",
            if missing == 1 { " has" } else { "s have" }
        )));
    }
    if !repo::set_status(&app.db, section_id, period, &["draft"], "submitted", "").await? {
        return Err(bad("This checklist was already submitted"));
    }
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.submit",
        &label(&v.section, period),
    )
    .await?;
    Ok(())
}

/// Back to the adviser. After release this also hides the period from families.
pub async fn give_back(
    app: &App,
    auth: &Auth,
    section_id: i64,
    period: i16,
    reason: &str,
) -> Result<()> {
    let (section, _) = section_for(app, auth, section_id, period).await?;
    let reason = reason.trim();
    let from = ["submitted", "released"];
    if !repo::set_status(&app.db, section_id, period, &from, "draft", reason).await? {
        return Err(bad("This checklist is already with the adviser"));
    }
    let what = label(&section, period);
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.return",
        &format!("{what}: {reason}"),
    )
    .await?;
    if let Some(adviser) = section.adviser_id {
        let text = format!("The Registrar returned the {what} for changes: {reason}");
        notifications::insert(&app.db, adviser, "Checklist returned", &text).await?;
    }
    Ok(())
}

/// Shows the period on the report cards of the section and tells the families.
pub async fn release(
    app: &App,
    auth: &Auth,
    section_id: i64,
    period: i16,
) -> Result<Vec<email::Mail>> {
    let (section, _) = section_for(app, auth, section_id, period).await?;
    if !repo::set_status(&app.db, section_id, period, &["submitted"], "released", "").await? {
        return Err(bad("Only a submitted checklist can be released"));
    }
    audit::insert(
        &app.db,
        auth.user.id,
        "grades.release",
        &label(&section, period),
    )
    .await?;
    let period = period_name(section.periods, period);
    let mut mails = Vec::new();
    for l in repo::learners(&app.db, section_id, 1).await? {
        let text = format!("The {period} progress of {} is on the report card.", l.name);
        for user in billing_repo::family_user_ids(&app.db, l.enrollment_id).await? {
            notifications::insert(&app.db, user, "Report card updated", &text).await?;
        }
        mails.extend(
            academics::report_card_mail(app, l.enrollment_id, "Report card updated", &text).await?,
        );
    }
    Ok(mails)
}

pub async fn card(
    app: &App,
    enrollment_id: i64,
    section_id: i64,
    grade_level_id: i32,
    staff: bool,
) -> Result<CardChecklist> {
    let statuses: &[&str] = if staff {
        &["submitted", "released"]
    } else {
        &["released"]
    };
    let (items, ratings, remarks) = try_join!(
        repo::card_items(&app.db, enrollment_id, grade_level_id),
        repo::card_ratings(&app.db, enrollment_id, section_id, statuses),
        repo::card_remarks(&app.db, enrollment_id, section_id, statuses),
    )?;
    let mut by_item: HashMap<i64, [Option<String>; 4]> = HashMap::new();
    for r in ratings {
        by_item.entry(r.item_id).or_default()[(r.period - 1) as usize] = Some(r.rating);
    }
    // Before anything is released the card says so, instead of an empty table.
    let nothing = by_item.is_empty();
    Ok(CardChecklist {
        skills: items
            .into_iter()
            .filter(|_| !nothing)
            .filter_map(|i| {
                let ratings = by_item.remove(&i.id);
                (i.active || ratings.is_some()).then(|| CardSkill {
                    area: i.area,
                    skill: i.skill,
                    ratings: ratings.unwrap_or_default(),
                })
            })
            .collect(),
        remarks,
    })
}

pub async fn set_items(
    app: &App,
    actor: &User,
    grade_level_id: i32,
    d: dto::checklist::Skills,
) -> Result<()> {
    if !(-2..=0).contains(&grade_level_id) {
        return Err(bad("Only Nursery and Kinder are reported on a checklist"));
    }
    if d.items
        .iter()
        .any(|s| s.area.trim().is_empty() || s.skill.trim().is_empty())
    {
        return Err(bad(
            "Fill in every area and skill, or remove the empty ones",
        ));
    }
    let level = crate::repositories::setup::grade_levels(&app.db)
        .await?
        .into_iter()
        .find(|g| g.id == grade_level_id)
        .ok_or(AppError::NotFound)?;
    let mut tx = app.db.begin().await?;
    repo::set_items(&mut tx, grade_level_id, &d.items).await?;
    tx.commit().await?;
    audit::insert(
        &app.db,
        actor.id,
        "setup.checklist",
        &format!("{}: {} skills", level.name, d.items.len()),
    )
    .await?;
    Ok(())
}
