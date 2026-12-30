use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use planning::application::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list))
        .route("/absences", post(mark_absent).delete(clear_absent))
        .route("/schedule-slots", get(list_slots).put(save_slots))
        .route("/team-schedule-slots", get(team_slots))
}

async fn list_slots(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(range): Query<SlotRange>,
) -> Result<Json<SlotsBody>, (StatusCode, Json<serde_json::Value>)> {
    planning::application::list_slots(&state, headers, range)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn save_slots(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<SaveSlotsBody>,
) -> Result<Json<SlotsBody>, (StatusCode, Json<serde_json::Value>)> {
    planning::application::save_slots(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn team_slots(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(range): Query<SlotRange>,
) -> Result<Json<TeamSlotsBody>, (StatusCode, Json<serde_json::Value>)> {
    planning::application::team_slots(&state, headers, range)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<CalendarBody>, (StatusCode, Json<serde_json::Value>)> {
    planning::application::list(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn mark_absent(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<AbsenceBody>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    planning::application::mark_absent(&state, headers, body)
        .await
        .map(status_code)
        .map_err(api_failure)
}

async fn clear_absent(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<AbsenceQuery>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    planning::application::clear_absent(&state, headers, query)
        .await
        .map(status_code)
        .map_err(api_failure)
}
