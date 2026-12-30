use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};

use super::ApiResult;
use crate::http_map::{api_failure, download_response};
use crate::ApiState;
use clients::application::portal::case_flow::*;

pub(super) async fn dashboard(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<DashboardBody> {
    clients::application::portal::case_flow::dashboard(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn updates(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<UpdatesBody> {
    clients::application::portal::case_flow::updates(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn mark_update_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ReadReceipt> {
    clients::application::portal::case_flow::mark_update_read(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn mark_all_updates_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ReadReceipt> {
    clients::application::portal::case_flow::mark_all_updates_read(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn reminders(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<RemindersBody> {
    clients::application::portal::case_flow::reminders(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn list_documents(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<DocumentsBody> {
    clients::application::portal::case_flow::list_documents(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn upload_document(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<UploadDocumentRequest>,
) -> ApiResult<PortalDocumentItem> {
    clients::application::portal::case_flow::upload_document(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn download_document(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    clients::application::portal::case_flow::download_document(&state, headers, id)
        .await
        .map(download_response)
        .map_err(api_failure)
}

pub(super) async fn list_applications(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ApplicationsBody> {
    clients::application::portal::case_flow::list_applications(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn list_visa_files(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<VisaFilesBody> {
    clients::application::portal::case_flow::list_visa_files(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}
