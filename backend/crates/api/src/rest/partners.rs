use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

use crate::http_map::api_failure;
use crate::ApiState;
use reference::application::partners::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/", get(list))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<PartnerQuery>,
) -> Result<Json<Vec<PartnerRow>>, (StatusCode, Json<serde_json::Value>)> {
    reference::application::partners::list(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}
