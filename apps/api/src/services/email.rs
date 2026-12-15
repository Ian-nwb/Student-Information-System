use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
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

/// Reads "School Name <name@gmail.com>". The name can have any punctuation.
pub fn sender(from: &str) -> Option<Mailbox> {
    let Some((name, address)) = from.rsplit_once('<') else {
        return from.parse().ok();
    };
    let name = name.trim().trim_matches('"').trim();
    let address = address.trim_end().strip_suffix('>')?.trim().parse().ok()?;
    Some(Mailbox::new(
        (!name.is_empty()).then(|| name.to_owned()),
        address,
    ))
}

/// Domains set aside for examples, as in the sample school. Mail to them only bounces.
fn made_up(address: &str) -> bool {
    let domain = address.rsplit('@').next().unwrap_or_default();
    ["example.com", "example.net", "example.org"].contains(&domain)
        || [".example", ".test", ".invalid"]
            .iter()
            .any(|end| domain.ends_with(end))
}

/// Whether emails can be sent at all.
pub fn enabled(app: &crate::App) -> bool {
    app.mailer.is_some()
}

/// An email to send after the response.
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

/// Sends the emails one by one on their own task, so a long list does not hold up the page.
pub fn send_later(app: actix_web::web::Data<crate::App>, mails: Vec<Mail>) {
    if mails.is_empty() {
        return;
    }
    tokio::spawn(async move {
        for m in mails {
            send(&app, &m.to, &m.subject, m.body).await;
        }
    });
}

/// What tests sent to "@inbox.local": recipient and text.
#[cfg(test)]
pub static INBOX: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// Returns false when email is not configured or the message could not be sent.
pub async fn send(app: &crate::App, to: &str, subject: &str, body: String) -> bool {
    #[cfg(test)]
    if to.ends_with("@inbox.local") {
        INBOX.lock().unwrap().push((to.to_owned(), body));
        return true;
    }
    if made_up(to) {
        return false;
    }
    let (Some(mailer), Some(smtp)) = (&app.mailer, &app.config.smtp) else {
        return false;
    };
    let message = sender(&smtp.from)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sender() {
        let name = |from: &str| sender(from).map(|m| (m.name, m.email.to_string()));
        let address = "school@gmail.com".to_owned();
        for (from, expected) in [
            ("school@gmail.com", None),
            ("<school@gmail.com>", None),
            ("Mabini Academy <school@gmail.com>", Some("Mabini Academy")),
            (
                "\"St. Jude, Inc.\" <school@gmail.com>",
                Some("St. Jude, Inc."),
            ),
            ("School: North <school@gmail.com>", Some("School: North")),
        ] {
            let expected = (expected.map(str::to_owned), address.clone());
            assert_eq!(name(from), Some(expected), "{from}");
        }
        assert_eq!(name("Mabini Academy"), None);
    }

    #[test]
    fn made_up_addresses_get_no_mail() {
        assert!(made_up("maricel.delacruz@example.com") && made_up("demo.owner@example.test"));
        assert!(!made_up("someone@gmail.com") && !made_up("a@myexample.com"));
    }
}
