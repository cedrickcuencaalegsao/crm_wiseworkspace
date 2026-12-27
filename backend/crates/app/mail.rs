//! Mailtrap HTTP API client and email templates for the mail worker.
//!
//! Sandbox and live sending use different hosts, so a wrong mail.mode can never
//! deliver test mail to real clients through the sandbox host.

use std::time::Duration;

use serde::Serialize;

use crate::config::{is_simple_email, MailConfig};

const SANDBOX_BASE: &str = "https://sandbox.api.mailtrap.io/api/send";
const LIVE_URL: &str = "https://send.api.mailtrap.io/api/send";
const USER_AGENT: &str = "wise-workspace-crm/1.0";

/// A ready-to-send email.
pub struct OutgoingEmail {
    pub to_email: String,
    pub to_name: String,
    pub subject: String,
    pub text: String,
    pub html: String,
    pub category: &'static str,
}

/// Why a send failed. `permanent` means retrying cannot help (bad recipient, bad token).
pub struct SendError {
    pub message: String,
    pub permanent: bool,
}

pub struct MailtrapClient {
    http: reqwest::Client,
    url: String,
    token: String,
    from_email: String,
    from_name: String,
}

#[derive(Serialize)]
struct Address {
    email: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
}

#[derive(Serialize)]
struct SendBody<'a> {
    from: Address,
    to: Vec<Address>,
    subject: &'a str,
    text: &'a str,
    html: &'a str,
    category: &'a str,
}

impl MailtrapClient {
    pub fn new(mail: &MailConfig) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e: reqwest::Error| format!("cannot build HTTP client: {}", e.without_url()))?;
        let url = if mail.is_sandbox() {
            format!("{SANDBOX_BASE}/{}", mail.sandbox_inbox_id)
        } else {
            LIVE_URL.to_owned()
        };
        Ok(Self {
            http,
            url,
            token: mail.api_token.clone(),
            from_email: header_safe(&mail.from_email),
            from_name: header_safe(&mail.from_name),
        })
    }

    pub async fn send(&self, email: &OutgoingEmail) -> Result<(), SendError> {
        let to_email = header_safe(&email.to_email);
        if !is_simple_email(&to_email) {
            return Err(SendError {
                message: "recipient email address is missing or invalid".to_owned(),
                permanent: true,
            });
        }
        let subject = header_safe(&email.subject);
        let body = SendBody {
            from: Address {
                email: self.from_email.clone(),
                name: self.from_name.clone(),
            },
            to: vec![Address {
                email: to_email,
                name: header_safe(&email.to_name),
            }],
            subject: &subject,
            text: &email.text,
            html: &email.html,
            category: email.category,
        };

        let response = self
            .http
            .post(&self.url)
            .header(reqwest::header::AUTHORIZATION, format!("Bearer {}", self.token))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .json(&body)
            .send()
            .await
            .map_err(|e: reqwest::Error| SendError {
                // without_url keeps the sandbox id and any query data out of logs.
                message: if e.is_timeout() {
                    "Mailtrap request timed out".to_owned()
                } else if e.is_connect() {
                    "cannot connect to Mailtrap".to_owned()
                } else {
                    format!("Mailtrap request failed: {}", e.without_url())
                },
                permanent: false,
            })?;

        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        // Never store the response body or the token; the status code is enough to debug.
        let code = status.as_u16();
        let permanent = matches!(code, 400 | 401 | 403 | 404 | 422);
        let hint = match code {
            401 | 403 => " (check mail.api_token and its permissions)",
            404 => " (check mail.sandbox_inbox_id)",
            429 => " (rate limited)",
            _ => "",
        };
        Err(SendError {
            message: format!("Mailtrap returned HTTP {code}{hint}"),
            permanent,
        })
    }
}

/// Removes CR/LF and other control characters from header-like fields
/// (addresses, names, subjects) so nothing can inject extra headers.
pub fn header_safe(value: &str) -> String {
    value
        .chars()
        .filter(|c: &char| *c != '\r' && *c != '\n' && !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Escapes text for safe use in HTML element content and quoted attributes.
pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn base_url(public_base_url: &str) -> String {
    public_base_url.trim().trim_end_matches('/').to_owned()
}

/// Proposal-approved email: greeting, proposal number and portal links only.
/// Prices, discounts and profile details stay behind the portal login.
pub fn build_proposal_approved_email(
    public_base_url: &str,
    client_first_name: &str,
    client_full_name: &str,
    client_email: &str,
    proposal_no: &str,
    proposal_id: &str,
) -> OutgoingEmail {
    let base = base_url(public_base_url);
    let profile_url = format!("{base}/portal/profile");
    let proposal_url = format!("{base}/portal/proposals/{}", proposal_id.trim());
    let first = header_safe(client_first_name);
    let greeting_name = if first.is_empty() {
        "there".to_owned()
    } else {
        first
    };
    let proposal_no = header_safe(proposal_no);

    let subject = format!("Your proposal {proposal_no} has been approved");

    let text = format!(
        "Hello {greeting_name},\n\n\
         Good news: your proposal {proposal_no} has been approved.\n\n\
         Sign in to your client portal to view the details:\n\
         Proposal: {proposal_url}\n\
         Your profile: {profile_url}\n\n\
         If you have any questions, just reply to your consultant.\n\n\
         Wise Workspace\n"
    );

    let h_name = escape_html(&greeting_name);
    let h_no = escape_html(&proposal_no);
    let h_proposal_url = escape_html(&proposal_url);
    let h_profile_url = escape_html(&profile_url);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Your proposal {h_no} has been approved</title>
</head>
<body style="margin:0;padding:0;background-color:#f9fafb;font-family:Arial,Helvetica,sans-serif;color:#101828;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background-color:#f9fafb;padding:24px 12px;">
<tr><td align="center">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:560px;background-color:#ffffff;border:1px solid #e4e7ec;border-radius:12px;overflow:hidden;">
<tr><td style="background-color:#0f1b3d;padding:20px 28px;color:#ffffff;font-size:18px;font-weight:bold;">Wise Workspace</td></tr>
<tr><td style="padding:28px;">
<p style="margin:0 0 16px 0;font-size:16px;line-height:24px;">Hello {h_name},</p>
<p style="margin:0 0 16px 0;font-size:16px;line-height:24px;">Good news: your proposal <strong>{h_no}</strong> has been approved.</p>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background-color:#f9fafb;border:1px solid #e4e7ec;border-radius:8px;margin:0 0 24px 0;">
<tr><td style="padding:14px 16px;font-size:14px;line-height:20px;color:#475467;">Sign in to your client portal to view the proposal details. For your security, prices and personal details are only shown after you sign in.</td></tr>
</table>
<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 20px 0;">
<tr><td align="center" style="background-color:#264dcd;border-radius:8px;">
<a href="{h_proposal_url}" style="display:inline-block;padding:12px 22px;color:#ffffff;font-size:15px;font-weight:bold;text-decoration:none;">View proposal</a>
</td></tr>
</table>
<p style="margin:0 0 8px 0;font-size:14px;line-height:20px;"><a href="{h_profile_url}" style="color:#264dcd;text-decoration:underline;">Open your profile</a></p>
<p style="margin:16px 0 0 0;font-size:12px;line-height:18px;color:#667085;">If the button does not work, copy this link into your browser:<br><a href="{h_proposal_url}" style="color:#264dcd;word-break:break-all;">{h_proposal_url}</a></p>
</td></tr>
<tr><td style="border-top:1px solid #e4e7ec;padding:16px 28px;font-size:12px;line-height:18px;color:#667085;">This is an automated message from Wise Workspace.</td></tr>
</table>
</td></tr>
</table>
</body>
</html>
"##
    );

    OutgoingEmail {
        to_email: header_safe(client_email),
        to_name: header_safe(client_full_name),
        subject,
        text,
        html,
        category: "proposal_approved",
    }
}

/// Lead-converted welcome email: greeting, client number and the portal profile link only.
/// No passwords or personal details are included; those stay behind the portal login.
pub fn build_lead_converted_email(
    public_base_url: &str,
    client_first_name: &str,
    client_full_name: &str,
    client_email: &str,
    client_no: &str,
) -> OutgoingEmail {
    let base = base_url(public_base_url);
    let profile_url = format!("{base}/portal/profile");
    let first = header_safe(client_first_name);
    let greeting_name = if first.is_empty() {
        "there".to_owned()
    } else {
        first
    };
    let client_no = header_safe(client_no);

    let subject = header_safe(&format!("Welcome to Wise Workspace: your client profile {client_no} is ready"));

    let text = format!(
        "Hello {greeting_name},\n\n\
         Welcome to Wise Workspace! Your client profile {client_no} has been created and is ready.\n\n\
         Sign in to your client portal to view your profile:\n\
         {profile_url}\n\n\
         If you have any questions, just reply to your consultant.\n\n\
         Wise Workspace\n"
    );

    let h_name = escape_html(&greeting_name);
    let h_no = escape_html(&client_no);
    let h_profile_url = escape_html(&profile_url);
    let h_subject = escape_html(&subject);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{h_subject}</title>
</head>
<body style="margin:0;padding:0;background-color:#f9fafb;font-family:Arial,Helvetica,sans-serif;color:#101828;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background-color:#f9fafb;padding:24px 12px;">
<tr><td align="center">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:560px;background-color:#ffffff;border:1px solid #e4e7ec;border-radius:12px;overflow:hidden;">
<tr><td style="background-color:#0f1b3d;padding:20px 28px;color:#ffffff;font-size:18px;font-weight:bold;">Wise Workspace</td></tr>
<tr><td style="padding:28px;">
<p style="margin:0 0 16px 0;font-size:16px;line-height:24px;">Hello {h_name},</p>
<p style="margin:0 0 16px 0;font-size:16px;line-height:24px;">Welcome to Wise Workspace! Your client profile <strong>{h_no}</strong> has been created and is ready.</p>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background-color:#f9fafb;border:1px solid #e4e7ec;border-radius:8px;margin:0 0 24px 0;">
<tr><td style="padding:14px 16px;font-size:14px;line-height:20px;color:#475467;">Sign in to your client portal to view your profile. For your security, your personal details are only shown after you sign in.</td></tr>
</table>
<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 20px 0;">
<tr><td align="center" style="background-color:#264dcd;border-radius:8px;">
<a href="{h_profile_url}" style="display:inline-block;padding:12px 22px;color:#ffffff;font-size:15px;font-weight:bold;text-decoration:none;">Open your profile</a>
</td></tr>
</table>
<p style="margin:16px 0 0 0;font-size:12px;line-height:18px;color:#667085;">If the button does not work, copy this link into your browser:<br><a href="{h_profile_url}" style="color:#264dcd;word-break:break-all;">{h_profile_url}</a></p>
</td></tr>
<tr><td style="border-top:1px solid #e4e7ec;padding:16px 28px;font-size:12px;line-height:18px;color:#667085;">This is an automated message from Wise Workspace.</td></tr>
</table>
</td></tr>
</table>
</body>
</html>
"##
    );

    OutgoingEmail {
        to_email: header_safe(client_email),
        to_name: header_safe(client_full_name),
        subject,
        text,
        html,
        category: "lead_converted",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_fields_lose_line_breaks() {
        assert_eq!(header_safe("a\r\nBcc: x@y.z"), "aBcc: x@y.z");
    }

    #[test]
    fn html_is_escaped() {
        assert_eq!(escape_html("<b>\"&\"</b>"), "&lt;b&gt;&quot;&amp;&quot;&lt;/b&gt;");
    }

    #[test]
    fn approved_email_links_to_portal_only() {
        let mail = build_proposal_approved_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "PR-001",
            "abc",
        );
        assert!(mail.text.contains("http://localhost:8080/portal/profile"));
        assert!(mail
            .html
            .contains("http://localhost:8080/portal/proposals/abc"));
        assert!(!mail.html.contains("/sales/"));
    }

    #[test]
    fn converted_email_welcomes_client_and_links_to_profile() {
        let mail = build_lead_converted_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "CL-2026-00042",
        );
        assert_eq!(mail.category, "lead_converted");
        assert_eq!(mail.to_email, "ana@example.com");
        assert_eq!(mail.to_name, "Ana Cruz");
        assert!(mail.subject.contains("CL-2026-00042"));
        assert!(mail.text.contains("Hello Ana,"));
        assert!(mail.text.contains("http://localhost:8080/portal/profile"));
        assert!(mail.html.contains("href=\"http://localhost:8080/portal/profile\""));
        assert!(mail.html.contains("#264dcd"));
        assert!(!mail.html.contains("/sales/"));
    }

    #[test]
    fn converted_email_escapes_and_strips_unsafe_input() {
        let mail = build_lead_converted_email(
            "http://localhost:8080",
            "<b>Ana</b>",
            "Ana\" <script>@x",
            "ana@example.com\r\nBcc: evil@example.com",
            "CL-<1>\r\n",
        );
        assert!(!mail.html.contains("<b>Ana</b>"));
        assert!(mail.html.contains("&lt;b&gt;Ana&lt;/b&gt;"));
        assert!(!mail.html.contains("<1>"));
        assert!(!mail.subject.contains('\r') && !mail.subject.contains('\n'));
        assert!(!mail.to_email.contains('\r') && !mail.to_email.contains('\n'));
        // to_name is a JSON field, not HTML: only header control characters are stripped.
        assert!(!mail.to_name.contains('\r') && !mail.to_name.contains('\n'));
        assert!(!mail.html.contains("<script>"));
    }

    #[test]
    fn converted_email_greets_without_first_name() {
        let mail = build_lead_converted_email(
            "http://localhost:8080",
            "  ",
            "",
            "ana@example.com",
            "CL-2026-00001",
        );
        assert!(mail.text.starts_with("Hello there,"));
    }
}
