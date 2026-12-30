//! SMTP delivery for staff password-reset codes, access-approval password links,
//! and admin notices about new staff access requests.
//!
//! Uses the same [mail] settings (Mailtrap SMTP) that the mail worker uses.
//! Port 465 uses implicit TLS; every other port upgrades with STARTTLS when offered.
//! The code is sent straight away instead of through the jobs queue, because a
//! queued code could arrive after its 5 minute expiry.

use std::time::Duration;

use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

const SMTP_TIMEOUT: Duration = Duration::from_secs(20);

/// SMTP settings copied from the app configuration at startup.
#[derive(Clone)]
pub struct StaffMailSettings {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub from_email: String,
    pub from_name: String,
}

#[derive(Clone)]
pub struct StaffMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from_email: String,
    from_name: String,
}

impl StaffMailer {
    pub fn new(settings: &StaffMailSettings) -> Result<Self, String> {
        let tls_parameters = TlsParameters::new(settings.smtp_host.clone())
            .map_err(|_| format!("cannot set up TLS for mail.smtp_host '{}'", settings.smtp_host))?;
        let tls = if settings.smtp_port == 465 {
            Tls::Wrapper(tls_parameters)
        } else {
            Tls::Opportunistic(tls_parameters)
        };
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.smtp_host)
            .port(settings.smtp_port)
            .tls(tls)
            .credentials(Credentials::new(
                settings.smtp_username.clone(),
                settings.smtp_password.clone(),
            ))
            .timeout(Some(SMTP_TIMEOUT))
            .build();
        Ok(Self {
            transport,
            from_email: header_safe(&settings.from_email),
            from_name: header_safe(&settings.from_name),
        })
    }

    /// Emails a 6-digit password reset code. Errors never contain credentials or the code.
    pub async fn send_password_reset_code(
        &self,
        to_email: &str,
        to_name: &str,
        code: &str,
    ) -> Result<(), String> {
        let from = mailbox(&self.from_email, &self.from_name)
            .map_err(|_| "mail.from_email or mail.from_name is not a valid sender address".to_owned())?;
        let to = mailbox(&header_safe(to_email), &header_safe(to_name))
            .map_err(|_| "recipient email address is missing or invalid".to_owned())?;

        let greeting_name = to_name.trim();
        let hello = if greeting_name.is_empty() {
            "Hello,".to_owned()
        } else {
            format!("Hello {},", escape_html(greeting_name))
        };
        let hello_text = if greeting_name.is_empty() {
            "Hello,".to_owned()
        } else {
            format!("Hello {},", greeting_name)
        };

        let text = format!(
            "{hello_text}\n\nYour Wise Workspace password reset code is: {code}\n\nThis code expires in 5 minutes. If you did not ask to reset your password, you can ignore this email.\n\nWise Workspace"
        );
        let html = format!(
            "<div style=\"font-family:Inter,Arial,sans-serif;background:#f5f7fb;padding:24px;\">\
<div style=\"max-width:480px;margin:0 auto;background:#ffffff;border-radius:12px;padding:28px;color:#1f2937;\">\
<p style=\"margin:0 0 16px;font-size:18px;font-weight:700;color:#264dcd;\">Wise Workspace</p>\
<p style=\"margin:0 0 12px;\">{hello}</p>\
<p style=\"margin:0 0 16px;\">Use this code to reset your staff password:</p>\
<p style=\"margin:0 0 16px;font-size:32px;font-weight:700;letter-spacing:8px;color:#264dcd;\">{code}</p>\
<p style=\"margin:0 0 8px;\">This code expires in 5 minutes.</p>\
<p style=\"margin:0;color:#6b7280;font-size:13px;\">If you did not ask to reset your password, you can ignore this email.</p>\
</div></div>"
        );

        let message = Message::builder()
            .from(from)
            .to(to)
            .subject("Your Wise Workspace password reset code")
            .multipart(MultiPart::alternative_plain_html(text, html))
            .map_err(|_| "cannot build the email message".to_owned())?;

        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| {
                if let Some(code) = e.status() {
                    format!("SMTP server rejected the email ({})", u16::from(code))
                } else if e.is_timeout() {
                    "SMTP connection timed out".to_owned()
                } else {
                    "cannot send through the SMTP server".to_owned()
                }
            })
    }

    /// Emails a person whose staff access request was approved, with a link to set
    /// a new password (valid 5 minutes). No code is sent.
    pub async fn send_access_approved_link(
        &self,
        to_email: &str,
        to_name: &str,
        link: &str,
    ) -> Result<(), String> {
        let from = mailbox(&self.from_email, &self.from_name)
            .map_err(|_| "mail.from_email or mail.from_name is not a valid sender address".to_owned())?;
        let to = mailbox(&header_safe(to_email), &header_safe(to_name))
            .map_err(|_| "recipient email address is missing or invalid".to_owned())?;

        let greeting_name = to_name.trim();
        let hello_text = if greeting_name.is_empty() {
            "Hello,".to_owned()
        } else {
            format!("Hello {greeting_name},")
        };
        let hello = if greeting_name.is_empty() {
            "Hello,".to_owned()
        } else {
            format!("Hello {},", escape_html(greeting_name))
        };
        let link_text = header_safe(link);
        let link_html = escape_html(&link_text);

        let text = format!(
            "{hello_text}\n\nYour request for access to Wise Workspace was approved, and your staff account is ready.\n\nTo set your password, open this link:\n{link_text}\n\nThis link expires in 5 minutes and can be used once. If it has expired, open the staff sign-in page, choose Forgot password, and enter {to_email} to get a reset code.\n\nWise Workspace"
        );
        let html = format!(
            "<div style=\"font-family:Inter,Arial,sans-serif;background:#f5f7fb;padding:24px;\">\
<div style=\"max-width:480px;margin:0 auto;background:#ffffff;border-radius:12px;padding:28px;color:#1f2937;\">\
<p style=\"margin:0 0 16px;font-size:18px;font-weight:700;color:#264dcd;\">Wise Workspace</p>\
<p style=\"margin:0 0 12px;\">{hello}</p>\
<p style=\"margin:0 0 16px;\">Your request for access was approved, and your staff account is ready.</p>\
<p style=\"margin:0 0 16px;\">Use the button below to set your password:</p>\
<p style=\"margin:0 0 16px;\"><a href=\"{link_html}\" style=\"display:inline-block;background:#264dcd;color:#ffffff;text-decoration:none;padding:10px 18px;border-radius:8px;font-weight:600;\">Set your password</a></p>\
<p style=\"margin:0 0 8px;word-break:break-all;font-size:13px;\">{link_html}</p>\
<p style=\"margin:0 0 8px;\">This link expires in 5 minutes and can be used once.</p>\
<p style=\"margin:0;color:#6b7280;font-size:13px;\">If the link has expired, open the staff sign-in page, choose Forgot password, and enter your email to get a reset code.</p>\
</div></div>"
        );

        let message = Message::builder()
            .from(from)
            .to(to)
            .subject("Your Wise Workspace access request was approved")
            .multipart(MultiPart::alternative_plain_html(text, html))
            .map_err(|_| "cannot build the email message".to_owned())?;

        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| {
                if let Some(code) = e.status() {
                    format!("SMTP server rejected the email ({})", u16::from(code))
                } else if e.is_timeout() {
                    "SMTP connection timed out".to_owned()
                } else {
                    "cannot send through the SMTP server".to_owned()
                }
            })
    }
    /// Emails an administrator that someone asked for a staff account, with a link
    /// that opens that request on the admin Access requests page.
    pub async fn send_access_request_notice(
        &self,
        to_email: &str,
        to_name: &str,
        requester_name: &str,
        requester_email: &str,
        team: &str,
        reason: &str,
        link: &str,
    ) -> Result<(), String> {
        let from = mailbox(&self.from_email, &self.from_name)
            .map_err(|_| "mail.from_email or mail.from_name is not a valid sender address".to_owned())?;
        let to = mailbox(&header_safe(to_email), &header_safe(to_name))
            .map_err(|_| "recipient email address is missing or invalid".to_owned())?;

        let admin_name = to_name.trim();
        let hello_text = if admin_name.is_empty() {
            "Hello,".to_owned()
        } else {
            format!("Hello {admin_name},")
        };
        let hello = if admin_name.is_empty() {
            "Hello,".to_owned()
        } else {
            format!("Hello {},", escape_html(admin_name))
        };
        let name_text = header_safe(requester_name);
        let email_text = header_safe(requester_email);
        let team_text = if team.trim().is_empty() { "Not given".to_owned() } else { header_safe(team.trim()) };
        let reason_text = if reason.trim().is_empty() { "Not given".to_owned() } else { header_safe(reason.trim()) };
        let link_text = header_safe(link);
        let link_html = escape_html(&link_text);

        let text = format!(
            "{hello_text}\n\n{name_text} ({email_text}) asked for a staff account on Wise Workspace.\n\nTeam: {team_text}\nReason: {reason_text}\n\nOpen this request to review it and turn it into a staff account:\n{link_text}\n\nWise Workspace"
        );
        let html = format!(
            "<div style=\"font-family:Inter,Arial,sans-serif;background:#f5f7fb;padding:24px;\">\
<div style=\"max-width:480px;margin:0 auto;background:#ffffff;border-radius:12px;padding:28px;color:#1f2937;\">\
<p style=\"margin:0 0 16px;font-size:18px;font-weight:700;color:#264dcd;\">Wise Workspace</p>\
<p style=\"margin:0 0 12px;\">{hello}</p>\
<p style=\"margin:0 0 16px;\"><strong>{name_html}</strong> ({email_html}) asked for a staff account.</p>\
<p style=\"margin:0 0 4px;\"><strong>Team:</strong> {team_html}</p>\
<p style=\"margin:0 0 16px;\"><strong>Reason:</strong> {reason_html}</p>\
<p style=\"margin:0 0 16px;\">Open the request to review it and turn it into a staff account:</p>\
<p style=\"margin:0 0 16px;\"><a href=\"{link_html}\" style=\"display:inline-block;background:#264dcd;color:#ffffff;text-decoration:none;padding:10px 18px;border-radius:8px;font-weight:600;\">Review access request</a></p>\
<p style=\"margin:0;word-break:break-all;font-size:13px;\">{link_html}</p>\
</div></div>",
            name_html = escape_html(&name_text),
            email_html = escape_html(&email_text),
            team_html = escape_html(&team_text),
            reason_html = escape_html(&reason_text),
        );

        let subject_name: String = name_text.chars().take(80).collect();
        let message = Message::builder()
            .from(from)
            .to(to)
            .subject(format!("New staff access request from {subject_name}"))
            .multipart(MultiPart::alternative_plain_html(text, html))
            .map_err(|_| "cannot build the email message".to_owned())?;

        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| {
                if let Some(code) = e.status() {
                    format!("SMTP server rejected the email ({})", u16::from(code))
                } else if e.is_timeout() {
                    "SMTP connection timed out".to_owned()
                } else {
                    "cannot send through the SMTP server".to_owned()
                }
            })
    }
}

fn mailbox(email: &str, name: &str) -> Result<Mailbox, lettre::address::AddressError> {
    let address: lettre::address::Address = email.parse()?;
    let name = if name.is_empty() { None } else { Some(name.to_owned()) };
    Ok(Mailbox::new(name, address))
}

fn header_safe(value: &str) -> String {
    value
        .chars()
        .filter(|c| *c != '\r' && *c != '\n' && !c.is_control())
        .collect()
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
