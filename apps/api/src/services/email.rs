use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    transport::smtp::authentication::Credentials,
};

use crate::config::Smtp;

pub type Mailer = AsyncSmtpTransport<Tokio1Executor>;

pub fn mailer(smtp: &Smtp) -> Mailer {
    // 465 is encrypted from the first byte; 587 upgrades after connecting.
    let relay = if smtp.port == 465 {
        Mailer::relay(&smtp.host)
    } else {
        Mailer::starttls_relay(&smtp.host)
    };
    relay
        .expect("SMTP_HOST is not a valid host name")
        .port(smtp.port)
        .credentials(Credentials::new(smtp.user.clone(), smtp.pass.clone()))
        .timeout(Some(std::time::Duration::from_secs(15)))
        .build()
}

/// Returns false when email is not configured or the message could not be sent.
pub async fn send(app: &crate::App, to: &str, subject: &str, body: String) -> bool {
    let (Some(mailer), Some(smtp)) = (&app.mailer, &app.config.smtp) else {
        return false;
    };
    let message = smtp
        .from
        .parse()
        .ok()
        .zip(to.parse().ok())
        .and_then(|(from, to)| {
            Message::builder()
                .from(from)
                .to(to)
                .subject(subject)
                .body(body)
                .ok()
        });
    let Some(message) = message else {
        log::warn!("could not build email, check SMTP_FROM and the recipient address");
        return false;
    };
    mailer
        .send(message)
        .await
        .inspect_err(|e| log::warn!("email failed: {e}"))
        .is_ok()
}
