use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{
        header::{AUTHORIZATION, CACHE_CONTROL, RETRY_AFTER},
        HeaderMap, HeaderValue, StatusCode,
    },
    middleware::Next,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tracing::{error, info};

use crate::ApiState;

const REDIS_KEY: &str = "system:maintenance";
const DEFAULT_MESSAGE: &str =
    "Wise Workspace is undergoing scheduled maintenance. Please try again shortly.";
const DEFAULT_RETRY_AFTER_SECS: u64 = 120;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaintenanceState {
    pub enabled: bool,
    pub message: String,
    pub retry_after_secs: u64,
    #[serde(default)]
    pub updated_by: Option<String>,
}

impl Default for MaintenanceState {
    fn default() -> Self {
        Self {
            enabled: false,
            message: DEFAULT_MESSAGE.to_owned(),
            retry_after_secs: DEFAULT_RETRY_AFTER_SECS,
            updated_by: None,
        }
    }
}

#[derive(Deserialize)]
struct UpdateMaintenanceRequest {
    enabled: bool,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    retry_after_secs: Option<u64>,
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after_secs: Option<u64>,
}

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/maintenance", get(public_status))
        .route(
            "/admin/maintenance",
            get(admin_status).put(update_maintenance),
        )
}

async fn read_state(state: &ApiState) -> MaintenanceState {
    let mut redis = state.redis.clone();
    let raw: Result<Option<String>, redis::RedisError> = redis::cmd("GET")
        .arg(REDIS_KEY)
        .query_async(&mut redis)
        .await;
    match raw {
        Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_default(),
        Ok(None) => MaintenanceState::default(),
        Err(err) => {
            error!(error = %err, "failed to read maintenance state from Redis");
            MaintenanceState::default()
        }
    }
}

async fn write_state(
    state: &ApiState,
    next: &MaintenanceState,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let json = serde_json::to_string(next).map_err(|err| {
        error!(error = %err, "failed to serialize maintenance state");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorBody {
                error: "serialization_error",
                message: "Could not save maintenance state.".to_owned(),
                retry_after_secs: None,
            }),
        )
    })?;
    let mut redis = state.redis.clone();
    let _: () = redis::cmd("SET")
        .arg(REDIS_KEY)
        .arg(json)
        .query_async(&mut redis)
        .await
        .map_err(|err| {
            error!(error = %err, "failed to persist maintenance state in Redis");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ErrorBody {
                    error: "redis_unavailable",
                    message: "Could not reach Redis to update maintenance mode.".to_owned(),
                    retry_after_secs: None,
                }),
            )
        })?;
    Ok(())
}

async fn public_status(State(state): State<Arc<ApiState>>) -> Json<MaintenanceState> {
    Json(read_state(&state).await)
}

async fn admin_status(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<MaintenanceState>, (StatusCode, Json<ErrorBody>)> {
    let _ = require_admin(&state, &headers)?;
    Ok(Json(read_state(&state).await))
}

async fn update_maintenance(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<UpdateMaintenanceRequest>,
) -> Result<Json<MaintenanceState>, (StatusCode, Json<ErrorBody>)> {
    let admin = require_admin(&state, &headers)?;
    let mut current = read_state(&state).await;
    current.enabled = body.enabled;
    if let Some(msg) = body.message {
        let trimmed = msg.trim();
        current.message = if trimmed.is_empty() {
            DEFAULT_MESSAGE.to_owned()
        } else {
            trimmed.to_owned()
        };
    }
    if let Some(secs) = body.retry_after_secs {
        current.retry_after_secs = secs.clamp(10, 86_400);
    }
    current.updated_by = Some(admin.staff_id.to_string());

    write_state(&state, &current).await?;
    // Push the change to every open tab in realtime.
    crate::sse::publish_deploy_state(&state.redis, current.enabled).await;
    info!(
        enabled = current.enabled,
        retry_after_secs = current.retry_after_secs,
        staff_id = %admin.staff_id,
        "application maintenance mode updated"
    );
    Ok(Json(current))
}

/// Enforces app-level maintenance mode. Exempts health, auth, maintenance endpoints, and signed-in admins.
pub async fn maintenance_gate(
    State(state): State<Arc<ApiState>>,
    req: Request,
    next: Next,
) -> Response {
    if is_exempt_path(req.uri().path()) {
        return next.run(req).await;
    }

    let maint = read_state(&state).await;
    if !maint.enabled || is_admin_request(&state, req.headers()) {
        return next.run(req).await;
    }

    let body = Json(ErrorBody {
        error: "maintenance_mode",
        message: maint.message,
        retry_after_secs: Some(maint.retry_after_secs),
    });
    let mut res = (StatusCode::SERVICE_UNAVAILABLE, body).into_response();
    if let Ok(val) = HeaderValue::from_str(&maint.retry_after_secs.to_string()) {
        res.headers_mut().insert(RETRY_AFTER, val);
    }
    res.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-cache, must-revalidate, max-age=0"),
    );
    res
}

fn is_exempt_path(path: &str) -> bool {
    matches!(
        path,
        "/api/health"
            | "/api/maintenance"
            | "/api/admin/maintenance"
            | "/api/auth/login"
            | "/api/auth/refresh"
            | "/api/auth/logout"
            | "/api/auth/request-access"
            | "/api/auth/forgot-password"
            | "/api/auth/verify-otp"
            | "/api/auth/reset-password"
            // Public deploy/maintenance stream: tabs must keep hearing
            // "maintenance"/"updated" while app-level maintenance is on.
            | "/api/events/public"
    )
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_owned())
    }
}

fn is_admin_request(state: &ApiState, headers: &HeaderMap) -> bool {
    let Some(token) = bearer(headers) else {
        return false;
    };
    match state.login.verify_access(&token) {
        Ok(identity) => identity.role.eq_ignore_ascii_case("admin"),
        Err(_) => false,
    }
}

fn require_admin(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<auth::AccessIdentity, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: "unauthorized",
                message: "Sign in to continue.".to_owned(),
                retry_after_secs: None,
            }),
        ));
    };
    let identity = state.login.verify_access(&token).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: "unauthorized",
                message: "Invalid or expired session.".to_owned(),
                retry_after_secs: None,
            }),
        )
    })?;
    if !identity.role.eq_ignore_ascii_case("admin") {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorBody {
                error: "forbidden",
                message: "Only administrators can change maintenance mode.".to_owned(),
                retry_after_secs: None,
            }),
        ));
    }
    Ok(identity)
}
