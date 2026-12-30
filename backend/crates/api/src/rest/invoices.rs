use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

use crate::http_map::{api_failure, status_code};
use crate::ApiState;
use finance::application::invoices::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/reminders", axum::routing::post(remind))
        .route("/{id}", get(one).patch(update).put(update).delete(remove))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<InvoiceBody>>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::invoices::list(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<InvoiceBody>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::invoices::one(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateInvoice>,
) -> Result<(StatusCode, Json<InvoiceBody>), (StatusCode, Json<serde_json::Value>)> {
    match finance::application::invoices::create(&state, headers, body).await {
        Ok((status, body)) => Ok((status_code(status), Json(body))),
        Err(failure) => Err(api_failure(failure)),
    }
}

async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchInvoice>,
) -> Result<Json<InvoiceBody>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::invoices::update(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    finance::application::invoices::remove(&state, headers, id)
        .await
        .map(status_code)
        .map_err(api_failure)
}

async fn remind(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<MessageBody>, (StatusCode, Json<serde_json::Value>)> {
    finance::application::invoices::remind(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}
