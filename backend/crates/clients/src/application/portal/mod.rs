use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

// Client portal REST endpoints (`/api/portal/*`) and Stripe webhook (`/api/webhooks/stripe`).
//
// Every `/api/portal/*` route requires a valid portal access token (`aud = "portal"`) and
// scopes all queries strictly to `caller.client_id`.

pub mod billing;
pub mod case_flow;
pub mod profile;

use serde::Serialize;

use auth::PortalIdentity;
use http::header::AUTHORIZATION;

#[derive(Serialize)]
pub struct ErrorBody {
    pub error: &'static str,
    pub message: String,
}

pub type ApiResult<T> = Result<T, Failure>;

pub fn api_err(status: u16, error: &'static str, message: impl Into<String>) -> Failure {
    Failure::new(
        status,
        ErrorBody {
            error,
            message: message.into(),
        },
    )
}

pub fn require_portal_caller(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<PortalIdentity, Failure> {
    let raw = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let token = raw
        .strip_prefix("Bearer ")
        .or_else(|| raw.strip_prefix("bearer "))
        .unwrap_or("")
        .trim();
    state.portal.verify_access(token).map_err(|failure| {
        Failure::new(
            platform::status_from_u16(failure.status_code()).unwrap_or(401),
            ErrorBody {
                error: failure.code(),
                message: failure.message().to_owned(),
            },
        )
    })
}

pub fn is_uuid_like(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() != 36 {
        return false;
    }
    for (idx, b) in s.bytes().enumerate() {
        let hyphen = matches!(idx, 8 | 13 | 18 | 23);
        if hyphen {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}
