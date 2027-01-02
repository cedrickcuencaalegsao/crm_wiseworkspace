//! Business rules and types that do not touch the database or HTTP.

use http::{header::AUTHORIZATION, HeaderMap};
use platform::Failure;
use serde::Deserialize;
use leads::application::leads::{invalid, ErrorBody};

pub type ApiError = Failure;

pub type DomainApiResult<T> = Result<T, ApiError>;

pub struct Caller {
    pub(crate) staff_id: String,
    pub(crate) branch_id: String,
    pub(crate) role: String,
}

impl Caller {
    /// Admin sees every branch.
    pub(crate) fn all_branches(&self) -> bool {
        self.role == "admin"
    }

    pub(crate) fn can_write(&self) -> bool {
        matches!(
            self.role.as_str(),
            "admin" | "accountant" | "accounting_manager" | "sales_manager" | "case_officer"
        )
    }
}

#[derive(Deserialize, Default)]
pub struct ListQuery {
    #[serde(default)]
    pub(crate) client_id: Option<String>,
    #[serde(default)]
    pub(crate) kind: Option<String>,
    #[serde(default)]
    pub(crate) status: Option<String>,
}

pub fn clean(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "all")
        .map(str::to_owned)
}

#[derive(Deserialize)]
pub struct CreateContract {
    #[serde(default)]
    pub(crate) client_id: String,
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) terms: String,
    #[serde(default)]
    pub(crate) proposal_id: Option<String>,
    #[serde(default)]
    pub(crate) starts_on: Option<String>,
    #[serde(default)]
    pub(crate) expires_on: Option<String>,
    /// Send to the client right away so they can sign it.
    #[serde(default)]
    pub(crate) send: bool,
}

pub fn date_or_none(value: &Option<String>, label: &str) -> Result<Option<String>, ApiError> {
    let Some(value) = clean(value) else {
        return Ok(None);
    };
    let ok = value.len() == 10
        && value.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !ok {
        return Err(invalid(format!("{label} must be a date (YYYY-MM-DD).")));
    }
    Ok(Some(value))
}

pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_owned())
    }
}

pub fn uuid_id(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut groups = raw.split('-');
    for width in [8, 4, 4, 4, 12] {
        let group = groups.next()?;
        if group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
    }
    if groups.next().is_some() {
        return None;
    }
    Some(raw.to_owned())
}

pub fn unauthorized() -> ApiError {
    Failure::new(
        401,
        ErrorBody {
            error: "unauthorized".to_owned(),
            message: "Sign in to continue.".to_owned(),
        },
    )
}

pub fn cannot_view() -> ApiError {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".to_owned(),
            message: "You cannot view contracts.".to_owned(),
        },
    )
}

pub fn cannot_change() -> ApiError {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".to_owned(),
            message: "You cannot create or send contracts.".to_owned(),
        },
    )
}

pub fn not_found() -> ApiError {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".to_owned(),
            message: "Contract not found.".to_owned(),
        },
    )
}

// ---------------------------------------------------------------------------
// Admin e-signature (countersignature) on a contract
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct StaffSignRequest {
    #[serde(default)]
    pub(crate) signer_name: String,
    #[serde(default)]
    pub(crate) signature_data: Option<String>,
    #[serde(default)]
    pub(crate) consent_accepted: bool,
}

pub fn client_ip(headers: &HeaderMap, peer: std::net::SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string())
}

pub fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(300)
        .collect()
}

pub fn forbidden_sign(message: &str) -> ApiError {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".to_owned(),
            message: message.to_owned(),
        },
    )
}

pub fn conflict(code: &str, message: &str) -> ApiError {
    Failure::new(
        409,
        ErrorBody {
            error: code.to_owned(),
            message: message.to_owned(),
        },
    )
}
