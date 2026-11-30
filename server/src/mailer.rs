//! Outbound email over plain SMTP.
//!
//! Deliberately has no opinion about which provider is used: point `SMTP_HOST`
//! at Postfix, MailHog, Mailpit, a VPS
//! relay, or a Google Workspace relay and it works. No vendor SDK, no API key,
//! no account. When SMTP is not configured the message is written to the log so
//! a self-hosted deployment is still usable.

use std::fmt;

use lettre::message::MultiPart;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::Settings;

/// Raised in production when email delivery is required but impossible.
#[derive(Debug)]
pub struct MailNotConfigured(pub String);

impl fmt::Display for MailNotConfigured {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MailNotConfigured {}

#[derive(Debug)]
pub enum MailerError {
    NotConfigured(MailNotConfigured),
    Build(String),
    Send(String),
}

impl fmt::Display for MailerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MailerError::NotConfigured(e) => write!(f, "{e}"),
            MailerError::Build(m) => write!(f, "{m}"),
            MailerError::Send(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for MailerError {}

impl From<MailNotConfigured> for MailerError {
    fn from(value: MailNotConfigured) -> Self {
        MailerError::NotConfigured(value)
    }
}

pub fn is_configured(settings: &Settings) -> bool {
    if settings.mailer_transport == "log" {
        return false;
    }
    if settings.mailer_transport == "smtp" || settings.mailer_transport == "auto" {
        return !settings.smtp_host.is_empty();
    }
    false
}

fn from_address(settings: &Settings) -> String {
    if !settings.smtp_from.is_empty() {
        settings.smtp_from.clone()
    } else if !settings.smtp_user.is_empty() {
        settings.smtp_user.clone()
    } else {
        "no-reply@localhost".to_string()
    }
}

fn message_id() -> String {
    format!("<{}@protein-counter.local>", uuid::Uuid::new_v4().simple())
}

/// Deliver a message, or log it when no transport is available.
pub async fn send_message(
    settings: &Settings,
    to: &str,
    subject: &str,
    html: &str,
    text: &str,
) -> Result<(), MailerError> {
    if !is_configured(settings) {
        if settings.is_production && settings.mailer_transport != "log" {
            return Err(MailNotConfigured(
                "SMTP_HOST is not configured, so no email can be delivered.".to_string(),
            )
            .into());
        }
        tracing::warn!(
            target: "protein.mailer",
            to = to,
            subject = subject,
            "email not delivered (no SMTP configured):\n{text}"
        );
        return Ok(());
    }

    let message = Message::builder()
        .from(
            from_address(settings)
                .parse()
                .map_err(|e: lettre::address::AddressError| MailerError::Build(e.to_string()))?,
        )
        .to(to
            .parse()
            .map_err(|e: lettre::address::AddressError| MailerError::Build(e.to_string()))?)
        .subject(subject)
        .date_now()
        .message_id(Some(message_id()))
        .multipart(MultiPart::alternative_plain_html(
            text.to_string(),
            html.to_string(),
        ))
        .map_err(|e| MailerError::Build(e.to_string()))?;

    let mut builder = if settings.smtp_starttls {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.smtp_host)
            .map_err(|e| MailerError::Build(e.to_string()))?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.smtp_host)
    };
    builder = builder.port(settings.smtp_port);
    if !settings.smtp_user.is_empty() {
        builder = builder.credentials(Credentials::new(
            settings.smtp_user.clone(),
            settings.smtp_password.clone(),
        ));
    }
    let transport = builder.build();

    transport
        .send(message)
        .await
        .map_err(|e| MailerError::Send(e.to_string()))?;

    tracing::info!(target: "protein.mailer", to = to, subject = subject, "email sent");
    Ok(())
}

pub async fn send_code_email(
    settings: &Settings,
    to: &str,
    code: &str,
    minutes: i64,
) -> Result<(), MailerError> {
    send_message(
        settings,
        to,
        "Your verification code",
        &code_template(code, minutes),
        &format!("Your verification code is {code}. It expires in {minutes} minutes."),
    )
    .await
}

pub async fn send_login_link_email(
    settings: &Settings,
    to: &str,
    link: &str,
    minutes: i64,
) -> Result<(), MailerError> {
    send_message(
        settings,
        to,
        "Your Protein Counter sign-in link",
        &link_template(link, minutes),
        &format!(
            "Sign in to Protein Calculator and Counter:\n{link}\n\n\
             The link expires in {minutes} minutes and can only be used once."
        ),
    )
    .await
}

fn shell(body: &str) -> String {
    format!(
        "<div style=\"font-family:system-ui,-apple-system,Segoe UI,sans-serif;\
         max-width:420px;margin:0 auto;color:#3D2B1F\">\
         <h2 style=\"color:#3D2B1F;margin-bottom:12px\">Protein Calculator and Counter</h2>\
         {body}</div>"
    )
}

fn code_template(code: &str, minutes: i64) -> String {
    shell(&format!(
        "<p>Enter this code in the app to finish signing in:</p>\
         <div style=\"font-size:32px;font-weight:700;letter-spacing:8px;color:#8B5A3C;\
         margin:20px 0\">{code}</div>\
         <p style=\"color:#9C8776;font-size:13px\">The code expires in {minutes} minutes.</p>"
    ))
}

fn link_template(link: &str, minutes: i64) -> String {
    shell(&format!(
        "<p>Open this link to sign in. No password needed.</p>\
         <p style=\"margin:20px 0\"><a href=\"{link}\" \
         style=\"display:inline-block;background:#8B5A3C;color:#fff;padding:12px 20px;\
         border-radius:8px;text-decoration:none\">Sign in</a></p>\
         <p style=\"word-break:break-all;color:#9C8776;font-size:12px\">{link}</p>\
         <p style=\"color:#9C8776;font-size:13px\">The link expires in {minutes} minutes \
         and can only be used once.</p>"
    ))
}
