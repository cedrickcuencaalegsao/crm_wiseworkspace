//! Server-sent hints that tell signed-in clients to refetch GraphQL.
//! Also carries deploy/maintenance signals, including to signed-out tabs
//! through the public `/api/events/public` stream.

use std::{convert::Infallible, sync::Arc};

use axum::{
    extract::State,
    http::{header, header::AUTHORIZATION, HeaderMap, HeaderName, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse,
    },
    routing::get,
    Router,
};
use futures_util::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::ApiState;

pub use platform::live::{LiveHub, NotifyMessage};

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/events", get(events))
        .route("/events/public", get(public_events))
}

pub use platform::live::{publish_deploy_state, DEPLOY_MAINTENANCE, DEPLOY_UPDATED};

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
async fn app_maintenance_enabled(state: &ApiState) -> bool {
    let mut redis = state.redis.clone();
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
async fn public_events(State(state): State<Arc<ApiState>>) -> impl IntoResponse {
    let initial = if app_maintenance_enabled(&state).await {
        vec![DEPLOY_MAINTENANCE.to_owned()]
    } else {
        Vec::new()
    };
    let live = BroadcastStream::new(state.live.refresh.subscribe()).filter_map(|item| async move {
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

async fn events(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let Some(token) = bearer(&headers) else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    state
        .login
        .verify_access(&token)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let stream =
        BroadcastStream::new(state.live.refresh.subscribe()).filter_map(|item| async move {
            let Ok(payload) = item else {
                return None;
            };
            Some(Ok::<_, Infallible>(
                Event::default().event("refresh").data(payload),
            ))
        });
    let body = Sse::new(stream).keep_alive(KeepAlive::new());
    Ok((
        [
            (header::CACHE_CONTROL, "no-cache"),
            (HeaderName::from_static("x-accel-buffering"), "no"),
        ],
        body,
    ))
}

pub(crate) fn bearer(headers: &HeaderMap) -> Option<String> {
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
