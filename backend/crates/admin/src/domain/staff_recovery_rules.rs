//! Business rules and types that do not touch the database or HTTP.

use platform::Failure;
use argon2::password_hash::{rand_core::OsRng, rand_core::RngCore};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub type RecoveryReply = Result<Value, Failure>;

pub fn fail(status: u16, error: &str, message: &str) -> Failure {
    Failure::new(status, json!({ "error": error, "message": message }))
}

pub fn text(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").trim().to_owned()
}

pub fn is_valid_email(email: &str) -> bool {
    if email.len() > 254 || email.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match email.split_once('@') {
        Some((user, domain)) => {
            !user.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        }
        None => false,
    }
}

pub fn optional(value: String, max: usize) -> Option<String> {
    let trimmed: String = value.chars().take(max).collect();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

// ---------------------------------------------------------------------
// Request access
// ---------------------------------------------------------------------

#[derive(Deserialize)]
pub struct RequestAccessBody {
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) email: Option<String>,
    #[serde(default)]
    pub(crate) team: Option<String>,
    #[serde(default)]
    pub(crate) reason: Option<String>,
}

pub struct AccessRequestNotice {
    pub(crate) request_id: String,
    pub(crate) name: String,
    pub(crate) email: String,
    pub(crate) team: String,
    pub(crate) reason: String,
}

// ---------------------------------------------------------------------
// Forgot password: create a code and email it
// ---------------------------------------------------------------------

#[derive(Deserialize)]
pub struct EmailBody {
    #[serde(default)]
    pub(crate) email: Option<String>,
}

pub fn new_code() -> String {
    // Uniform 6-digit code from a cryptographic RNG (rejection sampling avoids modulo bias).
    loop {
        let mut bytes = [0u8; 4];
        OsRng.fill_bytes(&mut bytes);
        let value = u32::from_le_bytes(bytes);
        let limit = u32::MAX - (u32::MAX % 1_000_000);
        if value < limit {
            return format!("{:06}", value % 1_000_000);
        }
    }
}

pub fn code_hash(staff_id: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(staff_id.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn hashes_equal(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

// ---------------------------------------------------------------------
// OTP check and reset
// ---------------------------------------------------------------------

#[derive(Deserialize)]
pub struct VerifyBody {
    #[serde(default)]
    pub(crate) email: Option<String>,
    #[serde(default)]
    pub(crate) code: Option<String>,
}

#[derive(Deserialize)]
pub struct ResetBody {
    #[serde(default)]
    pub(crate) email: Option<String>,
    #[serde(default)]
    pub(crate) code: Option<String>,
    #[serde(default)]
    pub(crate) password: Option<String>,
}

pub struct CheckedOtp {
    pub(crate) staff_id: String,
    pub(crate) otp_id: String,
    pub(crate) verified: bool,
}

pub fn invalid_code() -> Failure {
    fail(
        400,
        "invalid_code",
        "That code is incorrect or has expired.",
    )
}

pub fn read_code(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").trim().to_owned()
}

// ---------------------------------------------------------------------
// Used by the admin access-request approval to email a link to set a new password.
// ---------------------------------------------------------------------

/// A random link token: 32 bytes from a cryptographic RNG, as 64 hex characters.
pub fn new_link_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// SHA-256 of the link token, as hex. Only this hash is stored.
pub fn link_token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Link tokens are sent as "set-<64 hex characters>". The "set-" prefix tells the
/// reset-password page apart from the forgot-password flow, which puts a 64-character
/// email hash in the same `token` query value.
pub const LINK_TOKEN_PREFIX: &str = "set-";

pub fn looks_like_link_token(token: &str) -> bool {
    token
        .strip_prefix(LINK_TOKEN_PREFIX)
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

// ---------------------------------------------------------------------
// Set a new password from an emailed link (no code needed)
// ---------------------------------------------------------------------

#[derive(Deserialize)]
pub struct LinkResetBody {
    #[serde(default)]
    pub(crate) token: Option<String>,
    #[serde(default)]
    pub(crate) password: Option<String>,
}

pub fn invalid_link() -> Failure {
    fail(
        400,
        "invalid_link",
        "This password link is invalid, has expired, or was already used.",
    )
}
