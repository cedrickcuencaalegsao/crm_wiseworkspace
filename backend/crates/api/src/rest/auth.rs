use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Query, State},
    http::{header::USER_AGENT, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use auth::{
    LoginCommand, LoginResponse, PortalAuthError, PortalInvitePreview, PortalLoginResponse,
    SessionFailure,
};

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/client/login", post(client_login))
        .route("/client/refresh", post(client_refresh))
        .route("/client/logout", post(client_logout))
        .route("/client/invite", get(client_invite))
        .route("/client/set-password", post(client_set_password))
}

#[derive(Deserialize)]
struct LoginRequest {
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

#[derive(Deserialize)]
struct RefreshTokenRequest {
    #[serde(default)]
    refresh_token: String,
}

#[derive(Deserialize)]
struct InviteQuery {
    #[serde(default)]
    token: String,
}

#[derive(Deserialize)]
struct SetPasswordRequest {
    #[serde(default)]
    token: String,
    #[serde(default)]
    password: String,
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

async fn refresh(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<RefreshTokenRequest>,
) -> Result<Json<LoginResponse>, (StatusCode, Json<ErrorBody>)> {
    match state.login.refresh(body.refresh_token).await {
        Ok(response) => Ok(Json(response)),
        Err(failure) => Err(session_error(failure)),
    }
}

async fn logout(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<RefreshTokenRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    match state.login.logout(body.refresh_token).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(failure) => Err(session_error(failure)),
    }
}

async fn client_login(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<Json<PortalLoginResponse>, (StatusCode, Json<ErrorBody>)> {
    let ip = client_ip(&headers, peer);
    let user_agent = header_user_agent(&headers);
    state
        .portal
        .login(body.email, body.password, Some(ip), user_agent)
        .await
        .map(Json)
        .map_err(portal_error)
}

async fn client_refresh(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<RefreshTokenRequest>,
) -> Result<Json<PortalLoginResponse>, (StatusCode, Json<ErrorBody>)> {
    let ip = client_ip(&headers, peer);
    let user_agent = header_user_agent(&headers);
    state
        .portal
        .refresh(body.refresh_token, Some(ip), user_agent)
        .await
        .map(Json)
        .map_err(portal_error)
}

async fn client_logout(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<RefreshTokenRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    state
        .portal
        .logout(body.refresh_token)
        .await
        .map(|()| StatusCode::NO_CONTENT)
        .map_err(portal_error)
}

async fn client_invite(
    State(state): State<Arc<ApiState>>,
    Query(query): Query<InviteQuery>,
) -> Result<Json<PortalInvitePreview>, (StatusCode, Json<ErrorBody>)> {
    state
        .portal
        .preview_invite(&query.token)
        .await
        .map(Json)
        .map_err(portal_error)
}

async fn client_set_password(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<SetPasswordRequest>,
) -> Result<Json<PortalLoginResponse>, (StatusCode, Json<ErrorBody>)> {
    let ip = client_ip(&headers, peer);
    let user_agent = header_user_agent(&headers);
    state
        .portal
        .accept_invite(&body.token, &body.password, Some(ip), user_agent)
        .await
        .map(Json)
        .map_err(portal_error)
}

fn client_ip(headers: &HeaderMap, peer: SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.parse::<std::net::IpAddr>().is_ok())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string())
}

fn header_user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(|s| s.chars().take(512).collect())
}

fn session_error(failure: SessionFailure) -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::from_u16(failure.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(ErrorBody {
            error: failure.code(),
            message: failure.message(),
        }),
    )
}

fn portal_error(failure: PortalAuthError) -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::from_u16(failure.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(ErrorBody {
            error: failure.code(),
            message: failure.message(),
        }),
    )
}
