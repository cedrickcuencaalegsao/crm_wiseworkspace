use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, State},
    http::{header::USER_AGENT, HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use serde::Deserialize;

use auth::{LoginCommand, LoginResponse};

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/login", post(login))
}

#[derive(Deserialize)]
struct LoginRequest {
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

#[derive(serde::Serialize)]
struct ErrorBody {
    error: &'static str,
    message: &'static str,
}

async fn login(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, (StatusCode, Json<ErrorBody>)> {
    let forwarded_for = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok());
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    match state
        .login
        .handle(LoginCommand::from_parts(
            body.email,
            body.password,
            forwarded_for,
            peer.ip(),
            user_agent,
        ))
        .await
    {
        Ok(response) => {
            tracing::info!(staff_id = %response.staff.id, "staff login succeeded");
            Ok(Json(response))
        }
        Err(failure) => Err((
            StatusCode::from_u16(failure.status_code())
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(ErrorBody {
                error: failure.code(),
                message: failure.message(),
            }),
        )),
    }
}
