use std::sync::Arc;

use axum::{extract::State, http::HeaderMap, Json};

use super::ApiResult;
use crate::http_map::api_failure;
use crate::ApiState;
use clients::application::portal::profile::*;

pub(super) async fn profile(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<PortalProfileBody> {
    clients::application::portal::profile::profile(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn update_preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(req): Json<UpdatePreferencesRequest>,
) -> ApiResult<PreferencesBody> {
    clients::application::portal::profile::update_preferences(&state, headers, req)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn list_messages(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<MessagesThreadBody> {
    clients::application::portal::profile::list_messages(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn send_message(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(req): Json<SendMessageRequest>,
) -> ApiResult<PortalMessageItem> {
    let sent =
        clients::application::portal::profile::send_message(&state, headers.clone(), req).await;
    if let Ok((_, created)) = &sent {
        // A repeated send of the same message returns the stored row.
        // Do not notify staff again for that duplicate.
        if *created {
            if let Ok(caller) =
                clients::application::portal::require_portal_caller(&state, &headers)
            {
                messaging::announce_portal_message(
                    state.db.clone(),
                    &state.redis,
                    &caller.client_id.to_string(),
                )
                .await;
            }
        }
    }
    sent.map(|(message, _)| Json(message))
        .map_err(api_failure)
}
