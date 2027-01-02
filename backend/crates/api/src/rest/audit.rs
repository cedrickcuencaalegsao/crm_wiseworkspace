use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use ::audit::application::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list))
        .route("/unauthorized", post(unauthorized))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<AuditFilter>,
) -> Result<Json<Vec<AuditRow>>, (StatusCode, Json<serde_json::Value>)> {
    ::audit::application::list(&state, headers, filter)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn unauthorized(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UnauthorizedAlert>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    ::audit::application::unauthorized(&state, peer, headers, body)
        .await
        .map(status_code)
        .map_err(api_failure)
}
