//! Client management endpoints. Administrators and department managers only.
//!
//! This file only lists the routes, verifies the access token, calls the clients
//! use cases, and maps their errors to HTTP.

use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use clients::application::client_management::{
    ClientManagementCaller, ClientManagementError, ClientManagementList,
};
use clients::application::client_management_submenu::{AssignmentRequest, ClientManagementFailure};
use clients::client_management as client_management_use_cases;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::ApiState;

type ApiError = (StatusCode, Json<Value>);
type ApiResult = Result<Json<ClientManagementList>, ApiError>;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/client-management/clients", get(list_clients))
        .route("/client-management/all-clients", get(list_all_clients))
        .route(
            "/client-management/confirmed-clients",
            get(list_confirmed_clients),
        )
        .route("/client-management/po-clients", get(list_po_clients))
        .route("/client-management/ao-clients", get(list_ao_clients))
        .route(
            "/client-management/assignments",
            get(list_client_assignments),
        )
        .route(
            "/client-management/reassignments",
            get(list_client_reassignments),
        )
        .route("/client-management/officers", get(list_client_officers))
        .route(
            "/client-management/assign-docu-officer",
            post(assign_docu_officer),
        )
        .route("/client-management/reassign", post(reassign))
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

fn caller(state: &ApiState, headers: &HeaderMap) -> Option<ClientManagementCaller> {
    bearer(headers)
        .and_then(|token| state.login.verify_access(&token).ok())
        .map(|identity| ClientManagementCaller {
            staff_id: identity.staff_id.to_string(),
            audience: identity.audience,
            role: identity.role,
        })
}

fn error(status: StatusCode, code: &str, message: &str) -> ApiError {
    (status, Json(json!({ "error": code, "message": message })))
}

fn map_error(failure: ClientManagementError) -> ApiError {
    match failure {
        ClientManagementError::Unauthorized => error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Sign in to continue.",
        ),
        ClientManagementError::Forbidden => error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only administrators and managers can open client management.",
        ),
        ClientManagementError::Unexpected => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "unexpected",
            "Something went wrong.",
        ),
    }
}

fn map_failure(failure: ClientManagementFailure) -> ApiError {
    match failure {
        ClientManagementFailure::Unauthorized => error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Sign in to continue.",
        ),
        ClientManagementFailure::Forbidden => error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only administrators and managers can open client management.",
        ),
        ClientManagementFailure::Invalid(message) => {
            error(StatusCode::BAD_REQUEST, "invalid", &message)
        }
        ClientManagementFailure::NotFound(message) => {
            error(StatusCode::NOT_FOUND, "not_found", &message)
        }
        ClientManagementFailure::Conflict(message) => {
            error(StatusCode::CONFLICT, "conflict", &message)
        }
        ClientManagementFailure::Unexpected => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "unexpected",
            "Something went wrong.",
        ),
    }
}

async fn list_clients(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    let caller = caller(&state, &headers);
    client_management_use_cases::clients(state.db.clone(), caller)
        .await
        .map(Json)
        .map_err(map_error)
}

/// List All Clients.
async fn list_all_clients(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::all_clients(state.db.clone(), caller)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// List Confirmed Clients.
async fn list_confirmed_clients(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::confirmed_clients(state.db.clone(), caller)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// PO Clients.
async fn list_po_clients(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::po_clients(state.db.clone(), caller)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// AO Clients.
async fn list_ao_clients(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::ao_clients(state.db.clone(), caller)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// List Client Assignments.
async fn list_client_assignments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::assignments(state.db.clone(), caller)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// Clients Reassignment history.
async fn list_client_reassignments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::reassignment_history(state.db.clone(), caller)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

#[derive(Debug, Deserialize)]
struct OfficersQuery {
    kind: Option<String>,
}

/// Officers for the assignment forms.
async fn list_client_officers(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<OfficersQuery>,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::officers(state.db.clone(), caller, query.kind.as_deref())
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// Assign to Docu Officer.
async fn assign_docu_officer(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<AssignmentRequest>,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::assign_docu_officer(state.db.clone(), caller, body)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}

/// Clients Reassignment.
async fn reassign(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<AssignmentRequest>,
) -> Result<Json<Value>, ApiError> {
    let caller = caller(&state, &headers);
    client_management_use_cases::reassign(state.db.clone(), caller, body)
        .await
        .map(|response| Json(json!(response)))
        .map_err(map_failure)
}
