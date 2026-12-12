use serde_json::{Value, json};

use crate::{
    App,
    dto::evaluation as dto,
    error::{AppError, Result},
    middleware::Auth,
    models::{User, evaluation::Form},
    repositories::{audit, evaluation as repo, setup},
    services::billing::today,
};

pub const MANAGE: &str = "evaluation.manage";
/// Fewer responses than this would let a teacher guess who wrote them.
const MIN_RESPONSES: i64 = 5;

fn bad(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

async fn form(app: &App, id: i64) -> Result<Form> {
    repo::form(&app.db, id).await?.ok_or(AppError::NotFound)
}

fn check_form(f: &mut dto::Form) -> Result<()> {
    if f.closes_on < f.opens_on {
        return Err(bad("The closing date must be on or after the opening date"));
    }
    if f.semester.is_some_and(|s| ![1, 2].contains(&s)) {
        return Err(bad(
            "Choose the first or second semester, or the whole year",
        ));
    }
    for q in &mut f.questions {
        *q = q.trim().to_string();
        if !(3..=300).contains(&q.chars().count()) {
            return Err(bad("Each statement needs 3 to 300 characters"));
        }
    }
    Ok(())
}

/// Adds a form to the current school year, or changes one (`id` is given).
pub async fn save(app: &App, actor: &User, id: Option<i64>, mut f: dto::Form) -> Result<i64> {
    check_form(&mut f)?;
    let mut tx = app.db.begin().await?;
    let id = match id {
        None => {
            let year = setup::current_school_year(&app.db)
                .await?
                .ok_or_else(|| bad("Set the current school year first"))?;
            let id = repo::insert(&mut tx, year.id, &f).await?;
            repo::set_questions(&mut tx, id, &f.questions).await?;
            id
        }
        Some(id) => {
            let answered = repo::lock(&mut tx, id).await?.ok_or(AppError::NotFound)?;
            let old = repo::questions(&app.db, id).await?;
            let same = old.iter().map(|q| &q.text).eq(f.questions.iter());
            if answered && !same {
                return Err(bad(
                    "Students have answered, so the statements can no longer change",
                ));
            }
            repo::update(&mut tx, id, &f).await?;
            if !same {
                repo::set_questions(&mut tx, id, &f.questions).await?;
            }
            id
        }
    };
    tx.commit().await?;
    audit::insert(&app.db, actor.id, "evaluation.save", f.title.trim()).await?;
    announce(app).await?;
    Ok(id)
}

pub async fn delete(app: &App, actor: &User, id: i64) -> Result<()> {
    let f = form(app, id).await?;
    let mut tx = app.db.begin().await?;
    if repo::lock(&mut tx, id).await?.ok_or(AppError::NotFound)? {
        return Err(bad(
            "Students have answered this evaluation, so it has to be kept",
        ));
    }
    repo::delete(&mut tx, id).await?;
    tx.commit().await?;
    audit::insert(&app.db, actor.id, "evaluation.delete", &f.title).await?;
    Ok(())
}

pub async fn announce(app: &App) -> Result<u64> {
    Ok(repo::announce(&app.db, today()).await?)
}

// Students

/// Open forms and the teachers the student rates in each.
pub async fn mine(app: &App, user: &User) -> Result<Value> {
    let teachers = repo::to_rate(&app.db, user.id, today()).await?;
    let mut forms = Vec::new();
    let mut ids: Vec<i64> = teachers.iter().map(|t| t.form_id).collect();
    ids.dedup();
    for id in ids {
        let f = form(app, id).await?;
        forms.push(json!({
            "id": id, "title": f.title, "closes_on": f.closes_on,
            "questions": repo::questions(&app.db, id).await?,
            "teachers": teachers.iter().filter(|t| t.form_id == id).collect::<Vec<_>>(),
        }));
    }
    Ok(json!(forms))
}

pub async fn answer(
    app: &App,
    user: &User,
    form_id: i64,
    teacher_id: i64,
    r: dto::Response,
) -> Result<()> {
    let pair = repo::to_rate(&app.db, user.id, today())
        .await?
        .into_iter()
        .find(|t| t.form_id == form_id && t.teacher_id == teacher_id)
        .ok_or(AppError::NotFound)?;
    if pair.done {
        return Err(AppError::Conflict("You have already rated this teacher"));
    }
    let mut tx = app.db.begin().await?;
    // Stops a second response sent at the same moment.
    repo::insert_done(&mut tx, form_id, user.id, teacher_id).await?;
    let mut asked: Vec<i64> = repo::questions(&app.db, form_id)
        .await?
        .iter()
        .map(|q| q.id)
        .collect();
    let mut answered: Vec<i64> = r.answers.iter().map(|a| a.question_id).collect();
    asked.sort();
    answered.sort();
    if asked != answered || r.answers.iter().any(|a| !(1..=5).contains(&a.score)) {
        return Err(bad("Rate every statement from 1 to 5"));
    }
    repo::insert_response(&mut tx, form_id, teacher_id, &r).await?;
    tx.commit().await?;
    Ok(())
}

// Results

/// A teacher's results. Admin and the Owner see them any time; the teacher only
/// after the evaluation closes, and only with enough responses to stay anonymous.
pub async fn result(app: &App, auth: &Auth, form_id: i64, teacher_id: i64) -> Result<Value> {
    let f = form(app, form_id).await?;
    let manages = auth.can(MANAGE);
    if !manages && (teacher_id != auth.user.id || f.closes_on >= today()) {
        return Err(AppError::NotFound);
    }
    let summary = repo::results(&app.db, form_id, Some(teacher_id))
        .await?
        .pop()
        .ok_or(AppError::NotFound)?;
    if !manages && summary.responses < MIN_RESPONSES {
        return Err(AppError::Forbidden(
            "Too few students answered to show results without giving away who they are",
        ));
    }
    Ok(json!({
        "form": f,
        "summary": summary,
        "questions": repo::question_results(&app.db, form_id, teacher_id).await?,
        "comments": repo::comments(&app.db, form_id, teacher_id).await?,
    }))
}

/// Closed evaluations the signed-in teacher was part of.
pub async fn my_results(app: &App, user: &User) -> Result<Value> {
    let mut out = Vec::new();
    for f in repo::forms(&app.db).await? {
        if f.closes_on >= today() {
            continue;
        }
        if let Some(mut r) = repo::results(&app.db, f.id, Some(user.id)).await?.pop() {
            let enough = r.responses >= MIN_RESPONSES;
            if !enough {
                r.average = None;
            }
            out.push(json!({ "form": f, "summary": r, "enough": enough }));
        }
    }
    Ok(json!(out))
}
