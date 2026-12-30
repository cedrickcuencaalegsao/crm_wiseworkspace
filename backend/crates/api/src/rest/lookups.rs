//! Dropdown choices from the database.
//!
//! `GET /api/lookups` returns the reference lists that dropdowns show: roles,
//! departments, branches, countries, lead sources, stages, proposal templates,
//! services, document types, and the `lookup_options` choice lists. A signed-in
//! staff member or portal client can read it.

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/lookups", get(lookups))
}

type LookupError = (StatusCode, Json<Value>);

fn unauthorized() -> LookupError {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "unauthorized", "message": "Sign in to load dropdown choices." })),
    )
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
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

async fn lookups(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, LookupError> {
    let Some(token) = bearer(&headers) else {
        return Err(unauthorized());
    };
    let signed_in = state.login.verify_access(&token).is_ok()
        || state.portal.verify_access(&token).is_ok();
    if !signed_in {
        return Err(unauthorized());
    }

    let text: String = sqlx::query_scalar(
        r#"SELECT jsonb_build_object(
            'roles', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM roles),
            'departments', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM departments WHERE is_active),
            'branches', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM branches WHERE is_active),
            'countries', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'iso2', iso2, 'name', name, 'dial_code', COALESCE(dial_code, '')) ORDER BY name), '[]'::jsonb) FROM countries WHERE is_active),
            'lead_sources', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM lead_sources WHERE is_active),
            'lead_stages', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY sort_order, name), '[]'::jsonb) FROM stages WHERE scope = 'lead' AND is_active),
            'client_stages', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY sort_order, name), '[]'::jsonb) FROM stages WHERE scope = 'client' AND is_active),
            'proposal_templates', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'name', name) ORDER BY name), '[]'::jsonb) FROM proposal_templates WHERE is_active),
            'services', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM services WHERE is_active),
            'document_types', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM document_types WHERE is_active),
            'options', (SELECT COALESCE(jsonb_object_agg(kind, items), '{}'::jsonb) FROM (
                SELECT kind::text AS kind,
                       jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY sort_order, name) AS items
                FROM lookup_options WHERE is_active GROUP BY kind
            ) grouped)
        )::text"#,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lookup query failed");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "internal", "message": "Could not load dropdown choices." })),
        )
    })?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok(Json(value))
}
