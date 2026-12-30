use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

use crate::http_map::api_failure;
use crate::ApiState;
use serde_json::Value;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/lookups", get(lookups))
}

async fn lookups(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<serde_json::Value>)> {
    reference::application::lookups::lookups(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}
