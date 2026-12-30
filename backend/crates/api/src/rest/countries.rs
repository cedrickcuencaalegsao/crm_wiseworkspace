use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

use crate::http_map::api_failure;
use crate::ApiState;
use reference::application::countries::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/", get(list))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CountryQuery>,
) -> Result<Json<Vec<CountryRow>>, (StatusCode, Json<serde_json::Value>)> {
    reference::application::countries::list(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}
