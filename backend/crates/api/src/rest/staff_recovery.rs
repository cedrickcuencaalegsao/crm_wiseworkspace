use std::sync::Arc;

use axum::{extract::State, http::StatusCode, routing::post, Json, Router};

use crate::http_map::api_failure;
use crate::ApiState;

type Reply = Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)>;
use ::admin::application::staff_recovery::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/request-access", post(request_access))
        .route("/forgot-password", post(forgot_password))
        .route("/verify-otp", post(verify_otp))
        .route("/reset-password", post(reset_password))
        .route("/reset-password-link", post(reset_password_with_link))
}

async fn request_access(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<RequestAccessBody>,
) -> Reply {
    ::admin::application::staff_recovery::request_access(&state, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn forgot_password(State(state): State<Arc<ApiState>>, Json(body): Json<EmailBody>) -> Reply {
    ::admin::application::staff_recovery::forgot_password(&state, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn verify_otp(State(state): State<Arc<ApiState>>, Json(body): Json<VerifyBody>) -> Reply {
    ::admin::application::staff_recovery::verify_otp(&state, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn reset_password(State(state): State<Arc<ApiState>>, Json(body): Json<ResetBody>) -> Reply {
    ::admin::application::staff_recovery::reset_password(&state, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn reset_password_with_link(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<LinkResetBody>,
) -> Reply {
    ::admin::application::staff_recovery::reset_password_with_link(&state, body)
        .await
        .map(Json)
        .map_err(api_failure)
}
