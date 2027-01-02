//! Mailtrap SMTP client and email templates for the mail worker.
//!
//! Mail is sent over SMTP with lettre (rustls). Port 465 uses implicit TLS;
//! every other port upgrades with STARTTLS when the server offers it.
//! Outside production, config validation only accepts a Mailtrap sandbox host,
//! so test mail can never be delivered to real clients.

use std::time::Duration;

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::response::{Code, Response};
use lettre::transport::smtp::Error as SmtpError;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use super::MailSettings;
use super::is_simple_email;

const SMTP_TIMEOUT: Duration = Duration::from_secs(20);

/// A ready-to-send email.
pub struct OutgoingEmail {
    pub to_email: String,
    pub to_name: String,
    pub subject: String,
    pub text: String,
    pub html: String,
    #[allow(dead_code)] // kept for the templates; SMTP has no category field
    pub category: &'static str,
}

/// Why a send failed. `permanent` means retrying cannot help (bad recipient, bad credentials).
pub struct SendError {
    pub message: String,
    pub permanent: bool,
}

pub struct MailtrapClient {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from_email: String,
    from_name: String,
}

impl MailtrapClient {
    pub fn new(mail: &MailSettings) -> Result<Self, String> {
        let tls_parameters =
            TlsParameters::new(mail.smtp_host.clone()).map_err(|_: SmtpError| {
                format!("cannot set up TLS for mail.smtp_host '{}'", mail.smtp_host)
            })?;
        // 465: TLS from the first byte. Other ports: STARTTLS when the server offers it.
        let tls = if mail.uses_implicit_tls() {
            Tls::Wrapper(tls_parameters)
        } else {
            Tls::Opportunistic(tls_parameters)
        };
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&mail.smtp_host)
            .port(mail.smtp_port)
            .tls(tls)
            .credentials(Credentials::new(
                mail.smtp_username.clone(),
                mail.smtp_password.clone(),
            ))
            .timeout(Some(SMTP_TIMEOUT))
            .build();
        Ok(Self {
            transport,
            from_email: header_safe(&mail.from_email),
            from_name: header_safe(&mail.from_name),
        })
    }

    pub async fn send(&self, email: &OutgoingEmail) -> Result<(), SendError> {
        let message = self.build_message(email)?;
        self.transport
            .send(message)
            .await
            .map(|_: Response| ())
            .map_err(|e: SmtpError| map_smtp_error(&e))
    }

    fn build_message(&self, email: &OutgoingEmail) -> Result<Message, SendError> {
        let to_email = header_safe(&email.to_email);
        if !is_simple_email(&to_email) {
            return Err(SendError {
                message: "recipient email address is missing or invalid".to_owned(),
                permanent: true,
            });
        }
        let from = mailbox(&self.from_email, &self.from_name).map_err(
            |_: lettre::address::AddressError| SendError {
                message: "mail.from_email or mail.from_name is not a valid sender address"
                    .to_owned(),
                permanent: true,
            },
        )?;
        let to = mailbox(&to_email, &header_safe(&email.to_name)).map_err(
            |_: lettre::address::AddressError| SendError {
                message: "recipient email address is missing or invalid".to_owned(),
                permanent: true,
            },
        )?;

        let builder = Message::builder()
            .from(from)
            .to(to)
            .subject(header_safe(&email.subject));

        let built = if email.html.trim().is_empty() {
            builder.singlepart(SinglePart::plain(email.text.clone()))
        } else if email.text.trim().is_empty() {
            builder.singlepart(SinglePart::html(email.html.clone()))
        } else {
            let alternative =
                MultiPart::alternative_plain_html(email.text.clone(), email.html.clone());
            if email.html.contains("cid:wise-logo") {
                // multipart/related keeps the inline logo (cid:wise-logo) attached to the HTML part.
                let logo = Attachment::new_inline_with_name(
                    WISE_LOGO_CID.to_owned(),
                    "wise-logo.png".to_owned(),
                )
                .body(
                    WISE_LOGO_PNG.to_vec(),
                    ContentType::parse("image/png").expect("image/png is a valid content type"),
                );
                builder.multipart(MultiPart::related().multipart(alternative).singlepart(logo))
            } else {
                builder.multipart(alternative)
            }
        };
        built.map_err(|_: lettre::error::Error| SendError {
            message: "cannot build the email message".to_owned(),
            permanent: true,
        })
    }
}

fn mailbox(email: &str, name: &str) -> Result<Mailbox, lettre::address::AddressError> {
    let address: lettre::address::Address = email.parse()?;
    let name = if name.is_empty() {
        None
    } else {
        Some(name.to_owned())
    };
    Ok(Mailbox::new(name, address))
}

/// Turns an SMTP failure into a short message that never contains credentials.
fn map_smtp_error(e: &SmtpError) -> SendError {
    let code = e.status().map(|c: Code| u16::from(c));
    if e.is_timeout() {
        return SendError {
            message: "SMTP connection timed out (check mail.smtp_host and mail.smtp_port)"
                .to_owned(),
            permanent: false,
        };
    }
    if let Some(code) = code {
        // 535 authentication failed, 530 authentication required, 534 mechanism too weak.
        if matches!(code, 530 | 534 | 535) {
            return SendError {
                message: format!(
                    "SMTP authentication failed ({code}); check mail.smtp_username and mail.smtp_password"
                ),
                permanent: true,
            };
        }
        return SendError {
            message: format!("SMTP server rejected the email ({code})"),
            permanent: e.is_permanent(),
        };
    }
    if e.is_tls() {
        return SendError {
            message: "SMTP TLS handshake failed (check mail.smtp_host and mail.smtp_port)"
                .to_owned(),
            permanent: false,
        };
    }
    if e.is_client() {
        // Includes "STARTTLS is not supported" and "No compatible authentication mechanism".
        return SendError {
            message: "SMTP client error: the server did not accept the connection or login (check mail.smtp_host, mail.smtp_port, mail.smtp_username and mail.smtp_password)".to_owned(),
            permanent: true,
        };
    }
    SendError {
        message: "cannot connect to the SMTP server (check mail.smtp_host and mail.smtp_port)"
            .to_owned(),
        permanent: false,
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

/// Percent-encodes a portal path for use as a `next` query value.
fn encode_query_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Link that opens `path` in the client portal. When the portal account is still
/// 'invited', the link first lets the client set a password and then continues to `path`.
fn portal_link(base: &str, path: &str, setup_token: Option<&str>) -> (String, bool) {
    match setup_token.map(str::trim).filter(|t| !t.is_empty()) {
        Some(token) => (
            format!(
                "{base}/auth/client/set-password?token={}&next={}",
                header_safe(token),
                encode_query_value(path)
            ),
            true,
        ),
        None => (format!("{base}{path}"), false),
    }
}

/// Shared layout for portal emails: greeting, intro paragraphs, info box, primary button.
struct PortalEmailLayout<'a> {
    subject: String,
    greeting_name: &'a str,
    /// Paragraphs as (plain text, html) pairs.
    paragraphs: Vec<(String, String)>,
    info_box: &'a str,
    primary_url: &'a str,
    primary_label: &'a str,
    secondary: Option<(String, &'a str)>,
}

fn render_portal_email(layout: PortalEmailLayout<'_>) -> (String, String) {
    let mut text = format!("Hello {},\n\n", layout.greeting_name);
    for (plain, _) in &layout.paragraphs {
        text.push_str(plain);
        text.push_str("\n\n");
    }
    text.push_str(&format!(
        "{}:\n{}\n\n",
        layout.primary_label, layout.primary_url
    ));
    if let Some((url, label)) = &layout.secondary {
        text.push_str(&format!("{label}:\n{url}\n\n"));
    }
    text.push_str("If you have any questions, just reply to your consultant.\n\nWise Immigration and Study Services\nThink Visa. Think Wise.\n");

    let h_name = escape_html(layout.greeting_name);
    let h_subject = escape_html(&layout.subject);
    let h_primary = escape_html(layout.primary_url);
    let paragraphs_html: String = layout
        .paragraphs
        .iter()
        .map(|(_, html)| {
            format!("<p style=\"margin:0 0 16px 0;font-size:16px;line-height:24px;\">{html}</p>\n")
        })
        .collect();
    let secondary_html = match &layout.secondary {
        Some((url, label)) => format!(
            "<p style=\"margin:0 0 8px 0;font-size:14px;line-height:20px;\"><a href=\"{0}\" style=\"color:#264dcd;text-decoration:underline;\">{1}</a></p>\n",
            escape_html(url),
            escape_html(label)
        ),
        None => String::new(),
    };
    let info_box = escape_html(layout.info_box);
    let primary_label = escape_html(layout.primary_label);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{h_subject}</title>
</head>
<body style="margin:0;padding:0;background-color:#f4f7fc;font-family:Arial,Helvetica,sans-serif;color:#101828;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background-color:#f4f7fc;padding:24px 12px;">
<tr><td align="center">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:560px;background-color:#ffffff;border:1px solid #d9e2f3;border-radius:16px;overflow:hidden;">
<tr><td style="height:6px;background-color:#264dcd;font-size:0;line-height:0;">&nbsp;</td></tr>
<tr><td align="center" style="background-color:#ffffff;padding:28px 28px 8px 28px;">
<img src="cid:wise-logo" width="188" alt="Wise Immigration and Study Services" style="display:block;width:188px;max-width:70%;height:auto;border:0;margin:0 auto;">
</td></tr>
<tr><td align="center" style="padding:4px 28px 18px 28px;font-size:13px;line-height:18px;color:#264dcd;font-weight:bold;">Wise Workspace</td></tr>
<tr><td style="padding:8px 32px 28px 32px;">
<p style="margin:0 0 16px 0;font-size:16px;line-height:24px;">Hello {h_name},</p>
{paragraphs_html}<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background-color:#f4f7fc;border:1px solid #d9e2f3;border-radius:12px;margin:0 0 24px 0;">
<tr><td style="padding:14px 16px;font-size:14px;line-height:20px;color:#344054;">{info_box}</td></tr>
</table>
<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 20px 0;">
<tr><td align="center" style="background-color:#264dcd;border-radius:12px;">
<a href="{h_primary}" style="display:inline-block;padding:12px 22px;color:#ffffff;font-size:15px;font-weight:bold;text-decoration:none;">{primary_label}</a>
</td></tr>
</table>
{secondary_html}<p style="margin:16px 0 0 0;font-size:12px;line-height:18px;color:#475467;">If the button does not work, copy this link into your browser:<br><a href="{h_primary}" style="color:#264dcd;word-break:break-all;">{h_primary}</a></p>
</td></tr>
<tr><td align="center" style="background-color:#264dcd;padding:18px 28px;color:#ffffff;font-size:13px;line-height:20px;">
<strong>Wise Immigration and Study Services</strong><br>
<span style="color:#ffffff;">Think Visa. Think Wise.</span>
</td></tr>
</table>
<p style="margin:16px 0 0 0;font-size:12px;line-height:18px;color:#475467;">This is an automated message from Wise Immigration and Study Services.</p>
</td></tr>
</table>
</body>
</html>
"##
    );
    (text, html)
}

fn greeting(client_first_name: &str) -> String {
    let first = header_safe(client_first_name);
    if first.is_empty() {
        "there".to_owned()
    } else {
        first
            .split_whitespace()
            .map(capitalize_name_word)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Capitalizes a stored first name for the greeting when it was saved in one case,
/// so "ken" becomes "Ken". Names that already mix upper and lower case are kept.
fn capitalize_name_word(word: &str) -> String {
    let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
    let uniform = !letters.is_empty()
        && (letters.iter().all(|c| c.is_lowercase()) || letters.iter().all(|c| c.is_uppercase()));
    if !uniform {
        return word.to_owned();
    }
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            let mut out = first.to_uppercase().collect::<String>();
            out.push_str(&chars.as_str().to_lowercase());
            out
        }
        None => String::new(),
    }
}

/// Company logo used by the client portal, embedded so the email does not depend on a remote image.
const WISE_LOGO_PNG: &[u8] =
    include_bytes!("../../../../frontend/assets/images/company_logo_blue.png");
const WISE_LOGO_CID: &str = "wise-logo";
const PORTAL_ACTIONS: &str =
    "review it, ask for revisions, request updates or leave comments, or confirm it";

const SETUP_NOTE: &str =
    "Use the button below to choose your client portal password; you will then go straight to your proposal. This setup link expires in 7 days. For your security, no password is sent by email.";

const SIGNIN_NOTE: &str =
    "Sign in to your client portal to open the proposal. For your security, prices and personal details are only shown after you sign in.";

/// Proposal email shared by the 'proposal_approved' and 'proposal_sent' events:
/// greeting, proposal number and title, next steps, and an authenticated portal
/// deep link. Prices, discounts and profile details stay behind the portal login.
fn build_proposal_email(
    public_base_url: &str,
    client_first_name: &str,
    client_full_name: &str,
    client_email: &str,
    proposal_no: &str,
    proposal_title: &str,
    proposal_id: &str,
    setup_token: Option<&str>,
    sent: bool,
) -> OutgoingEmail {
    let base = base_url(public_base_url);
    let greeting_name = greeting(client_first_name);
    let proposal_no = header_safe(proposal_no);
    let title = header_safe(proposal_title);
    let title_suffix = if title.is_empty() || title == proposal_no {
        String::new()
    } else {
        format!(" ({title})")
    };
    let path = format!("/portal/proposals/{}", proposal_id.trim());
    let (primary_url, needs_setup) = portal_link(&base, &path, setup_token);
    let profile_url = format!("{base}/portal/profile");

    let subject = header_safe(&if sent {
        format!("Your proposal {proposal_no} is ready in your client portal")
    } else {
        format!("Your proposal {proposal_no} has been approved and is ready in your client portal")
    });
    let intro_plain = if sent {
        format!("Your proposal {proposal_no}{title_suffix} has been sent to you and is ready in your client portal.")
    } else {
        format!("Good news: your proposal {proposal_no}{title_suffix} has been approved and is ready in your client portal.")
    };
    let h_no = escape_html(&proposal_no);
    let h_suffix = escape_html(&title_suffix);
    let intro_html = if sent {
        format!("Your proposal <strong>{h_no}</strong>{h_suffix} has been sent to you and is ready in your client portal.")
    } else {
        format!("Good news: your proposal <strong>{h_no}</strong>{h_suffix} has been approved and is ready in your client portal.")
    };
    let steps = format!("In your client portal you can {PORTAL_ACTIONS}.");

    let (primary_label, info_box) = if needs_setup {
        ("Set up your password & view proposal", SETUP_NOTE)
    } else {
        ("View proposal", SIGNIN_NOTE)
    };

    let (text, html) = render_portal_email(PortalEmailLayout {
        subject: subject.clone(),
        greeting_name: &greeting_name,
        paragraphs: vec![
            (intro_plain, intro_html),
            (steps.clone(), escape_html(&steps)),
        ],
        info_box,
        primary_url: &primary_url,
        primary_label,
        secondary: Some((profile_url, "Open your profile")),
    });

    OutgoingEmail {
        to_email: header_safe(client_email),
        to_name: header_safe(client_full_name),
        subject,
        text,
        html,
        category: if sent {
            "proposal_sent"
        } else {
            "proposal_approved"
        },
    }
}

/// Proposal-approved email: greeting, proposal number and portal links only.
#[allow(clippy::too_many_arguments)]
pub fn build_proposal_approved_email(
    public_base_url: &str,
    client_first_name: &str,
    client_full_name: &str,
    client_email: &str,
    proposal_no: &str,
    proposal_title: &str,
    proposal_id: &str,
    setup_token: Option<&str>,
) -> OutgoingEmail {
    build_proposal_email(
        public_base_url,
        client_first_name,
        client_full_name,
        client_email,
        proposal_no,
        proposal_title,
        proposal_id,
        setup_token,
        false,
    )
}

/// Proposal-sent email: tells the client the proposal is waiting in the portal.
#[allow(clippy::too_many_arguments)]
pub fn build_proposal_sent_email(
    public_base_url: &str,
    client_first_name: &str,
    client_full_name: &str,
    client_email: &str,
    proposal_no: &str,
    proposal_title: &str,
    proposal_id: &str,
    setup_token: Option<&str>,
) -> OutgoingEmail {
    build_proposal_email(
        public_base_url,
        client_first_name,
        client_full_name,
        client_email,
        proposal_no,
        proposal_title,
        proposal_id,
        setup_token,
        true,
    )
}

/// The client's latest proposal, highlighted in the welcome email.
pub struct ProposalRef<'a> {
    pub id: &'a str,
    pub proposal_no: &'a str,
    pub title: &'a str,
}

/// Lead-converted welcome email: greeting, client number, and either a single-use
/// set-password setup link (for newly invited portal accounts) or a portal link.
/// When the client has a proposal, the email highlights it and links straight to it.
/// No passwords, prices or personal details are included.
pub fn build_lead_converted_email(
    public_base_url: &str,
    client_first_name: &str,
    client_full_name: &str,
    client_email: &str,
    client_no: &str,
    setup_token: Option<&str>,
    proposal: Option<&ProposalRef<'_>>,
) -> OutgoingEmail {
    let base = base_url(public_base_url);
    let profile_url = format!("{base}/portal/profile");
    let greeting_name = greeting(client_first_name);
    let client_no = header_safe(client_no);
    let welcome_plain = format!(
        "Welcome to Wise Workspace! Your client profile {client_no} has been created and is ready."
    );
    let welcome_html = format!(
        "Welcome to Wise Workspace! Your client profile <strong>{}</strong> has been created and is ready.",
        escape_html(&client_no)
    );

    let (subject, paragraphs, primary_url, primary_label, info_box, secondary) = match proposal {
        Some(p) => {
            let proposal_no = header_safe(p.proposal_no);
            let title = header_safe(p.title);
            let suffix = if title.is_empty() || title == proposal_no {
                String::new()
            } else {
                format!(" ({title})")
            };
            let path = format!("/portal/proposals/{}", p.id.trim());
            let (url, needs_setup) = portal_link(&base, &path, setup_token);
            let ready_plain = format!(
                "Your proposal {proposal_no}{suffix} is ready in your client portal, where you can {PORTAL_ACTIONS}."
            );
            let ready_html = format!(
                "Your proposal <strong>{}</strong>{} is ready in your client portal, where you can {PORTAL_ACTIONS}.",
                escape_html(&proposal_no),
                escape_html(&suffix)
            );
            let (label, info) = if needs_setup {
                ("Set up your password & view proposal", SETUP_NOTE)
            } else {
                ("View proposal", SIGNIN_NOTE)
            };
            (
                header_safe(&format!(
                    "Welcome to Wise Workspace: your proposal {proposal_no} is ready in your client portal"
                )),
                vec![(welcome_plain, welcome_html), (ready_plain, ready_html)],
                url,
                label,
                info,
                Some((profile_url.clone(), "Open your profile")),
            )
        }
        None => {
            let (url, needs_setup) = portal_link(&base, "/portal/profile", setup_token);
            if needs_setup {
                (
                    header_safe(&format!(
                        "Welcome to Wise Workspace: your client profile {client_no} is ready"
                    )),
                    vec![(welcome_plain, welcome_html)],
                    url,
                    "Set up your password",
                    "Use the button below to choose your client portal password and open your profile. This setup link expires in 7 days. For your security, no password is sent by email.",
                    Some((profile_url.clone(), "Open your profile")),
                )
            } else {
                (
                    header_safe(&format!(
                        "Welcome to Wise Workspace: your client profile {client_no} is ready"
                    )),
                    vec![(welcome_plain, welcome_html)],
                    url,
                    "Open your profile",
                    "Sign in to your client portal to view your profile. For your security, your personal details are only shown after you sign in.",
                    None,
                )
            }
        }
    };

    let (text, html) = render_portal_email(PortalEmailLayout {
        subject: subject.clone(),
        greeting_name: &greeting_name,
        paragraphs,
        info_box,
        primary_url: &primary_url,
        primary_label,
        secondary,
    });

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
        assert_eq!(
            escape_html("<b>\"&\"</b>"),
            "&lt;b&gt;&quot;&amp;&quot;&lt;/b&gt;"
        );
    }

    #[test]
    fn approved_email_links_to_portal_only() {
        let mail = build_proposal_approved_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "PR-001",
            "Study pathway",
            "abc",
            None,
        );
        assert!(mail.text.contains("http://localhost:8080/portal/profile"));
        assert!(mail
            .html
            .contains("http://localhost:8080/portal/proposals/abc"));
        assert!(mail.text.contains("ask for revisions"));
        assert!(mail.text.contains("Study pathway"));
        assert!(!mail.html.contains("/sales/"));
        assert!(!mail.html.contains("set-password"));
    }

    #[test]
    fn approved_email_with_setup_token_links_to_set_password_then_proposal() {
        let mail = build_proposal_approved_email(
            "http://localhost:8080",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "PR-001",
            "",
            "abc",
            Some("tok123456"),
        );
        let link = "http://localhost:8080/auth/client/set-password?token=tok123456&next=%2Fportal%2Fproposals%2Fabc";
        assert!(mail.text.contains(link));
        assert!(mail.html.contains(&link.replace('&', "&amp;")));
        assert!(mail.html.contains("Set up your password"));
    }

    #[test]
    fn sent_email_links_to_proposal_with_and_without_setup_token() {
        let mail = build_proposal_sent_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "PR-002",
            "Work visa",
            "p-2",
            None,
        );
        assert_eq!(mail.category, "proposal_sent");
        assert!(mail.subject.contains("PR-002"));
        assert!(mail
            .text
            .contains("http://localhost:8080/portal/proposals/p-2"));
        assert!(mail.text.contains("request updates or leave comments"));
        assert!(mail.text.contains("confirm it"));

        let setup = build_proposal_sent_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "PR-002",
            "<b>Work</b>",
            "p-2",
            Some("tok999"),
        );
        let link = "http://localhost:8080/auth/client/set-password?token=tok999&next=%2Fportal%2Fproposals%2Fp-2";
        assert!(setup.text.contains(link));
        assert!(setup.html.contains(&link.replace('&', "&amp;")));
        assert!(!setup.html.contains("<b>Work</b>"));
        assert!(setup.html.contains("&lt;b&gt;Work&lt;/b&gt;"));
    }

    #[test]
    fn converted_email_with_proposal_links_to_that_proposal() {
        let proposal = ProposalRef {
            id: "prop-7",
            proposal_no: "PR-007",
            title: "Student visa",
        };
        let mail = build_lead_converted_email(
            "http://localhost:8080",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "CL-2026-00042",
            None,
            Some(&proposal),
        );
        assert!(mail.subject.contains("PR-007"));
        assert!(mail
            .text
            .contains("http://localhost:8080/portal/proposals/prop-7"));
        assert!(mail.text.contains("ask for revisions"));

        let setup = build_lead_converted_email(
            "http://localhost:8080",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "CL-2026-00042",
            Some("tok123456"),
            Some(&proposal),
        );
        let link = "http://localhost:8080/auth/client/set-password?token=tok123456&next=%2Fportal%2Fproposals%2Fprop-7";
        assert!(setup.text.contains(link));
        assert!(setup.html.contains(&link.replace('&', "&amp;")));
    }

    #[test]
    fn converted_email_welcomes_client_and_links_to_profile() {
        let mail = build_lead_converted_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "CL-2026-00042",
            None,
            None,
        );
        assert_eq!(mail.category, "lead_converted");
        assert_eq!(mail.to_email, "ana@example.com");
        assert_eq!(mail.to_name, "Ana Cruz");
        assert!(mail.subject.contains("CL-2026-00042"));
        assert!(mail.text.contains("Hello Ana,"));
        assert!(mail.text.contains("http://localhost:8080/portal/profile"));
        assert!(mail
            .html
            .contains("href=\"http://localhost:8080/portal/profile\""));
        assert!(mail.html.contains("#264dcd"));
        assert!(!mail.html.contains("/sales/"));
    }

    #[test]
    fn converted_email_with_setup_token_links_to_set_password_and_profile() {
        let mail = build_lead_converted_email(
            "http://localhost:8080/",
            "Ana",
            "Ana Cruz",
            "ana@example.com",
            "CL-2026-00042",
            Some("tok123456"),
            None,
        );
        assert!(mail
            .text
            .contains("http://localhost:8080/auth/client/set-password?token=tok123456"));
        assert!(mail.text.contains("http://localhost:8080/portal/profile"));
        assert!(mail
            .html
            .contains("http://localhost:8080/auth/client/set-password?token=tok123456"));
        assert!(mail.html.contains("Set up your password"));
        assert!(mail.html.contains("http://localhost:8080/portal/profile"));
    }

    #[test]
    fn converted_email_escapes_and_strips_unsafe_input() {
        let mail = build_lead_converted_email(
            "http://localhost:8080",
            "<b>Ana</b>",
            "Ana\" <script>@x",
            "ana@example.com\r\nBcc: evil@example.com",
            "CL-<1>\r\n",
            None,
            None,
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
            None,
            None,
        );
        assert!(mail.text.starts_with("Hello there,"));
    }

    #[test]
    fn greeting_capitalizes_lowercase_first_name() {
        let mail = build_lead_converted_email(
            "http://localhost:8080",
            "ken",
            "ken flores",
            "ken@example.com",
            "CL-2026-1000006",
            None,
            None,
        );
        assert!(mail.text.starts_with("Hello Ken,"));
        assert!(mail.html.contains("Hello Ken,"));
        assert!(!mail.html.contains("Hello ken,"));
    }

    #[test]
    fn welcome_email_carries_wise_branding_and_logo() {
        let mail = build_lead_converted_email(
            "http://localhost:8080",
            "ken",
            "ken flores",
            "ken@example.com",
            "CL-2026-1000006",
            Some("tok123456"),
            None,
        );
        assert!(mail.html.contains("cid:wise-logo"));
        assert!(mail.html.contains("Wise Immigration and Study Services"));
        assert!(mail.html.contains("Think Visa. Think Wise."));
        assert!(mail.html.contains("#264dcd"));
        assert!(!mail.html.contains("#0f1b3d"));
        assert!(mail.text.contains("Wise Immigration and Study Services"));
        assert!(!WISE_LOGO_PNG.is_empty());
    }
}
