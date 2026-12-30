//! Business rules and types that do not touch the database or HTTP.

use http::HeaderMap;
use platform::Failure;
use serde_json::json;

pub type LookupError = Failure;

pub fn unauthorized() -> LookupError {
    Failure::new(
        401,
        json!({ "error": "unauthorized", "message": "Sign in to load dropdown choices." }),
    )
}

pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(http::header::AUTHORIZATION)?.to_str().ok()?;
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
