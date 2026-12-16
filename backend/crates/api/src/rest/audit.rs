use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use axum::{
    extract::{ConnectInfo, Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

const MAX_LINK_LEN: usize = 2048;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list))
        .route("/unauthorized", post(unauthorized))
}

#[derive(Deserialize)]
struct AuditFilter {
    #[serde(default)]
    entity_type: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct AuditRow {
    id: String,
    at: String,
    actor: String,
    action: String,
    entity_type: String,
    entity_id: String,
    meta: String,
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<AuditFilter>,
) -> Result<Json<Vec<AuditRow>>, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(&headers) else {
        return Err(not_signed_in());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| not_signed_in())?;
    let staff = identity.staff_id.to_string();
    let Some(access) = crate::lead_scope::lead_access(&state.db, &staff)
        .await
        .map_err(|error| {
            tracing::error!(%error, "audit role lookup failed");
            unexpected()
        })?
    else {
        return Err(forbidden());
    };
    let entity_type = filter.entity_type.trim();
    let rows = sqlx::query_as(
        r#"
        SELECT a.id::text AS id,
               to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS at,
               COALESCE(trim(u.first_name || ' ' || u.last_name), 'Staff') AS actor,
               a.action,
               a.entity_type,
               COALESCE(a.entity_id::text, '') AS entity_id,
               a.meta::text AS meta
        FROM audit_logs a
        LEFT JOIN staff_users u ON u.id = a.actor_id
        WHERE a.branch_id = $1::uuid
          AND ($2::text = '' OR a.entity_type = $2)
        ORDER BY a.created_at DESC, a.id DESC
        LIMIT 200
        "#,
    )
    .bind(&access.branch_id)
    .bind(entity_type)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "audit list failed");
        unexpected()
    })?;
    Ok(Json(rows))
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

fn not_signed_in() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(ErrorBody {
            error: "unauthorized",
            message: "Sign in to continue.",
        }),
    )
}

fn forbidden() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden",
            message: "You cannot review the audit log.",
        }),
    )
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

pub(super) fn client_ip(forwarded_for: Option<&str>, peer_ip: IpAddr) -> String {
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
