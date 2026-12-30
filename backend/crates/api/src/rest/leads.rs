use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use leads::application::leads::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/check-unique", get(check_unique))
        .route("/co-assignment-counts", get(co_assignment_counts))
        .route("/co-engagement-counts", get(co_engagement_counts))
        .route("/engagements", get(list_engagements))
        .route("/reassignments", get(list_reassignments))
        .route("/{id}/comments", post(add_comment))
        .route("/{id}/assignments", post(reassign))
        .route("/{id}/schedules", post(add_schedule))
        .route("/{id}/engagements", post(add_engagement))
        .route("/{id}/convert", post(convert))
        .route(
            "/{id}/proposal",
            get(super::proposals::lead_proposal).put(super::proposals::save_lead_proposal),
        )
        .route("/{id}", get(one).patch(update).delete(remove))
}

pub(super) fn client_routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(client_list))
        .route("/{id}", get(client_one))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<LeadListQuery>,
) -> Result<Json<LeadListResponse>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::list(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn co_assignment_counts(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CoCountQuery>,
) -> Result<Json<CoAssignmentCountResponse>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::co_assignment_counts(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn co_engagement_counts(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CoCountQuery>,
) -> Result<Json<CoEngagementCountResponse>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::co_engagement_counts(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_engagements(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<EngagementFeedQuery>,
) -> Result<Json<EngagementFeedResponse>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::list_engagements(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_reassignments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ReassignmentListQuery>,
) -> Result<Json<ReassignmentHistoryResponse>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::list_reassignments(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateLead>,
) -> Result<(StatusCode, Json<LeadBody>), (StatusCode, Json<serde_json::Value>)> {
    match leads::application::create(&state, peer, headers, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}

async fn one(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<LeadBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::one(&state, peer, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchLead>,
) -> Result<Json<LeadBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::update(&state, peer, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    leads::application::remove(&state, peer, headers, id)
        .await
        .map(status_code)
        .map_err(api_failure)
}

async fn check_unique(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CheckUniqueQuery>,
) -> Result<Json<UniqueCheckBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::check_unique(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn add_comment(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<CommentBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::add_comment(&state, peer, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn reassign(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ReassignBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::reassign(&state, peer, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn add_schedule(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ScheduleBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::add_schedule(&state, peer, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn add_engagement(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<EngagementBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::add_engagement(&state, peer, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn convert(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ConvertedBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::convert(&state, peer, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn client_list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<ClientListItem>>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::client_list(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn client_one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ClientBody>, (StatusCode, Json<serde_json::Value>)> {
    leads::application::client_one(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}
