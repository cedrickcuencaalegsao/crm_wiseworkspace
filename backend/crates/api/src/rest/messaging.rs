//! Staff messaging endpoints for portal conversations, and the portal live
//! chat stream.
//!
//! This file lists the routes, verifies the access token, calls the messaging
//! use cases, and maps their errors to HTTP.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use messaging::application::messaging::{MessagingCaller, MessagingFailure, PortalCaller};
use serde::Deserialize;

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/messages/conversations", get(list_conversations))
        .route("/messages/conversations/{id}", get(open_thread))
        .route("/messages/conversations/{id}/messages", post(reply))
        .route("/messages/conversations/{id}/read", post(mark_read))
        .route("/messages/unread", get(unread))
        .route("/portal/events", get(portal_events))
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

fn caller(state: &ApiState, headers: &HeaderMap) -> Option<MessagingCaller> {
    bearer(headers)
        .and_then(|token| state.login.verify_access(&token).ok())
        .map(|identity| MessagingCaller {
            staff_id: identity.staff_id.to_string(),
            audience: identity.audience,
            role: identity.role,
        })
}

fn map_failure(failure: MessagingFailure) -> Response {
    let (status, code, message) = match failure {
        MessagingFailure::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Sign in to continue.".to_owned(),
        ),
        MessagingFailure::Forbidden => (
            StatusCode::FORBIDDEN,
            "forbidden",
            "This client opted out of messages.".to_owned(),
        ),
        MessagingFailure::Invalid(message) => (StatusCode::BAD_REQUEST, "invalid", message),
        MessagingFailure::NotFound => (
            StatusCode::NOT_FOUND,
            "not_found",
            "Conversation not found.".to_owned(),
        ),
        MessagingFailure::Unexpected => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "unexpected",
            "Something went wrong.".to_owned(),
        ),
    };
    (
        status,
        Json(serde_json::json!({ "error": code, "message": message })),
    )
        .into_response()
}

async fn list_conversations(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> Response {
    match messaging::conversations(state.db.clone(), caller(&state, &headers)).await {
        Ok(list) => Json(messaging::with_client_presence(&state.redis, list).await).into_response(),
        Err(failure) => map_failure(failure),
    }
}

async fn open_thread(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    match messaging::thread(state.db.clone(), &state.redis, caller(&state, &headers), &id).await {
        Ok(thread) => {
            Json(messaging::thread_with_client_presence(&state.redis, thread).await).into_response()
        }
        Err(failure) => map_failure(failure),
    }
}

#[derive(Deserialize)]
struct ReplyBody {
    #[serde(default)]
    body: String,
}

async fn reply(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ReplyBody>,
) -> Response {
    match messaging::reply(
        state.db.clone(),
        &state.redis,
        caller(&state, &headers),
        &id,
        &request.body,
    )
    .await
    {
        Ok(message) => Json(message).into_response(),
        Err(failure) => map_failure(failure),
    }
}

async fn mark_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    match messaging::mark_read(state.db.clone(), &state.redis, caller(&state, &headers), &id).await {
        Ok(count) => Json(count).into_response(),
        Err(failure) => map_failure(failure),
    }
}

async fn unread(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> Response {
    match messaging::unread(state.db.clone(), caller(&state, &headers)).await {
        Ok(count) => Json(count).into_response(),
        Err(failure) => map_failure(failure),
    }
}

/// SSE stream of chat events for the signed-in portal client.
async fn portal_events(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> Response {
    let identity = bearer(&headers).and_then(|token| state.portal.verify_access(&token).ok());
    let Some(identity) = identity else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "unauthorized", "message": "Sign in to continue." })),
        )
            .into_response();
    };
    messaging::portal_events(
        &state.live,
        &state.redis,
        &state.db,
        PortalCaller {
            client_id: identity.client_id.to_string(),
        },
    )
    .await
}
