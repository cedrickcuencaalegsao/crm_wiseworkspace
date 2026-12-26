//! Server-sent hints that tell signed-in clients to refetch GraphQL.
//! Also carries deploy/maintenance signals, including to signed-out tabs
//! through the public `/api/events/public` stream.

use std::{convert::Infallible, sync::Arc, time::Duration};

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
use redis::aio::ConnectionManager;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

use crate::ApiState;

const REFRESH_CHANNEL: &str = "crm:refresh";
pub(crate) const NOTIFY_PREFIX: &str = "crm:notify:";

/// In-process copies of the Redis live channels.
#[derive(Clone)]
pub struct LiveHub {
    pub refresh: broadcast::Sender<String>,
    pub notify: broadcast::Sender<NotifyMessage>,
}

/// One notification already serialized for the websocket.
#[derive(Clone, Debug)]
pub struct NotifyMessage {
    pub staff_id: String,
    pub body: String,
}

impl LiveHub {
    /// Subscribes to Redis and fans messages out to the API process.
    pub fn start(client: redis::Client) -> Self {
        let (refresh, _) = broadcast::channel(64);
        let (notify, _) = broadcast::channel(64);
        let refresh_tx = refresh.clone();
        let notify_tx = notify.clone();
        tokio::spawn(async move {
            loop {
                if let Err(error) = listen(&client, &refresh_tx, &notify_tx).await {
                    tracing::error!(%error, "live redis listener stopped");
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
        Self { refresh, notify }
    }
}

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/events", get(events))
        .route("/events/public", get(public_events))
}

/// Payload that tells browsers the server entered maintenance.
pub const DEPLOY_MAINTENANCE: &str = r#"{"resource":"deploy","state":"maintenance"}"#;
/// Payload that tells browsers the update or maintenance finished.
pub const DEPLOY_UPDATED: &str = r#"{"resource":"deploy","state":"updated"}"#;
const MAINTENANCE_KEY: &str = "system:maintenance";

/// Publishes a deploy/maintenance signal on `crm:refresh`.
/// Every API instance forwards it to its SSE clients.
pub async fn publish_deploy_state(redis: &ConnectionManager, maintenance: bool) {
    let payload = if maintenance {
        DEPLOY_MAINTENANCE
    } else {
        DEPLOY_UPDATED
    };
    let mut conn = redis.clone();
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(REFRESH_CHANNEL)
        .arg(payload)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "deploy state publish failed");
    }
}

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

pub(crate) async fn publish_refresh(redis: &ConnectionManager) {
    let mut conn = redis.clone();
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(REFRESH_CHANNEL)
        .arg(r#"{"resource":"leads"}"#)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "lead refresh publish failed");
    }
}

pub(crate) async fn publish_notification(redis: &ConnectionManager, staff_id: &str, body: &str) {
    let mut conn = redis.clone();
    let channel = format!("{NOTIFY_PREFIX}{staff_id}");
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(channel)
        .arg(body)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "notification publish failed");
    }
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

async fn listen(
    client: &redis::Client,
    refresh: &broadcast::Sender<String>,
    notify: &broadcast::Sender<NotifyMessage>,
) -> redis::RedisResult<()> {
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.subscribe(REFRESH_CHANNEL).await?;
    pubsub.psubscribe(format!("{NOTIFY_PREFIX}*")).await?;
    let mut messages = pubsub.on_message();
    while let Some(message) = messages.next().await {
        let channel = message.get_channel_name();
        let Ok(payload) = message.get_payload::<String>() else {
            continue;
        };
        if channel == REFRESH_CHANNEL {
            let _ = refresh.send(payload);
        } else if let Some(staff_id) = channel.strip_prefix(NOTIFY_PREFIX) {
            let _ = notify.send(NotifyMessage {
                staff_id: staff_id.to_owned(),
                body: payload,
            });
        }
    }
    Ok(())
}
