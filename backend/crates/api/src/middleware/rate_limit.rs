//! Per-user request limiter backed by Redis.
//!
//! api1 and api2 both count in Redis, so the limit is shared across the two
//! API containers. A signed-in staff member or portal client is counted by
//! user id. Requests without a valid access token are counted by client IP.
//!
//! The limit is 180 requests per 10-second window. Normal chat refreshes every
//! 5 seconds, and a page load is a short burst, so ordinary use stays well
//! under it. A loop of hundreds of requests per second is rejected with 429.
//!
//! Long-lived streams are not counted: portal SSE, staff SSE, and the
//! notification WebSocket. Static files are served by the web container, not
//! this API. If Redis is unavailable the request is allowed through.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};

use crate::ApiState;

/// Requests allowed for one user (or one IP) inside one window.
const LIMIT: i64 = 180;
/// Window length in seconds.
const WINDOW_SECS: i64 = 10;

/// Fixed window: increment the counter and set the expiry on the first hit.
const WINDOW_SCRIPT: &str = r#"
local n = redis.call('INCR', KEYS[1])
if n == 1 then
  redis.call('EXPIRE', KEYS[1], ARGV[1])
end
local ttl = redis.call('TTL', KEYS[1])
return {n, ttl}
"#;

pub async fn rate_limit(
    State(state): State<Arc<ApiState>>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    if !path.starts_with("/api/") || is_live_stream(path) || is_websocket(&req) {
        return next.run(req).await;
    }

    let key = limit_key(&state, &req);
    let mut redis = state.redis.clone();
    let counted: Result<(i64, i64), redis::RedisError> = redis::cmd("EVAL")
        .arg(WINDOW_SCRIPT)
        .arg(1)
        .arg(&key)
        .arg(WINDOW_SECS)
        .query_async(&mut redis)
        .await;

    match counted {
        Ok((count, ttl)) if count > LIMIT => too_many(ttl),
        Ok(_) => next.run(req).await,
        Err(error) => {
            tracing::warn!(error = %error, "request limiter skipped: redis unavailable");
            next.run(req).await
        }
    }
}

fn is_live_stream(path: &str) -> bool {
    matches!(
        path,
        "/api/portal/events"
            | "/api/portal/events/"
            | "/api/events"
            | "/api/events/"
            | "/api/events/public"
            | "/api/events/public/"
            | "/api/notifications/ws"
            | "/api/notifications/ws/"
    )
}

fn is_websocket(req: &Request) -> bool {
    req.headers()
        .get(header::UPGRADE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
}

fn limit_key(state: &ApiState, req: &Request) -> String {
    if let Some(token) = bearer(req) {
        if let Ok(identity) = state.login.verify_access(&token) {
            return format!("ratelimit:staff:{}", identity.staff_id);
        }
        if let Ok(identity) = state.portal.verify_access(&token) {
            return format!("ratelimit:portal:{}", identity.portal_user_id);
        }
    }
    format!("ratelimit:ip:{}", client_ip(req))
}

fn bearer(req: &Request) -> Option<String> {
    let value = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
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

fn client_ip(req: &Request) -> String {
    // Nginx overwrites X-Real-IP with the connecting address.
    if let Some(real) = req
        .headers()
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
    {
        let candidate = real.trim();
        if candidate.parse::<std::net::IpAddr>().is_ok() {
            return candidate.to_owned();
        }
    }
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip());
    let forwarded = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok());
    match peer {
        Some(ip) => platform::client_ip(forwarded, ip),
        None => forwarded
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .filter(|value| value.parse::<std::net::IpAddr>().is_ok())
            .unwrap_or("unknown")
            .to_owned(),
    }
}

fn too_many(ttl: i64) -> Response {
    let retry = if ttl > 0 { ttl } else { WINDOW_SECS };
    let mut response = (
        StatusCode::TOO_MANY_REQUESTS,
        Json(serde_json::json!({
            "error": "rate_limited",
            "message": "Too many requests. Please wait a moment and try again."
        })),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&retry.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}
