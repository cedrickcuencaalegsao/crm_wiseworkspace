//! Email services worker: sends queued emails from the `jobs` table through
//! Mailtrap SMTP, plus the SMTP sender the API uses for staff password emails.

pub mod mail;
pub mod staff_mail;
pub mod worker;

pub use worker::run as run_mail_worker;

/// Mailtrap SMTP settings from [mail]. Deliberately has no `Debug` derive so
/// `smtp_password` can never leak into logs or error output.
#[derive(Clone)]
pub struct MailSettings {
    /// SMTP server, for example "sandbox.smtp.mailtrap.io".
    pub smtp_host: String,
    /// 465 uses implicit TLS; every other port uses STARTTLS. Mailtrap: 25, 465, 587, 2525.
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub from_email: String,
    pub from_name: String,
}

impl MailSettings {
    /// True when the SMTP host is a Mailtrap Email Sandbox host (catches mail, never delivers).
    pub fn is_sandbox_host(&self) -> bool {
        self.smtp_host.to_ascii_lowercase().contains("sandbox")
    }

    /// True when port 465 is used, which means implicit TLS (SMTPS).
    pub fn uses_implicit_tls(&self) -> bool {
        self.smtp_port == 465
    }
}

/// Basic single-address check: one "@", a dot in the domain, no spaces or header separators.
pub fn is_simple_email(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.len() > 254 {
        return false;
    }
    if value
        .chars()
        .any(|c: char| c.is_whitespace() || c.is_control() || "<>,;:\"()[]".contains(c))
    {
        return false;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}
