//! Server-sent hints that tell signed-in clients to refetch GraphQL.
//! Also carries deploy/maintenance signals, including to signed-out tabs
//! through the public `/api/events/public` stream.

use std::convert::Infallible;

use axum::{
    http::{header, header::AUTHORIZATION, HeaderMap, HeaderName},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse,
    },
};
use futures_util::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

pub use super::live::*;

const MAINTENANCE_KEY: &str = "system:maintenance";

/// True when a `crm:refresh` payload is a deploy/maintenance signal.
fn is_deploy_payload(payload: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .and_then(|value| {
            value
                .get("resource")
                .and_then(|item| item.as_str())
                .map(|resource| resource == "deploy")
        })
        .unwrap_or(false)
}

/// True when app-level maintenance (`system:maintenance`) is enabled.
pub async fn app_maintenance_enabled(redis: &redis::aio::ConnectionManager) -> bool {
    let mut redis = redis.clone();
    let raw: Result<Option<String>, redis::RedisError> = redis::cmd("GET")
        .arg(MAINTENANCE_KEY)
        .query_async(&mut redis)
        .await;
    match raw {
        Ok(Some(json)) => serde_json::from_str::<serde_json::Value>(&json)
            .ok()
            .and_then(|value| value.get("enabled").and_then(|flag| flag.as_bool()))
            .unwrap_or(false),
        _ => false,
    }
}

/// Public, read-only stream for every open tab (login, portal, staff).
/// It forwards only deploy/maintenance signals, never lead or notification data.
/// On connect it first reports app-level maintenance if it is currently on,
/// so tabs opened or reconnected during maintenance still see it.
/// Public, read-only stream body. The API route calls this.
pub async fn public_events(
    redis: &redis::aio::ConnectionManager,
    live: &LiveHub,
) -> impl IntoResponse {
    let initial = if app_maintenance_enabled(redis).await {
        vec![DEPLOY_MAINTENANCE.to_owned()]
    } else {
        Vec::new()
    };
    let live = BroadcastStream::new(live.refresh.subscribe()).filter_map(|item| async move {
        let Ok(payload) = item else {
            return None;
        };
        if !is_deploy_payload(&payload) {
            return None;
        }
        Some(payload)
    });
    let stream = futures_util::stream::iter(initial)
        .chain(live)
        .map(|payload| Ok::<_, Infallible>(Event::default().event("refresh").data(payload)));
    let body = Sse::new(stream).keep_alive(KeepAlive::new());
    (
        [
            (header::CACHE_CONTROL, "no-cache"),
            (HeaderName::from_static("x-accel-buffering"), "no"),
        ],
        body,
    )
}

/// Signed-in refresh stream body. The API route checks the bearer token first.
pub fn events(live: &LiveHub) -> impl IntoResponse {
    let stream =
        BroadcastStream::new(live.refresh.subscribe()).filter_map(|item| async move {
            let Ok(payload) = item else {
                return None;
            };
            Some(Ok::<_, Infallible>(
                Event::default().event("refresh").data(payload),
            ))
        });
    let body = Sse::new(stream).keep_alive(KeepAlive::new());
    (
        [
            (header::CACHE_CONTROL, "no-cache"),
            (HeaderName::from_static("x-accel-buffering"), "no"),
        ],
        body,
    )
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
