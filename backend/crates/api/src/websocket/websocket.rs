//! WebSocket route wiring. The socket and notification logic lives in
//! `infrastructure::websocket`.

use std::sync::Arc;

use axum::{
    extract::{ws::WebSocketUpgrade, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
    Router,
};
use serde::Deserialize;

use crate::sse;
use crate::ApiState;

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/notifications/ws", get(connect))
        .route("/notifications/{id}/read", post(mark_read))
}

#[derive(Deserialize)]
struct TokenQuery {
    access_token: String,
}

async fn connect(
    State(state): State<Arc<ApiState>>,
    Query(query): Query<TokenQuery>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let identity = state
        .login
        .verify_access(query.access_token.trim())
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let staff_id = identity.staff_id.to_string();
    Ok(upgrade.on_upgrade(move |socket| {
        infrastructure::websocket::drive(
            socket,
            state.db.clone(),
            state.redis.clone(),
            state.live.clone(),
            staff_id,
        )
    }))
}

async fn mark_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> StatusCode {
    let Some(token) = sse::bearer(&headers) else {
        return StatusCode::UNAUTHORIZED;
    };
    let Ok(identity) = state.login.verify_access(&token) else {
        return StatusCode::UNAUTHORIZED;
    };
    infrastructure::websocket::mark_read(&state.db, &id, identity.staff_id.to_string()).await
}

/// Writes one staff notification and pushes it on the websocket channel.
pub async fn notify_staff(
    state: &ApiState,
    recipient_id: &str,
    kind: &str,
    title: &str,
    body: &str,
    link: &str,
) {
    infrastructure::sse::notify_staff(
        &state.db,
        &state.redis,
        recipient_id,
        kind,
        title,
        body,
        link,
    )
    .await;
}
