use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use ::proposals::application::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one).patch(update).put(update).delete(remove))
        .route("/{id}/sign", axum::routing::post(admin_sign))
}

pub(super) async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<ProposalBody>>, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::list(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ProposalBody>, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::one(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateProposal>,
) -> Result<(StatusCode, Json<ProposalBody>), (StatusCode, Json<serde_json::Value>)> {
    match ::proposals::application::create(&state, headers, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}

pub(super) async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchProposal>,
) -> Result<Json<ProposalBody>, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::update(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::remove(&state, headers, id)
        .await
        .map(status_code)
        .map_err(api_failure)
}

pub(super) async fn lead_proposal(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Option<LeadProposalBody>>, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::lead_proposal(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn save_lead_proposal(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<LeadProposalIn>,
) -> Result<Json<LeadProposalBody>, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::save_lead_proposal(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn admin_sign(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<StaffSignRequest>,
) -> Result<Json<ProposalBody>, (StatusCode, Json<serde_json::Value>)> {
    ::proposals::application::admin_sign(&state, peer, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}
