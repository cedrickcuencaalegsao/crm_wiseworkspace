use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
    Json, Router,
};

use crate::http_map::{api_failure, download_response};
use serde_json::Value;

type ApiError = (StatusCode, Json<Value>);
type ApiResult = Result<Json<Value>, ApiError>;
use crate::ApiState;
use ::admin::application::*;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/admin/lookups", get(lookups))
        // A.4 users, roles, departments
        .route("/admin/users", get(list_users).post(create_user))
        .route("/admin/users/{id}", get(get_user).patch(update_user))
        .route("/admin/users/{id}/password", post(reset_password))
        .route("/admin/roles", get(list_roles).post(create_role))
        .route("/admin/roles/{id}", get(get_role).patch(update_role))
        .route(
            "/admin/roles/{id}/permissions",
            axum::routing::put(put_role_permissions),
        )
        .route("/admin/roles/{id}/users", post(add_role_user))
        .route(
            "/admin/roles/{id}/users/{assignment_id}",
            axum::routing::delete(remove_role_user),
        )
        .route(
            "/admin/departments",
            get(list_departments).post(create_department),
        )
        .route(
            "/admin/departments/{id}",
            axum::routing::patch(update_department),
        )
        // A.5 MFA policy and audit log
        .route("/admin/mfa-policy", get(get_mfa_policy).put(put_mfa_policy))
        .route("/admin/users/{id}/mfa", axum::routing::put(put_user_mfa))
        .route("/admin/audit", get(list_audit))
        // A.6 records, packages and services
        .route("/admin/records/{kind}", get(list_records))
        .route(
            "/admin/records/{kind}/{id}",
            get(get_record).patch(update_record).delete(delete_record),
        )
        .route("/admin/catalog", get(list_catalog).post(create_catalog))
        .route(
            "/admin/catalog/{kind}/{id}",
            axum::routing::patch(update_catalog).delete(delete_catalog),
        )
        // A.7 masterlists
        .route(
            "/admin/masterlists/{list}",
            get(list_master).post(create_master),
        )
        .route(
            "/admin/masterlists/{list}/{id}",
            axum::routing::patch(update_master).delete(delete_master),
        )
        // A.8 institutions
        .route(
            "/admin/institutions",
            get(list_institutions).post(create_institution),
        )
        .route(
            "/admin/institutions/{id}",
            get(get_institution)
                .patch(update_institution)
                .delete(delete_institution),
        )
        .route("/admin/institutions/{id}/programs", post(create_program))
        .route(
            "/admin/programs/{id}",
            axum::routing::patch(update_program).delete(delete_program),
        )
        .route("/admin/programs/{id}/intakes", post(create_intake))
        .route("/admin/intakes/{id}", axum::routing::delete(delete_intake))
        // A.9 settings
        .route("/admin/settings", get(get_settings))
        .route("/admin/settings/branding", axum::routing::put(put_branding))
        .route(
            "/admin/checklists",
            get(list_checklists).post(create_checklist),
        )
        .route(
            "/admin/checklists/{id}",
            axum::routing::patch(update_checklist).delete(delete_checklist),
        )
        .route("/admin/fees", get(list_fees).post(create_fee))
        .route(
            "/admin/fees/{id}",
            axum::routing::patch(update_fee).delete(delete_fee),
        )
        // A.11, A.12, A.13 reports, branches, exports
        .route("/admin/reports", get(reports))
        .route("/admin/branches", get(list_branches).post(create_branch))
        .route("/admin/branches/{id}", axum::routing::patch(update_branch))
        .route("/admin/export", get(export))
        // A.14 clients
        .route("/admin/clients", get(list_clients))
        .route("/admin/clients/reassign", post(bulk_reassign))
        // A.15 archive
        .route("/admin/archive", get(list_archive))
        .route("/admin/archive/{id}/restore", post(restore_archive))
        // Staff access requests from /auth/staff/request-access
        .route("/admin/access-requests", get(list_access_requests))
        .route(
            "/admin/access-requests/{id}/approve",
            post(approve_access_request),
        )
        .route(
            "/admin/access-requests/{id}/details",
            axum::routing::put(save_access_request_details),
        )
        .route(
            "/admin/access-requests/{id}/reject",
            post(reject_access_request),
        )
        .route(
            "/admin/access-requests/{id}/resend",
            post(resend_access_email),
        )
}

async fn lookups(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::lookups(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_users(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_users(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn get_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::get_user(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_user(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_user(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn reset_password(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::reset_password(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_roles(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_roles(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_role(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_role(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_role(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_role(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn get_role(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::get_role(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn put_role_permissions(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::put_role_permissions(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn add_role_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::add_role_user(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn remove_role_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((id, assignment_id)): Path<(String, String)>,
) -> ApiResult {
    ::admin::application::remove_role_user(&state, headers, (id, assignment_id))
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_departments(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_departments(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_department(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_department(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_department(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_department(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn get_mfa_policy(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::get_mfa_policy(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn put_mfa_policy(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::put_mfa_policy(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn put_user_mfa(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::put_user_mfa(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_audit(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<AuditQuery>,
) -> ApiResult {
    ::admin::application::list_audit(&state, headers, filter)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_records(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(kind): Path<String>,
    Query(filter): Query<RecordQuery>,
) -> ApiResult {
    ::admin::application::list_records(&state, headers, kind, filter)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn get_record(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult {
    ::admin::application::get_record(&state, headers, (kind, id))
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_record(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_record(&state, headers, (kind, id), body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_record(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult {
    ::admin::application::delete_record(&state, headers, (kind, id))
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_catalog(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_catalog(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_catalog(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_catalog(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_catalog(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_catalog(&state, headers, (kind, id), body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_catalog(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult {
    ::admin::application::delete_catalog(&state, headers, (kind, id))
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(list): Path<String>,
) -> ApiResult {
    ::admin::application::list_master(&state, headers, list)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(list): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_master(&state, headers, list, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((list, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_master(&state, headers, (list, id), body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((list, id)): Path<(String, String)>,
) -> ApiResult {
    ::admin::application::delete_master(&state, headers, (list, id))
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_institutions(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_institutions(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn get_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::get_institution(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_institution(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_institution(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::delete_institution(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_program(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_program(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_program(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_program(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_program(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::delete_program(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_intake(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_intake(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_intake(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::delete_intake(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn get_settings(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::get_settings(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn put_branding(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::put_branding(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_checklists(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_checklists(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_checklist(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_checklist(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_checklist(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_checklist(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_checklist(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::delete_checklist(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_fees(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_fees(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_fee(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_fee(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_fee(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_fee(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn delete_fee(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::delete_fee(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn reports(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<ReportQuery>,
) -> ApiResult {
    ::admin::application::reports(&state, headers, filter)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_branches(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_branches(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn create_branch(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::create_branch(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn update_branch(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::update_branch(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_clients(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<RecordQuery>,
) -> ApiResult {
    ::admin::application::list_clients(&state, headers, filter)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn bulk_reassign(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::bulk_reassign(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn list_archive(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    ::admin::application::list_archive(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn restore_archive(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::restore_archive(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn export(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    ::admin::application::export(&state, headers, query)
        .await
        .map(download_response)
        .map_err(api_failure)
}

async fn list_access_requests(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<AccessRequestQuery>,
) -> ApiResult {
    ::admin::application::list_access_requests(&state, headers, query)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn save_access_request_details(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    ::admin::application::save_access_request_details(&state, headers, id, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn approve_access_request(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<Value>>,
) -> ApiResult {
    ::admin::application::approve_access_request(&state, headers, id, body.map(|Json(v)| v))
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn resend_access_email(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::resend_access_email(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

async fn reject_access_request(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    ::admin::application::reject_access_request(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}
