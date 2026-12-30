//! Business rules and types that do not touch the database or HTTP.

use http::{header::AUTHORIZATION, HeaderMap};
use platform::Failure;
use serde::Deserialize;
use std::net::IpAddr;

pub const MAX_LINK_LEN: usize = 2048;

#[derive(Deserialize)]
pub struct AuditFilter {
    #[serde(default)]
    pub(crate) entity_type: String,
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

pub fn not_signed_in() -> Failure {
    Failure::new(
        401,
        ErrorBody {
            error: "unauthorized",
            message: "Sign in to continue.",
        },
    )
}

pub fn forbidden() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden",
            message: "You cannot review the audit log.",
        },
    )
}

#[derive(Deserialize)]
pub struct UnauthorizedAlert {
    pub(crate) user_id: String,
    pub(crate) link: String,
}

#[derive(serde::Serialize)]
pub struct ErrorBody {
    pub(crate) error: &'static str,
    pub(crate) message: &'static str,
}

pub fn staff_id(raw: &str) -> Option<String> {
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

pub fn page_link(raw: &str) -> Option<String> {
    let link = raw.trim();
    if link.is_empty() || !link.starts_with('/') || link.chars().count() > MAX_LINK_LEN {
        return None;
    }
    if link.chars().any(char::is_control) {
        return None;
    }
    Some(link.to_owned())
}

pub fn client_ip(forwarded_for: Option<&str>, peer_ip: IpAddr) -> String {
    if let Some(forwarded) = forwarded_for {
        if let Some(first) = forwarded.split(',').next() {
            let candidate = first.trim();
            if candidate.parse::<IpAddr>().is_ok() {
                return candidate.to_owned();
            }
        }
    }
    peer_ip.to_string()
}

pub fn invalid() -> Failure {
    Failure::new(
        422,
        ErrorBody {
            error: "invalid_request",
            message: "user_id must be a staff id and link must be a path.",
        },
    )
}

pub fn unknown_staff() -> Failure {
    Failure::new(
        422,
        ErrorBody {
            error: "unknown_staff",
            message: "Unknown staff member.",
        },
    )
}

pub fn unexpected() -> Failure {
    Failure::new(
        500,
        ErrorBody {
            error: "unexpected",
            message: "Something went wrong.",
        },
    )
}
