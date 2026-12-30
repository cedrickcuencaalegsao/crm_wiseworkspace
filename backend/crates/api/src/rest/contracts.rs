use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};

use crate::http_map::api_failure;

type ApiResult<T> = Result<Json<T>, (StatusCode, Json<serde_json::Value>)>;
use crate::ApiState;
use ::contracts::application::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/clients", get(client_options))
        .route("/{id}", get(one))
        .route("/{id}/send", post(send))
        .route("/{id}/sign", post(admin_sign))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<ContractRow>> {
    ::contracts::application::list(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ContractDetail> {
    ::contracts::application::one(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn client_options(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<Vec<ClientOption>> {
    ::contracts::application::client_options(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateContract>,
) -> ApiResult<ContractDetail> {
    ::contracts::application::create(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn send(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ContractDetail> {
    ::contracts::application::send(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn admin_sign(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<StaffSignRequest>,
) -> ApiResult<ContractDetail> {
    ::contracts::application::admin_sign(&state, peer, headers, id, req)
        .await
        .map(Json)
        .map_err(api_failure)
}
