use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use leads::application::events::*;
use leads::application::LeadBody;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one))
        .route("/{id}/registrations", post(register))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<EventItem>>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::events::list(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<NewEvent>,
) -> Result<(StatusCode, Json<EventItem>), (StatusCode, Json<serde_json::Value>)> {
    match leads::application::events::create(&state, headers, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<EventDetail>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::events::one(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn register(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<RegisterPerson>,
) -> Result<(StatusCode, Json<LeadBody>), (StatusCode, Json<serde_json::Value>)> {
    match leads::application::events::register(&state, peer, headers, id, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}
