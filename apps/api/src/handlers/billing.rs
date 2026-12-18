use std::time::Duration;

use actix_multipart::Multipart;
use actix_web::{
    HttpResponse,
    http::header::{
        self, Charset, ContentDisposition, DispositionParam, DispositionType, ExtendedValue,
    },
    web,
};
use serde_json::json;

use super::check;
use crate::{
    App,
    dto::billing as dto,
    error::{AppError, Result},
    middleware::Auth,
    repositories::{billing as repo, enrollment},
    services::{billing as service, storage},
};

const VIEW: &str = "billing.view";
const MANAGE: &str = "billing.manage";
const SCHEDULE: &str = "billing.schedule";
const PAGE: i64 = 25;

pub fn file_response(file: storage::File) -> HttpResponse {
    // The browser shows PDFs and pictures itself. Anything else is saved.
    let place = if storage::shown_inline(&file.content_type) {
        DispositionType::Inline
    } else {
        DispositionType::Attachment
    };
    let mut disposition = ContentDisposition {
        disposition: place,
        parameters: vec![],
    };
    if !file.name.is_empty() {
        disposition
            .parameters
            .push(DispositionParam::FilenameExt(ExtendedValue {
                charset: Charset::Ext("UTF-8".into()),
                language_tag: None,
                value: file.name.into_bytes(),
            }));
    }
    HttpResponse::Ok()
        .content_type(file.content_type)
        .insert_header((header::CACHE_CONTROL, "private, no-store"))
        .insert_header(disposition)
        .body(file.bytes)
}

fn offset(page: Option<i64>) -> i64 {
    (page.unwrap_or(1).clamp(1, 100_000) - 1) * PAGE
}

// Due dates

#[derive(serde::Deserialize)]
pub struct Year {
    school_year_id: i64,
}

pub async fn due_dates(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<Year>,
) -> Result<HttpResponse> {
    if !auth.can(SCHEDULE) {
        auth.require(VIEW)?;
    }
    Ok(HttpResponse::Ok().json(repo::due_dates(&app.db, q.school_year_id).await?))
}

pub async fn add_due_date(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::NewDueDate>,
) -> Result<HttpResponse> {
    auth.require(SCHEDULE)?;
    let id = service::add_due_date(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "id": id })))
}

pub async fn move_due_date(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::DueDate>,
) -> Result<HttpResponse> {
    auth.require(SCHEDULE)?;
    service::move_due_date(&app, &auth.user, *id, body.due_on).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove_due_date(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require(SCHEDULE)?;
    service::remove_due_date(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

// Statements

pub async fn statements(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::StatementFilter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let year = match q.school_year_id {
        Some(id) => id,
        None => match enrollment::periods(&app.db)
            .await?
            .into_iter()
            .find(|p| p.is_current)
        {
            Some(p) => p.id,
            None => {
                return Ok(
                    HttpResponse::Ok().json(json!({ "rows": [], "total": 0, "page_size": PAGE }))
                );
            }
        },
    };
    let (rows, total) = repo::statements(
        &app.db,
        year,
        q.q.trim(),
        q.unpaid,
        &q.sort,
        PAGE,
        offset(q.page),
    )
    .await?;
    Ok(HttpResponse::Ok()
        .json(json!({ "rows": rows, "total": total, "page_size": PAGE, "school_year_id": year })))
}

pub async fn statement(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    service::check_access(&app, &auth, *id).await?;
    Ok(HttpResponse::Ok().json(service::statement(&app, *id).await?))
}

// Payments

pub async fn payments(
    auth: Auth,
    app: web::Data<App>,
    q: web::Query<dto::PaymentFilter>,
) -> Result<HttpResponse> {
    auth.require(VIEW)?;
    let (rows, total) = repo::payments(&app.db, &q.status, &q.sort, PAGE, offset(q.page)).await?;
    Ok(HttpResponse::Ok().json(json!({ "rows": rows, "total": total, "page_size": PAGE })))
}

pub async fn payment(auth: Auth, app: web::Data<App>, id: web::Path<i64>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::payment(&app, &auth, *id).await?))
}

pub async fn payment_file(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    Ok(file_response(service::file(&app, &auth, *id).await?))
}

/// A family uploads proof of payment: method, amount_centavos, reference and file.
pub async fn submit(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    form: Multipart,
) -> Result<HttpResponse> {
    if !enrollment_family(&app, &auth, *id).await? {
        return Err(AppError::NotFound);
    }
    app.limiter.check(
        "payment",
        auth.user.id.to_string(),
        20,
        Duration::from_secs(3600),
    )?;
    let upload = read_proof(form).await?;
    let payment = service::submit(&app, &auth.user, *id, upload).await?;
    Ok(HttpResponse::Created().json(json!({ "id": payment })))
}

pub async fn read_proof(form: Multipart) -> Result<service::Upload> {
    Ok(read_proof_and(form, "").await?.0)
}

/// The proof of payment, and one more field of the form.
pub async fn read_proof_and(form: Multipart, other: &str) -> Result<(service::Upload, String)> {
    let (fields, file) = storage::read_form(form).await?;
    let field = |name: &str| fields.get(name).cloned().unwrap_or_default();
    let extra = field(other);
    Ok((
        service::Upload {
            method: field("method"),
            amount_centavos: field("amount_centavos")
                .parse()
                .map_err(|_| AppError::BadRequest("Enter the amount paid".into()))?,
            reference: field("reference"),
            file: file.filter(|f| !f.is_empty()),
        },
        extra,
    ))
}

async fn enrollment_family(app: &App, auth: &Auth, enrollment_id: i64) -> Result<bool> {
    Ok(repo::is_family(&app.db, auth.user.id, enrollment_id).await?)
}

pub async fn onsite(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Onsite>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    let (payment, receipt) = service::record_onsite(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::Created().json(json!({ "id": payment, "receipt_number": receipt })))
}

pub async fn post(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Bytes,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    // No body posts the reported amount. A body that cannot be read must not do the same.
    let received = if body.is_empty() {
        None
    } else {
        serde_json::from_slice::<dto::Post>(&body)
            .map_err(|_| AppError::BadRequest("Enter the amount received".into()))?
            .amount_centavos
    };
    let receipt = service::post(&app, &auth.user, *id, received).await?;
    Ok(HttpResponse::Ok().json(json!({ "receipt_number": receipt })))
}

pub async fn reject(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Reject>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::reject(&app, &auth.user, *id, &body.reason).await?;
    Ok(HttpResponse::NoContent().finish())
}

// Payment details

pub async fn details(_auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    Ok(HttpResponse::Ok().json(service::details(&app).await?))
}

pub async fn set_details(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::PaymentDetails>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    check(&body.0)?;
    service::set_details(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn qr(_auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    let id = repo::qr_file_id(&app.db).await?.ok_or(AppError::NotFound)?;
    Ok(file_response(storage::get(&app, id).await?))
}

pub async fn upload_qr(auth: Auth, app: web::Data<App>, form: Multipart) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    let bytes = storage::read_upload(form).await?;
    service::set_qr(&app, &auth.user, Some(bytes)).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove_qr(auth: Auth, app: web::Data<App>) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    service::set_qr(&app, &auth.user, None).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn receipt_settings(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::ReceiptSettings>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    check(&body.0)?;
    service::set_receipt_settings(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn add_discount(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::NewDiscount>,
) -> Result<HttpResponse> {
    auth.require("billing.discount")?;
    check(&body.0)?;
    service::add_discount(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn remove_discount(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
) -> Result<HttpResponse> {
    auth.require("billing.discount")?;
    service::remove_discount(&app, &auth.user, *id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn refund(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::NewRefund>,
) -> Result<HttpResponse> {
    auth.require(MANAGE)?;
    check(&body.0)?;
    service::refund(&app, &auth.user, *id, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn refund_policy(
    auth: Auth,
    app: web::Data<App>,
    body: web::Json<dto::RefundPolicy>,
) -> Result<HttpResponse> {
    auth.require("settings.manage")?;
    check(&body.0)?;
    service::set_refund_policy(&app, &auth.user, body.0).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn withdraw(
    auth: Auth,
    app: web::Data<App>,
    id: web::Path<i64>,
    body: web::Json<dto::Withdraw>,
) -> Result<HttpResponse> {
    auth.require("enrollment.manage")?;
    check(&body.0)?;
    Ok(HttpResponse::Ok().json(service::withdraw(&app, &auth.user, *id, body.0).await?))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/billing/due-dates", web::get().to(due_dates))
        .route("/billing/due-dates", web::post().to(add_due_date))
        .route("/billing/due-dates/{id}", web::put().to(move_due_date))
        .route("/billing/due-dates/{id}", web::delete().to(remove_due_date))
        .route("/billing/statements", web::get().to(statements))
        .route("/billing/payments", web::get().to(payments))
        .route("/billing/payment-details", web::get().to(details))
        .route("/billing/payment-details", web::put().to(set_details))
        .route("/billing/receipt-settings", web::put().to(receipt_settings))
        .route("/billing/refund-policy", web::put().to(refund_policy))
        .route("/enrollments/{id}/withdraw", web::post().to(withdraw))
        .route("/statements/{id}/discounts", web::post().to(add_discount))
        .route("/discounts/{id}", web::delete().to(remove_discount))
        .route("/statements/{id}/refunds", web::post().to(refund))
        .route("/billing/qr", web::get().to(qr))
        .route("/billing/qr", web::post().to(upload_qr))
        .route("/billing/qr", web::delete().to(remove_qr))
        .route("/statements/{id}", web::get().to(statement))
        .route("/statements/{id}/payments", web::post().to(submit))
        .route("/statements/{id}/onsite", web::post().to(onsite))
        .route("/payments/{id}", web::get().to(payment))
        .route("/payments/{id}/file", web::get().to(payment_file))
        .route("/payments/{id}/post", web::post().to(post))
        .route("/payments/{id}/reject", web::post().to(reject));
}
