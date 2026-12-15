use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

const MAX_LINK_LEN: usize = 2048;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/unauthorized", post(unauthorized))
}

#[derive(Deserialize)]
struct UnauthorizedAlert {
    user_id: String,
    link: String,
}

#[derive(serde::Serialize)]
struct ErrorBody {
    error: &'static str,
    message: &'static str,
}

async fn unauthorized(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UnauthorizedAlert>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let Some(user_id) = staff_id(&body.user_id) else {
        return Err(invalid());
    };
    let Some(link) = page_link(&body.link) else {
        return Err(invalid());
    };
    let ip = client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );

    let found = staff_exists(&state, &user_id).await?;
    if !found {
        return Err(unknown_staff());
    }

    sqlx::query(
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, ip_address, meta)
         VALUES (
            'staff',
            CAST($1 AS uuid),
            'unauthorized_access',
            'route',
            CAST(CAST($2 AS text) AS inet),
            jsonb_build_object('link', CAST($3 AS text))
         )",
    )
    .bind(&user_id)
    .bind(&ip)
    .bind(&link)
    .execute(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "unauthorized access audit insert failed");
        unexpected()
    })?;

    tracing::info!(user_id = %user_id, link = %link, "unauthorized access");
    Ok(StatusCode::NO_CONTENT)
}

async fn staff_exists(
    state: &ApiState,
    user_id: &str,
) -> Result<bool, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM staff_users WHERE id = CAST($1 AS uuid))")
        .bind(user_id)
        .fetch_one(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "unauthorized access audit lookup failed");
            unexpected()
        })
}

fn staff_id(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut groups = raw.split('-');
    for width in [8, 4, 4, 4, 12] {
        let group = groups.next()?;
        if group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
    }
    if groups.next().is_some() {
        return None;
    }
    Some(raw.to_owned())
}

fn page_link(raw: &str) -> Option<String> {
    let link = raw.trim();
    if link.is_empty() || !link.starts_with('/') || link.chars().count() > MAX_LINK_LEN {
        return None;
    }
    if link.chars().any(char::is_control) {
        return None;
    }
    Some(link.to_owned())
}

fn client_ip(forwarded_for: Option<&str>, peer_ip: IpAddr) -> String {
    if let Some(forwarded) = forwarded_for {
        if let Some(first) = forwarded.split(',').next() {
            let candidate = first.trim();
            if candidate.parse::<IpAddr>().is_ok() {
                return candidate.to_owned();
            }
        }
    }
    peer_ip.to_string()
}

fn invalid() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "invalid_request",
            message: "user_id must be a staff id and link must be a path.",
        }),
    )
}

fn unknown_staff() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "unknown_staff",
            message: "Unknown staff member.",
        }),
    )
}

fn unexpected() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody {
            error: "unexpected",
            message: "Something went wrong.",
        }),
    )
}
