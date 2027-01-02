use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use finance::application::payments::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/refunds", axum::routing::post(refund))
        .route("/{id}", get(one).patch(update).put(update).delete(remove))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<LedgerBody>>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::payments::list(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<PaymentBody>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::payments::one(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreatePayment>,
) -> Result<(StatusCode, Json<PaymentBody>), (StatusCode, Json<serde_json::Value>)> {
    match finance::application::payments::create(&state, headers, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}

async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchPayment>,
) -> Result<Json<PaymentBody>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::payments::update(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    finance::application::payments::remove(&state, headers, id)
        .await
        .map(status_code)
        .map_err(api_failure)
}

async fn refund(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<CreateRefund>,
) -> Result<(StatusCode, Json<PaymentBody>), (StatusCode, Json<serde_json::Value>)> {
    match finance::application::payments::refund(&state, headers, id, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}
