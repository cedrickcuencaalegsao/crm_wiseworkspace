pub use crate::domain::audit_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;


#[derive(sqlx::FromRow, serde::Serialize)]
pub struct AuditRow {
    id: String,
    at: String,
    actor: String,
    action: String,
    entity_type: String,
    entity_id: String,
    meta: String,
}

pub async fn list(
    state: &ApiState,
    headers: HeaderMap,
    filter: AuditFilter,
) -> Result<Vec<AuditRow>, Failure> {
    let Some(token) = bearer(&headers) else {
        return Err(not_signed_in());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| not_signed_in())?;
    let staff = identity.staff_id.to_string();
    let Some(access) = leads::infrastructure::lead_access(&state.db, &staff)
        .await
        .map_err(|error| {
            tracing::error!(%error, "audit role lookup failed");
            unexpected()
        })?
    else {
        return Err(forbidden());
    };
    let entity_type = filter.entity_type.trim();
    let rows = crate::infrastructure::audit_queries::audit_1(&state.db, &access.branch_id, entity_type).await
    .map_err(|error| {
        tracing::error!(%error, "audit list failed");
        unexpected()
    })?;
    Ok(rows)
}

pub async fn unauthorized(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    body: UnauthorizedAlert,
) -> Result<u16, Failure> {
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

    let found = staff_exists(state, &user_id).await?;
    if !found {
        return Err(unknown_staff());
    }

    crate::infrastructure::audit_queries::audit_2(&state.db, &user_id, &ip, &link).await
    .map_err(|error| {
        tracing::error!(%error, "unauthorized access audit insert failed");
        unexpected()
    })?;

    tracing::info!(user_id = %user_id, link = %link, "unauthorized access");
    Ok(204)
}

pub async fn staff_exists(state: &ApiState, user_id: &str) -> Result<bool, Failure> {
    crate::infrastructure::audit_queries::audit_3(&state.db, user_id).await
        .map_err(|error| {
            tracing::error!(%error, "unauthorized access audit lookup failed");
            unexpected()
        })
}
