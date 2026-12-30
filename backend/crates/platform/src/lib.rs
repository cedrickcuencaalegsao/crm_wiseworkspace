//! Technical services shared by the API and the domain crates: staff SMTP mail,
//! live refresh and notification publishing, and optional Stripe settings.

pub use infrastructure::sse::live;
pub use infrastructure::email::staff_mail;

/// Optional Stripe settings passed from `config.toml`'s `[stripe]` section.
/// Deliberately has no `Debug` derive so keys cannot leak into logs.
#[derive(Clone, Default)]
pub struct StripeSettings {
    pub secret_key: Option<String>,
    pub publishable_key: Option<String>,
    pub webhook_secret: Option<String>,
    pub success_url: Option<String>,
    pub cancel_url: Option<String>,
}

impl StripeSettings {
    pub fn is_configured(&self) -> bool {
        self.secret_key
            .as_deref()
            .map(str::trim)
            .is_some_and(|k| !k.is_empty() && !k.starts_with("CHANGE_ME"))
    }
}

/// Client IP for audit rows: the first `x-forwarded-for` entry when it is an IP,
/// otherwise the connection's peer IP.
pub fn client_ip(forwarded_for: Option<&str>, peer_ip: std::net::IpAddr) -> String {
    if let Some(forwarded) = forwarded_for {
        if let Some(first) = forwarded.split(',').next() {
            let candidate = first.trim();
            if candidate.parse::<std::net::IpAddr>().is_ok() {
                return candidate.to_owned();
            }
        }
    }
    peer_ip.to_string()
}

/// Failure returned by a use case. `status` is the HTTP status the API answers with,
/// and `body` is the JSON error body, unchanged from the previous handlers.
#[derive(Debug)]
pub struct Failure {
    pub status: u16,
    pub body: serde_json::Value,
}

impl Failure {
    pub fn new(status: u16, body: impl serde::Serialize) -> Self {
        Self {
            status,
            body: serde_json::to_value(body).unwrap_or(serde_json::Value::Null),
        }
    }
}

/// Same range check as `http::StatusCode::from_u16`, returning the numeric status.
pub fn status_from_u16(code: u16) -> Result<u16, ()> {
    if (100..1000).contains(&code) {
        Ok(code)
    } else {
        Err(())
    }
}

/// A file download produced by a use case. The API turns it into the HTTP response.
#[derive(Debug)]
pub struct FileDownload {
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub content_disposition: String,
}
