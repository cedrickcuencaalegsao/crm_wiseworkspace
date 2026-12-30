//! SSE route wiring. The stream logic lives in `infrastructure::sse`.

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};

use crate::ApiState;

pub use infrastructure::sse::{
    bearer, publish_deploy_state, LiveHub, NotifyMessage, DEPLOY_MAINTENANCE, DEPLOY_UPDATED,
};

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/events", get(events))
        .route("/events/public", get(public_events))
}

/// Public, read-only stream for every open tab (login, portal, staff).
async fn public_events(State(state): State<Arc<ApiState>>) -> impl IntoResponse {
    infrastructure::sse::public_events(&state.redis, &state.live).await
}

/// Signed-in refresh stream.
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
    Ok(infrastructure::sse::events(&state.live))
}
