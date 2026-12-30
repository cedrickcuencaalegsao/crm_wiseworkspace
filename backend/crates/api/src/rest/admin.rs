//! Admin API (features.md section 6, A.4 to A.16).
//! Every route here is for administrators only: the access token must carry the admin role.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::ApiState;

type ApiError = (StatusCode, Json<Value>);
type ApiResult = Result<Json<Value>, ApiError>;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/admin/lookups", get(lookups))
        // A.4 users, roles, departments
        .route("/admin/users", get(list_users).post(create_user))
        .route("/admin/users/{id}", get(get_user).patch(update_user))
        .route("/admin/users/{id}/password", post(reset_password))
        .route("/admin/roles", get(list_roles).post(create_role))
        .route(
            "/admin/roles/{id}",
            get(get_role).patch(update_role),
        )
        .route(
            "/admin/roles/{id}/permissions",
            axum::routing::put(put_role_permissions),
        )
        .route("/admin/roles/{id}/users", post(add_role_user))
        .route(
            "/admin/roles/{id}/users/{assignment_id}",
            axum::routing::delete(remove_role_user),
        )
        .route("/admin/departments", get(list_departments).post(create_department))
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
            get(get_record)
                .patch(update_record)
                .delete(delete_record),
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
        .route(
            "/admin/institutions/{id}/programs",
            post(create_program),
        )
        .route(
            "/admin/programs/{id}",
            axum::routing::patch(update_program).delete(delete_program),
        )
        .route("/admin/programs/{id}/intakes", post(create_intake))
        .route("/admin/intakes/{id}", axum::routing::delete(delete_intake))
        // A.9 settings
        .route("/admin/settings", get(get_settings))
        .route("/admin/settings/branding", axum::routing::put(put_branding))
        .route("/admin/checklists", get(list_checklists).post(create_checklist))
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
        .route("/admin/access-requests/{id}/approve", post(approve_access_request))
        .route(
            "/admin/access-requests/{id}/details",
            axum::routing::put(save_access_request_details),
        )
        .route("/admin/access-requests/{id}/reject", post(reject_access_request))
        .route("/admin/access-requests/{id}/resend", post(resend_access_email))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn err(status: StatusCode, code: &str, message: impl Into<String>) -> ApiError {
    (
        status,
        Json(json!({ "error": code, "message": message.into() })),
    )
}

fn unauthorized() -> ApiError {
    err(StatusCode::UNAUTHORIZED, "unauthorized", "Sign in to continue.")
}

fn db_error(context: &str, error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db) = &error {
        let code = db.code().map(|c| c.to_string()).unwrap_or_default();
        if code == "23505" {
            return err(
                StatusCode::CONFLICT,
                "duplicate",
                "A record with the same unique value already exists.",
            );
        }
        if code == "23503" {
            return err(
                StatusCode::UNPROCESSABLE_ENTITY,
                "in_use",
                "This record is linked to other records, so it cannot be removed. Deactivate it instead.",
            );
        }
        if code == "23514" || code == "22P02" || code == "22007" || code == "22008" {
            return err(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_request",
                "One of the values is not allowed.",
            );
        }
    }
    tracing::error!(%error, context, "admin query failed");
    err(
        StatusCode::INTERNAL_SERVER_ERROR,
        "unexpected",
        "Something went wrong.",
    )
}

fn invalid(message: impl Into<String>) -> ApiError {
    err(StatusCode::UNPROCESSABLE_ENTITY, "invalid_request", message)
}

fn not_found() -> ApiError {
    err(StatusCode::NOT_FOUND, "not_found", "Record not found.")
}

struct Admin {
    staff_id: String,
    branch_id: Option<String>,
}

/// Admin-only gate. The token must be valid and carry the admin role.
fn require_admin(state: &ApiState, headers: &HeaderMap) -> Result<Admin, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(unauthorized)?;
    let identity = state
        .login
        .verify_access(token)
        .map_err(|_| unauthorized())?;
    if !identity.role.eq_ignore_ascii_case("admin") {
        return Err(err(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only administrators can use this page.",
        ));
    }
    Ok(Admin {
        staff_id: identity.staff_id.to_string(),
        branch_id: identity.branch_id.map(|id| id.to_string()),
    })
}

fn is_uuid(value: &str) -> bool {
    let mut groups = value.split('-');
    for width in [8, 4, 4, 4, 12] {
        match groups.next() {
            Some(group) if group.len() == width && group.bytes().all(|b| b.is_ascii_hexdigit()) => {}
            _ => return false,
        }
    }
    groups.next().is_none()
}

fn uuid_or_invalid(value: &str, what: &str) -> Result<String, ApiError> {
    let value = value.trim();
    if is_uuid(value) {
        Ok(value.to_owned())
    } else {
        Err(invalid(format!("{what} must be a valid id.")))
    }
}

/// Runs a query that returns one JSON text column.
async fn json_rows(db: &PgPool, sql: &str, binds: &[String]) -> Result<Value, ApiError> {
    let mut query = sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(sql.to_owned()));
    for bind in binds {
        query = query.bind(bind);
    }
    let text = query
        .fetch_one(db)
        .await
        .map_err(|e| db_error("admin json rows", e))?;
    serde_json::from_str(&text).map_err(|_| {
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "unexpected",
            "Something went wrong.",
        )
    })
}

async fn audit(
    db: &PgPool,
    admin: &Admin,
    action: &str,
    entity_type: &str,
    entity_id: Option<&str>,
    meta: Value,
) {
    let entity_id = entity_id.filter(|id| is_uuid(id)).map(str::to_owned);
    let result = sqlx::query(
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
         VALUES ('staff', $1::uuid, $2, $3, $4::uuid, $5::uuid, $6::jsonb)",
    )
    .bind(&admin.staff_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(&admin.branch_id)
    .bind(meta.to_string())
    .execute(db)
    .await;
    if let Err(error) = result {
        tracing::error!(%error, "admin audit insert failed");
    }
}

fn text<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body.get(key).and_then(Value::as_str).map(str::trim)
}

fn text_or<'a>(body: &'a Value, key: &str, fallback: &'a str) -> &'a str {
    text(body, key).unwrap_or(fallback)
}

fn boolean(body: &Value, key: &str) -> Option<bool> {
    body.get(key).and_then(Value::as_bool)
}

fn integer(body: &Value, key: &str) -> Option<i64> {
    match body.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().parse::<f64>().ok().map(|f| f.round() as i64),
        _ => None,
    }
}

fn number(body: &Value, key: &str) -> Option<f64> {
    match body.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Optional id field: missing = None (leave unchanged is decided by caller), "" = clear.
fn optional_id(body: &Value, key: &str) -> Result<Option<Option<String>>, ApiError> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(Some(None)),
        Some(Value::String(s)) => Ok(Some(Some(uuid_or_invalid(s, key)?))),
        _ => Err(invalid(format!("{key} must be an id."))),
    }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

fn currency_ok(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

// ---------------------------------------------------------------------------
// Lookups
// ---------------------------------------------------------------------------

async fn lookups(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let value = json_rows(
        &state.db,
        r#"SELECT jsonb_build_object(
            'roles', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name, 'description', COALESCE(description, ''), 'is_system', is_system) ORDER BY name), '[]'::jsonb) FROM roles),
            'departments', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name, 'is_active', is_active) ORDER BY name), '[]'::jsonb) FROM departments),
            'branches', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name, 'country_code', country_code, 'is_active', is_active) ORDER BY name), '[]'::jsonb) FROM branches),
            'countries', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'iso2', iso2, 'name', name, 'is_destination', is_destination, 'is_active', is_active) ORDER BY name), '[]'::jsonb) FROM countries),
            'document_types', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM document_types WHERE is_active),
            'officers', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', u.id, 'name', trim(u.first_name || ' ' || u.last_name), 'email', u.email) ORDER BY u.first_name, u.last_name), '[]'::jsonb) FROM staff_users u WHERE u.status = 'active')
        )::text"#,
        &[],
    )
    .await?;
    Ok(Json(value))
}

// ---------------------------------------------------------------------------
// A.4 Users, roles and departments
// ---------------------------------------------------------------------------

const USER_JSON: &str = r#"jsonb_build_object(
    'id', u.id,
    'email', u.email,
    'first_name', u.first_name,
    'last_name', u.last_name,
    'name', trim(u.first_name || ' ' || u.last_name),
    'phone', COALESCE(u.phone, ''),
    'status', u.status,
    'mfa_enabled', u.mfa_enabled,
    'last_login_at', COALESCE(to_char(u.last_login_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), ''),
    'created_at', to_char(u.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD'),
    'assignments', COALESCE((
        SELECT jsonb_agg(jsonb_build_object(
            'id', a.id,
            'role_id', r.id, 'role', r.code, 'role_name', r.name,
            'department_id', d.id, 'department', d.code, 'department_name', d.name,
            'branch_id', b.id, 'branch', b.name, 'branch_code', b.code,
            'is_primary', a.is_primary
        ) ORDER BY a.is_primary DESC, d.name)
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        JOIN departments d ON d.id = a.department_id
        JOIN branches b ON b.id = a.branch_id
        WHERE a.staff_id = u.id
    ), '[]'::jsonb)
)"#;

async fn list_users(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let sql = format!(
        "SELECT COALESCE(jsonb_agg({USER_JSON} ORDER BY u.first_name, u.last_name), '[]'::jsonb)::text FROM staff_users u"
    );
    Ok(Json(json!({ "users": json_rows(&state.db, &sql, &[]).await? })))
}

async fn user_json(db: &PgPool, id: &str) -> Result<Value, ApiError> {
    let sql = format!("SELECT COALESCE((SELECT {USER_JSON} FROM staff_users u WHERE u.id = $1::uuid), 'null'::jsonb)::text");
    let value = json_rows(db, &sql, &[id.to_owned()]).await?;
    if value.is_null() {
        Err(not_found())
    } else {
        Ok(value)
    }
}

async fn get_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    Ok(Json(user_json(&state.db, &id).await?))
}

fn hash_password(password: &str) -> Result<String, ApiError> {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
    let salt = SaltString::generate(&mut OsRng);
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| {
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "unexpected",
                "The password could not be saved.",
            )
        })
}

struct AssignmentInput {
    role_id: String,
    department_id: String,
    branch_id: String,
}

fn parse_assignments(body: &Value) -> Result<Option<Vec<AssignmentInput>>, ApiError> {
    let Some(list) = body.get("assignments") else {
        return Ok(None);
    };
    let Some(items) = list.as_array() else {
        return Err(invalid("Assignments must be a list."));
    };
    let mut out = Vec::new();
    for item in items {
        let role_id = uuid_or_invalid(text(item, "role_id").unwrap_or(""), "Role")?;
        let department_id = uuid_or_invalid(text(item, "department_id").unwrap_or(""), "Department")?;
        let branch_id = uuid_or_invalid(text(item, "branch_id").unwrap_or(""), "Branch")?;
        if !out.iter().any(|a: &AssignmentInput| {
            a.role_id == role_id && a.department_id == department_id && a.branch_id == branch_id
        }) {
            out.push(AssignmentInput {
                role_id,
                department_id,
                branch_id,
            });
        }
    }
    if out.is_empty() {
        return Err(invalid("Give the user at least one role, department and branch."));
    }
    Ok(Some(out))
}

async fn write_assignments(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    staff_id: &str,
    assignments: &[AssignmentInput],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM staff_assignments WHERE staff_id = $1::uuid")
        .bind(staff_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_error("clear assignments", e))?;
    for (index, a) in assignments.iter().enumerate() {
        sqlx::query(
            "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, $5)",
        )
        .bind(staff_id)
        .bind(&a.department_id)
        .bind(&a.role_id)
        .bind(&a.branch_id)
        .bind(index == 0)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_error("insert assignment", e))?;
    }
    Ok(())
}

async fn create_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let email = text_or(&body, "email", "").to_lowercase();
    let first_name = text_or(&body, "first_name", "");
    let last_name = text_or(&body, "last_name", "");
    let password = body.get("password").and_then(Value::as_str).unwrap_or("");
    if !email.contains('@') || email.len() < 5 {
        return Err(invalid("Enter a valid email."));
    }
    if first_name.is_empty() || last_name.is_empty() {
        return Err(invalid("Enter the first and last name."));
    }
    if password.len() < 8 {
        return Err(invalid("The temporary password must be at least 8 characters."));
    }
    let assignments = parse_assignments(&body)?
        .ok_or_else(|| invalid("Give the user at least one role, department and branch."))?;
    let hash = hash_password(password)?;
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let id: String = sqlx::query_scalar(
        "INSERT INTO staff_users (email, password_hash, first_name, last_name, phone, status)
         VALUES ($1, $2, $3, $4, NULLIF($5, ''), 'active') RETURNING id::text",
    )
    .bind(&email)
    .bind(&hash)
    .bind(first_name)
    .bind(last_name)
    .bind(text_or(&body, "phone", ""))
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db_error("create user", e))?;
    write_assignments(&mut tx, &id, &assignments).await?;
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "created", "staff_user", Some(&id), json!({ "email": email })).await;
    Ok(Json(user_json(&state.db, &id).await?))
}

async fn update_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    let assignments = parse_assignments(&body)?;
    if let Some(status) = text(&body, "status") {
        if !matches!(status, "active" | "suspended" | "invited") {
            return Err(invalid("Status must be active, suspended or invited."));
        }
        if id == admin.staff_id && status != "active" {
            return Err(invalid("You cannot suspend your own admin account."));
        }
    }
    if id == admin.staff_id {
        if let Some(list) = &assignments {
            let keeps_admin: Option<bool> = sqlx::query_scalar(
                "SELECT bool_or(code = 'admin') FROM roles WHERE id::text = ANY($1)",
            )
            .bind(list.iter().map(|a| a.role_id.clone()).collect::<Vec<_>>())
            .fetch_one(&state.db)
            .await
            .map_err(|e| db_error("role check", e))?;
            if keeps_admin != Some(true) {
                return Err(invalid("You cannot remove the admin role from your own account."));
            }
        }
    }
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let updated = sqlx::query(
        "UPDATE staff_users SET
            first_name = COALESCE(NULLIF($2, ''), first_name),
            last_name = COALESCE(NULLIF($3, ''), last_name),
            email = COALESCE(NULLIF($4, ''), email),
            phone = CASE WHEN $5::text IS NULL THEN phone ELSE NULLIF($5, '') END,
            status = COALESCE(NULLIF($6, ''), status)
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "first_name", ""))
    .bind(text_or(&body, "last_name", ""))
    .bind(text_or(&body, "email", "").to_lowercase())
    .bind(body.get("phone").and_then(Value::as_str).map(str::trim))
    .bind(text_or(&body, "status", ""))
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error("update user", e))?;
    if updated.rows_affected() == 0 {
        return Err(not_found());
    }
    if let Some(list) = &assignments {
        write_assignments(&mut tx, &id, list).await?;
    }
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "changed", "staff_user", Some(&id), json!({ "fields": body.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() })).await;
    Ok(Json(user_json(&state.db, &id).await?))
}

async fn reset_password(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    let password = body.get("password").and_then(Value::as_str).unwrap_or("");
    if password.len() < 8 {
        return Err(invalid("The password must be at least 8 characters."));
    }
    let hash = hash_password(password)?;
    let done = sqlx::query(
        "UPDATE staff_users SET password_hash = $2, failed_login_count = 0, locked_until = NULL WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(&hash)
    .execute(&state.db)
    .await
    .map_err(|e| db_error("reset password", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "staff_user", Some(&id), json!({ "password_reset": true })).await;
    Ok(Json(json!({ "ok": true })))
}

async fn list_roles(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let value = json_rows(
        &state.db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', r.id, 'code', r.code, 'name', r.name, 'description', COALESCE(r.description, ''), 'is_system', r.is_system,
              'users', (SELECT COUNT(DISTINCT a.staff_id) FROM staff_assignments a WHERE a.role_id = r.id),
              'permissions', (SELECT COALESCE(jsonb_agg(p.code ORDER BY p.code), '[]'::jsonb) FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id WHERE rp.role_id = r.id)
            ) ORDER BY (r.code = 'admin') DESC, r.name), '[]'::jsonb)::text FROM roles r"#,
        &[],
    )
    .await?;
    Ok(Json(json!({ "roles": value })))
}

async fn create_role(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the role name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() { slug(name) } else { slug(given) }
    };
    let id: String = sqlx::query_scalar(
        "INSERT INTO roles (code, name, description, is_system) VALUES ($1, $2, NULLIF($3, ''), FALSE) RETURNING id::text",
    )
    .bind(&code)
    .bind(name)
    .bind(text_or(&body, "description", ""))
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create role", e))?;
    audit(&state.db, &admin, "created", "role", Some(&id), json!({ "code": code })).await;
    Ok(Json(json!({ "id": id })))
}

async fn update_role(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let done = sqlx::query(
        "UPDATE roles SET name = COALESCE(NULLIF($2, ''), name),
            description = CASE WHEN $3::text IS NULL THEN description ELSE NULLIF($3, '') END
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "name", ""))
    .bind(body.get("description").and_then(Value::as_str))
    .execute(&state.db)
    .await
    .map_err(|e| db_error("update role", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "role", Some(&id), json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

async fn role_detail(db: &PgPool, id: &str) -> Result<Value, ApiError> {
    let value = json_rows(
        db,
        r#"SELECT COALESCE((SELECT jsonb_build_object(
              'role', jsonb_build_object(
                 'id', r.id, 'code', r.code, 'name', r.name,
                 'description', COALESCE(r.description, ''), 'is_system', r.is_system),
              'permissions', (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'id', p.id, 'code', p.code, 'module', p.module,
                    'description', COALESCE(p.description, ''),
                    'granted', EXISTS (SELECT 1 FROM role_permissions rp WHERE rp.role_id = r.id AND rp.permission_id = p.id)
                 ) ORDER BY p.module, p.code), '[]'::jsonb) FROM permissions p),
              'users', (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'assignment_id', a.id,
                    'staff_id', u.id,
                    'name', trim(u.first_name || ' ' || u.last_name),
                    'email', u.email,
                    'status', u.status,
                    'department_id', d.id, 'department', d.name,
                    'branch_id', b.id, 'branch', b.name,
                    'is_primary', a.is_primary,
                    'assignment_count', (SELECT COUNT(*) FROM staff_assignments x WHERE x.staff_id = u.id)
                 ) ORDER BY u.first_name, u.last_name, d.name, b.name), '[]'::jsonb)
                 FROM staff_assignments a
                 JOIN staff_users u ON u.id = a.staff_id
                 JOIN departments d ON d.id = a.department_id
                 JOIN branches b ON b.id = a.branch_id
                 WHERE a.role_id = r.id),
              'staff', (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'id', u.id, 'name', trim(u.first_name || ' ' || u.last_name), 'email', u.email, 'status', u.status,
                    'has_role', EXISTS (SELECT 1 FROM staff_assignments a WHERE a.staff_id = u.id AND a.role_id = r.id)
                 ) ORDER BY u.first_name, u.last_name), '[]'::jsonb) FROM staff_users u),
              'departments', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', d.id, 'code', d.code, 'name', d.name) ORDER BY d.name), '[]'::jsonb) FROM departments d),
              'branches', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', b.id, 'code', b.code, 'name', b.name) ORDER BY b.name), '[]'::jsonb) FROM branches b)
            ) FROM roles r WHERE r.id = $1::uuid), 'null'::jsonb)::text"#,
        &[id.to_owned()],
    )
    .await?;
    if value.is_null() {
        Err(not_found())
    } else {
        Ok(value)
    }
}

/// One role with its permissions, the users who hold it, and the choices for adding users.
async fn get_role(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    Ok(Json(role_detail(&state.db, &id).await?))
}

/// Replaces the permissions granted to a role with the given permission ids.
async fn put_role_permissions(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let Some(items) = body.get("permission_ids").and_then(Value::as_array) else {
        return Err(invalid("Send the list of permissions."));
    };
    let mut ids: Vec<String> = Vec::new();
    for item in items {
        let pid = uuid_or_invalid(item.as_str().unwrap_or(""), "Permission")?;
        if !ids.contains(&pid) {
            ids.push(pid);
        }
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM roles WHERE id = $1::uuid)")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("check role", e))?;
    if !exists {
        return Err(not_found());
    }
    let known: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM permissions WHERE id::text = ANY($1)")
        .bind(&ids)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("check permissions", e))?;
    if known != ids.len() as i64 {
        return Err(invalid("One of the permissions does not exist."));
    }
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error("save role permissions", e))?;
    sqlx::query(
        "DELETE FROM role_permissions WHERE role_id = $1::uuid AND NOT (permission_id::text = ANY($2))",
    )
    .bind(&id)
    .bind(&ids)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error("save role permissions", e))?;
    sqlx::query(
        "INSERT INTO role_permissions (role_id, permission_id)
         SELECT $1::uuid, p.id FROM permissions p WHERE p.id::text = ANY($2)
         ON CONFLICT DO NOTHING",
    )
    .bind(&id)
    .bind(&ids)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error("save role permissions", e))?;
    tx.commit()
        .await
        .map_err(|e| db_error("save role permissions", e))?;
    audit(&state.db, &admin, "changed", "role", Some(&id), json!({ "permissions": ids.len() })).await;
    Ok(Json(role_detail(&state.db, &id).await?))
}

/// Gives a staff account this role in one department and branch.
async fn add_role_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let staff_id = uuid_or_invalid(text_or(&body, "staff_id", ""), "User")?;
    let department_id = uuid_or_invalid(text_or(&body, "department_id", ""), "Department")?;
    let branch_id = uuid_or_invalid(text_or(&body, "branch_id", ""), "Branch")?;
    let role_exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM roles WHERE id = $1::uuid)")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("check role", e))?;
    if !role_exists {
        return Err(not_found());
    }
    let staff_exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM staff_users WHERE id = $1::uuid)")
        .bind(&staff_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("check user", e))?;
    if !staff_exists {
        return Err(invalid("Choose a user."));
    }
    let inserted = sqlx::query(
        "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
         SELECT $1::uuid, d.id, $3::uuid, b.id,
                NOT EXISTS (SELECT 1 FROM staff_assignments a WHERE a.staff_id = $1::uuid)
         FROM departments d, branches b
         WHERE d.id = $2::uuid AND b.id = $4::uuid
           AND NOT EXISTS (
             SELECT 1 FROM staff_assignments a
             WHERE a.staff_id = $1::uuid AND a.department_id = d.id AND a.role_id = $3::uuid AND a.branch_id = b.id
           )",
    )
    .bind(&staff_id)
    .bind(&department_id)
    .bind(&id)
    .bind(&branch_id)
    .execute(&state.db)
    .await
    .map_err(|e| db_error("add role user", e))?;
    if inserted.rows_affected() == 0 {
        let duplicate: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM staff_assignments WHERE staff_id = $1::uuid AND department_id = $2::uuid AND role_id = $3::uuid AND branch_id = $4::uuid)",
        )
        .bind(&staff_id)
        .bind(&department_id)
        .bind(&id)
        .bind(&branch_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("check role user", e))?;
        if duplicate {
            return Err(invalid("This user already has this role in that department and branch."));
        }
        return Err(invalid("Choose a department and a branch."));
    }
    audit(&state.db, &admin, "changed", "role", Some(&id), json!({ "added_user": staff_id })).await;
    Ok(Json(role_detail(&state.db, &id).await?))
}

/// Takes this role away from one assignment. A user keeps at least one role,
/// and the administrator role always keeps at least one active user.
async fn remove_role_user(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((id, assignment_id)): Path<(String, String)>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let assignment_id = uuid_or_invalid(&assignment_id, "Assignment")?;
    let row: Option<(String, bool, bool, i64)> = sqlx::query_as(
        "SELECT a.staff_id::text, a.is_primary, r.code = 'admin',
                (SELECT COUNT(*) FROM staff_assignments x WHERE x.staff_id = a.staff_id)
         FROM staff_assignments a JOIN roles r ON r.id = a.role_id
         WHERE a.id = $1::uuid AND a.role_id = $2::uuid",
    )
    .bind(&assignment_id)
    .bind(&id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| db_error("find role user", e))?;
    let Some((staff_id, was_primary, is_admin_role, assignment_count)) = row else {
        return Err(not_found());
    };
    if assignment_count <= 1 {
        return Err(invalid(
            "This is the user's only role. Give the user another role on the Users page instead of removing it.",
        ));
    }
    if is_admin_role {
        let others: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT a.staff_id) FROM staff_assignments a
             JOIN staff_users u ON u.id = a.staff_id
             WHERE a.role_id = $1::uuid AND a.staff_id <> $2::uuid AND u.status = 'active'",
        )
        .bind(&id)
        .bind(&staff_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("count administrators", e))?;
        if others == 0 {
            return Err(invalid("At least one active user must keep the administrator role."));
        }
    }
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error("remove role user", e))?;
    sqlx::query("DELETE FROM staff_assignments WHERE id = $1::uuid")
        .bind(&assignment_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("remove role user", e))?;
    if was_primary {
        sqlx::query(
            "UPDATE staff_assignments SET is_primary = TRUE
             WHERE id = (SELECT id FROM staff_assignments WHERE staff_id = $1::uuid ORDER BY created_at, id LIMIT 1)",
        )
        .bind(&staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("move primary assignment", e))?;
    }
    tx.commit()
        .await
        .map_err(|e| db_error("remove role user", e))?;
    audit(&state.db, &admin, "changed", "role", Some(&id), json!({ "removed_user": staff_id })).await;
    Ok(Json(role_detail(&state.db, &id).await?))
}

async fn list_departments(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let value = json_rows(
        &state.db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', d.id, 'code', d.code, 'name', d.name, 'is_active', d.is_active,
              'users', (SELECT COUNT(DISTINCT a.staff_id) FROM staff_assignments a WHERE a.department_id = d.id)
            ) ORDER BY d.name), '[]'::jsonb)::text FROM departments d"#,
        &[],
    )
    .await?;
    Ok(Json(json!({ "departments": value })))
}

async fn create_department(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the department name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() { slug(name) } else { slug(given) }
    };
    let id: String = sqlx::query_scalar(
        "INSERT INTO departments (code, name) VALUES ($1, $2) RETURNING id::text",
    )
    .bind(&code)
    .bind(name)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create department", e))?;
    audit(&state.db, &admin, "created", "department", Some(&id), json!({ "code": code })).await;
    Ok(Json(json!({ "id": id })))
}

async fn update_department(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Department")?;
    let done = sqlx::query(
        "UPDATE departments SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active) WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "name", ""))
    .bind(boolean(&body, "is_active"))
    .execute(&state.db)
    .await
    .map_err(|e| db_error("update department", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "department", Some(&id), json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------------------
// A.5 MFA policy and audit log viewer
// ---------------------------------------------------------------------------

async fn read_setting(db: &PgPool, key: &str) -> Result<Value, ApiError> {
    let text: Option<String> = sqlx::query_scalar("SELECT value::text FROM app_settings WHERE key = $1")
        .bind(key)
        .fetch_optional(db)
        .await
        .map_err(|e| db_error("read setting", e))?;
    Ok(text
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null))
}

async fn write_setting(db: &PgPool, admin: &Admin, key: &str, value: &Value) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO app_settings (key, value, updated_by, updated_at) VALUES ($1, $2::jsonb, $3::uuid, now())
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(key)
    .bind(value.to_string())
    .bind(&admin.staff_id)
    .execute(db)
    .await
    .map_err(|e| db_error("write setting", e))?;
    Ok(())
}

async fn mfa_policy_json(db: &PgPool) -> Result<Value, ApiError> {
    let policy = read_setting(db, "mfa_policy").await?;
    let mode = policy
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("optional")
        .to_owned();
    let users = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', u.id, 'name', trim(u.first_name || ' ' || u.last_name), 'email', u.email, 'status', u.status,
              'mfa_enabled', u.mfa_enabled,
              'is_admin', EXISTS (SELECT 1 FROM staff_assignments a JOIN roles r ON r.id = a.role_id WHERE a.staff_id = u.id AND r.code = 'admin')
            ) ORDER BY u.first_name, u.last_name), '[]'::jsonb)::text
           FROM staff_users u"#,
        &[],
    )
    .await?;
    let list = users.as_array().cloned().unwrap_or_default();
    let enabled = list.iter().filter(|u| u["mfa_enabled"] == json!(true)).count();
    Ok(json!({
        "mode": mode,
        "users": users,
        "enabled_count": enabled,
        "total": list.len(),
        "challenge_available": false,
        "note": "Sign-in does not ask for a second factor yet. Accounts marked as MFA required cannot finish signing in until that step exists, so the policy is saved but not enforced at sign-in."
    }))
}

async fn get_mfa_policy(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    Ok(Json(mfa_policy_json(&state.db).await?))
}

async fn put_mfa_policy(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let mode = text_or(&body, "mode", "");
    if !matches!(mode, "optional" | "required_admins" | "required_all") {
        return Err(invalid("Mode must be optional, required_admins or required_all."));
    }
    write_setting(&state.db, &admin, "mfa_policy", &json!({ "mode": mode })).await?;
    audit(&state.db, &admin, "changed", "mfa_policy", None, json!({ "mode": mode })).await;
    Ok(Json(mfa_policy_json(&state.db).await?))
}

async fn put_user_mfa(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    let enabled = boolean(&body, "enabled").ok_or_else(|| invalid("enabled must be true or false."))?;
    let done = sqlx::query("UPDATE staff_users SET mfa_enabled = $2 WHERE id = $1::uuid")
        .bind(&id)
        .bind(enabled)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("user mfa", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "staff_user", Some(&id), json!({ "mfa_enabled": enabled })).await;
    Ok(Json(mfa_policy_json(&state.db).await?))
}

#[derive(Deserialize)]
struct AuditQuery {
    #[serde(default)]
    action: String,
    #[serde(default)]
    entity_type: String,
    #[serde(default)]
    actor: String,
    #[serde(default)]
    branch_id: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    limit: Option<i64>,
}

fn audit_sql(filter: &AuditQuery) -> (String, Vec<String>) {
    let limit = filter.limit.unwrap_or(300).clamp(1, 5000);
    let sql = format!(
        r#"SELECT COALESCE(jsonb_agg(row ORDER BY row->>'at' DESC), '[]'::jsonb)::text FROM (
            SELECT jsonb_build_object(
                'id', a.id,
                'at', to_char(a.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'),
                'actor', CASE WHEN a.actor_type = 'system' THEN 'System'
                              ELSE COALESCE(trim(u.first_name || ' ' || u.last_name), p.email::text, 'Unknown') END,
                'actor_type', a.actor_type,
                'action', a.action,
                'entity_type', a.entity_type,
                'entity_id', COALESCE(a.entity_id::text, ''),
                'branch', COALESCE(b.name, ''),
                'ip', COALESCE(host(a.ip_address), ''),
                'meta', a.meta
            ) AS row, a.created_at
            FROM audit_logs a
            LEFT JOIN staff_users u ON u.id = a.actor_id AND a.actor_type = 'staff'
            LEFT JOIN portal_users p ON p.id = a.actor_id AND a.actor_type = 'portal'
            LEFT JOIN branches b ON b.id = a.branch_id
            WHERE ($1 = '' OR a.action ILIKE '%' || $1 || '%')
              AND ($2 = '' OR a.entity_type = $2)
              AND ($3 = '' OR a.actor_id::text = $3)
              AND ($4 = '' OR a.branch_id::text = $4)
              AND ($5 = '' OR a.created_at >= ($5::date)::timestamp AT TIME ZONE 'Asia/Manila')
              AND ($6 = '' OR a.created_at < (($6::date + 1)::timestamp AT TIME ZONE 'Asia/Manila'))
              AND ($7 = '' OR a.action ILIKE '%' || $7 || '%' OR a.entity_type ILIKE '%' || $7 || '%'
                   OR COALESCE(u.first_name || ' ' || u.last_name, '') ILIKE '%' || $7 || '%'
                   OR a.meta::text ILIKE '%' || $7 || '%')
            ORDER BY a.created_at DESC, a.id DESC
            LIMIT {limit}
        ) s"#
    );
    let binds = vec![
        filter.action.trim().to_owned(),
        filter.entity_type.trim().to_owned(),
        filter.actor.trim().to_owned(),
        filter.branch_id.trim().to_owned(),
        filter.from.trim().to_owned(),
        filter.to.trim().to_owned(),
        filter.q.trim().to_owned(),
    ];
    (sql, binds)
}

async fn list_audit(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<AuditQuery>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let (sql, binds) = audit_sql(&filter);
    let rows = json_rows(&state.db, &sql, &binds).await?;
    let actions = json_rows(
        &state.db,
        "SELECT COALESCE(jsonb_agg(DISTINCT action), '[]'::jsonb)::text FROM audit_logs",
        &[],
    )
    .await?;
    let entities = json_rows(
        &state.db,
        "SELECT COALESCE(jsonb_agg(DISTINCT entity_type), '[]'::jsonb)::text FROM audit_logs",
        &[],
    )
    .await?;
    let _ = admin;
    Ok(Json(json!({ "rows": rows, "actions": actions, "entity_types": entities })))
}

// ---------------------------------------------------------------------------
// A.6 Records: leads, clients, proposals, payments, contracts
// ---------------------------------------------------------------------------

struct RecordKind {
    kind: &'static str,
    table: &'static str,
}

fn record_kind(kind: &str) -> Result<RecordKind, ApiError> {
    let (kind, table) = match kind {
        "leads" => ("leads", "leads"),
        "clients" => ("clients", "clients"),
        "proposals" => ("proposals", "proposals"),
        "payments" => ("payments", "payments"),
        "contracts" => ("contracts", "contracts"),
        "invoices" => ("invoices", "invoices"),
        _ => return Err(not_found()),
    };
    Ok(RecordKind { kind, table })
}

/// One JSON object per record with branch and country names (A.16).
fn record_select(kind: &str) -> &'static str {
    match kind {
        "leads" => r#"SELECT jsonb_build_object(
              'id', l.id, 'ref', l.lead_no, 'name', trim(l.first_name || ' ' || l.last_name),
              'email', COALESCE(l.email::text, ''), 'status', l.status,
              'branch_id', l.branch_id, 'branch', b.name,
              'country_id', l.destination_country_id, 'country', COALESCE(co.name, ''),
              'owner_id', l.assigned_to, 'owner', COALESCE(trim(o.first_name || ' ' || o.last_name), 'Unassigned'),
              'source', COALESCE(src.name, ''),
              'created', to_char(l.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, l.branch_id, l.created_at,
            trim(l.first_name || ' ' || l.last_name || ' ' || COALESCE(l.email::text, '') || ' ' || l.lead_no) AS search
            FROM leads l
            JOIN branches b ON b.id = l.branch_id
            LEFT JOIN countries co ON co.id = l.destination_country_id
            LEFT JOIN staff_users o ON o.id = l.assigned_to
            LEFT JOIN lead_sources src ON src.id = l.source_id"#,
        "clients" => r#"SELECT jsonb_build_object(
              'id', c.id, 'ref', c.client_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'email', COALESCE(c.email::text, ''), 'status', c.status,
              'branch_id', c.branch_id, 'branch', b.name,
              'country_id', c.destination_country_id, 'country', COALESCE(co.name, ''),
              'owner_id', c.case_officer_id, 'owner', COALESCE(trim(o.first_name || ' ' || o.last_name), 'Unassigned'),
              'stage', COALESCE(s.name, ''),
              'created', to_char(c.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, c.branch_id, c.created_at,
            trim(c.first_name || ' ' || c.last_name || ' ' || COALESCE(c.email::text, '') || ' ' || c.client_no) AS search
            FROM clients c
            JOIN branches b ON b.id = c.branch_id
            LEFT JOIN countries co ON co.id = c.destination_country_id
            LEFT JOIN staff_users o ON o.id = c.case_officer_id
            LEFT JOIN stages s ON s.id = c.stage_id"#,
        "proposals" => r#"SELECT jsonb_build_object(
              'id', p.id, 'ref', p.proposal_no,
              'name', COALESCE(trim(c.first_name || ' ' || c.last_name), trim(l.first_name || ' ' || l.last_name), ''),
              'status', p.status, 'amount', p.total_minor / 100.0, 'currency', p.currency,
              'branch_id', p.branch_id, 'branch', b.name,
              'country_id', p.country_id, 'country', COALESCE(co.name, ''),
              'owner_id', p.owner_id, 'owner', COALESCE(trim(o.first_name || ' ' || o.last_name), ''),
              'created', to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, p.branch_id, p.created_at,
            p.proposal_no || ' ' || COALESCE(trim(c.first_name || ' ' || c.last_name), trim(l.first_name || ' ' || l.last_name), '') AS search
            FROM proposals p
            JOIN branches b ON b.id = p.branch_id
            LEFT JOIN clients c ON c.id = p.client_id
            LEFT JOIN leads l ON l.id = p.lead_id
            LEFT JOIN countries co ON co.id = p.country_id
            LEFT JOIN staff_users o ON o.id = p.owner_id"#,
        "payments" => r#"SELECT jsonb_build_object(
              'id', p.id, 'ref', p.payment_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'status', p.status, 'method', p.method, 'amount', p.amount_minor / 100.0, 'currency', p.currency,
              'branch_id', p.branch_id, 'branch', COALESCE(b.name, ''),
              'country_id', p.country_id, 'country', COALESCE(co.name, ''),
              'created', to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, p.branch_id, p.created_at,
            p.payment_no || ' ' || trim(c.first_name || ' ' || c.last_name) AS search
            FROM payments p
            JOIN clients c ON c.id = p.client_id
            LEFT JOIN branches b ON b.id = p.branch_id
            LEFT JOIN countries co ON co.id = p.country_id"#,
        "contracts" => r#"SELECT jsonb_build_object(
              'id', t.id, 'ref', t.contract_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'status', t.status, 'kind', t.kind,
              'branch_id', t.branch_id, 'branch', COALESCE(b.name, ''),
              'country_id', t.country_id, 'country', COALESCE(co.name, ''),
              'created', to_char(t.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, t.branch_id, t.created_at,
            t.contract_no || ' ' || trim(c.first_name || ' ' || c.last_name) AS search
            FROM contracts t
            JOIN clients c ON c.id = t.client_id
            LEFT JOIN branches b ON b.id = t.branch_id
            LEFT JOIN countries co ON co.id = t.country_id"#,
        _ => r#"SELECT jsonb_build_object(
              'id', i.id, 'ref', i.invoice_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'status', i.status, 'amount', i.total_minor / 100.0, 'currency', i.currency,
              'branch_id', i.branch_id, 'branch', COALESCE(b.name, ''),
              'country_id', i.country_id, 'country', COALESCE(co.name, ''),
              'created', to_char(i.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, i.branch_id, i.created_at,
            i.invoice_no || ' ' || trim(c.first_name || ' ' || c.last_name) AS search
            FROM invoices i
            JOIN clients c ON c.id = i.client_id
            LEFT JOIN branches b ON b.id = i.branch_id
            LEFT JOIN countries co ON co.id = i.country_id"#,
    }
}

#[derive(Deserialize, Default)]
struct RecordQuery {
    #[serde(default)]
    branch_id: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    status: String,
}

async fn records_json(db: &PgPool, kind: &str, filter: &RecordQuery) -> Result<Value, ApiError> {
    let sql = format!(
        "SELECT COALESCE(jsonb_agg(s.row ORDER BY s.created_at DESC), '[]'::jsonb)::text FROM ({}) s
         WHERE ($1 = '' OR s.branch_id::text = $1)
           AND ($2 = '' OR s.search ILIKE '%' || $2 || '%')
           AND ($3 = '' OR s.row->>'status' = $3)",
        record_select(kind)
    );
    json_rows(
        db,
        &sql,
        &[
            filter.branch_id.trim().to_owned(),
            filter.q.trim().to_owned(),
            filter.status.trim().to_owned(),
        ],
    )
    .await
}

async fn list_records(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(kind): Path<String>,
    Query(filter): Query<RecordQuery>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let kind = record_kind(&kind)?;
    let rows = records_json(&state.db, kind.kind, &filter).await?;
    audit(&state.db, &admin, "viewed", kind.table, None, json!({ "list": kind.kind })).await;
    Ok(Json(json!({ "kind": kind.kind, "rows": rows })))
}

async fn get_record(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let kind = record_kind(&kind)?;
    let id = uuid_or_invalid(&id, "Record")?;
    let sql = format!(
        "SELECT COALESCE((SELECT s.row FROM ({}) s WHERE s.row->>'id' = $1), 'null'::jsonb)::text",
        record_select(kind.kind)
    );
    let row = json_rows(&state.db, &sql, std::slice::from_ref(&id)).await?;
    if row.is_null() {
        return Err(not_found());
    }
    let detail_sql = format!("SELECT to_jsonb(t)::text FROM {} t WHERE t.id = $1::uuid", kind.table);
    let detail = json_rows(&state.db, &detail_sql, std::slice::from_ref(&id)).await?;
    audit(&state.db, &admin, "viewed", kind.table, Some(&id), json!({})).await;
    Ok(Json(json!({ "row": row, "detail": detail })))
}

fn allowed_statuses(kind: &str) -> &'static [&'static str] {
    match kind {
        "leads" => &["new", "contacted", "qualified", "converted", "lost"],
        "clients" => &["active", "on_hold", "completed", "closed"],
        "proposals" => &[
            "draft",
            "pending_approval",
            "approved",
            "sent",
            "viewed",
            "negotiation",
            "accepted",
            "rejected",
            "expired",
        ],
        "payments" => &["pending", "succeeded", "failed", "refunded", "partially_refunded"],
        "contracts" => &["draft", "sent", "signed", "active", "expired", "cancelled"],
        _ => &["draft", "issued", "partially_paid", "paid", "void"],
    }
}

async fn update_record(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let kind = record_kind(&kind)?;
    let id = uuid_or_invalid(&id, "Record")?;
    let status = text(&body, "status").filter(|s| !s.is_empty()).map(str::to_owned);
    if let Some(status) = &status {
        if !allowed_statuses(kind.kind).contains(&status.as_str()) {
            return Err(invalid("That status is not allowed for this record."));
        }
    }
    let branch = optional_id(&body, "branch_id")?;
    let country = optional_id(&body, "country_id")?;
    let owner = optional_id(&body, "owner_id")?;
    let country_column = if matches!(kind.kind, "leads" | "clients") {
        "destination_country_id"
    } else {
        "country_id"
    };
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    if let Some(status) = &status {
        let sql = format!("UPDATE {} SET status = $2 WHERE id = $1::uuid", kind.table);
        let done = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(&id)
            .bind(status)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_error("update status", e))?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
    }
    if let Some(branch) = &branch {
        if branch.is_none() && matches!(kind.kind, "leads" | "clients" | "proposals") {
            return Err(invalid("This record must keep a branch."));
        }
        let sql = format!("UPDATE {} SET branch_id = $2::uuid WHERE id = $1::uuid", kind.table);
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(&id)
            .bind(branch)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_error("update branch", e))?;
    }
    if let Some(country) = &country {
        let sql = format!(
            "UPDATE {} SET {country_column} = $2::uuid WHERE id = $1::uuid",
            kind.table
        );
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(&id)
            .bind(country)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_error("update country", e))?;
    }
    if let Some(owner) = &owner {
        match kind.kind {
            "leads" => {
                let previous: Option<String> =
                    sqlx::query_scalar("SELECT assigned_to::text FROM leads WHERE id = $1::uuid")
                        .bind(&id)
                        .fetch_optional(&mut *tx)
                        .await
                        .map_err(|e| db_error("lead owner", e))?
                        .flatten();
                sqlx::query("UPDATE leads SET assigned_to = $2::uuid WHERE id = $1::uuid")
                    .bind(&id)
                    .bind(owner)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| db_error("lead owner update", e))?;
                if let Some(to) = owner {
                    sqlx::query(
                        "INSERT INTO lead_assignments (lead_id, from_staff_id, to_staff_id, reason, assigned_by)
                         VALUES ($1::uuid, $2::uuid, $3::uuid, 'Reassigned by admin', $4::uuid)",
                    )
                    .bind(&id)
                    .bind(&previous)
                    .bind(to)
                    .bind(&admin.staff_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| db_error("lead assignment", e))?;
                }
            }
            "clients" => {
                sqlx::query("UPDATE clients SET case_officer_id = $2::uuid WHERE id = $1::uuid")
                    .bind(&id)
                    .bind(owner)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| db_error("client owner update", e))?;
            }
            "proposals" => {
                if let Some(to) = owner {
                    sqlx::query("UPDATE proposals SET owner_id = $2::uuid WHERE id = $1::uuid")
                        .bind(&id)
                        .bind(to)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| db_error("proposal owner update", e))?;
                }
            }
            _ => {}
        }
    }
    let exists: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM {} WHERE id = $1::uuid)",
        kind.table
    )))
    .bind(&id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db_error("record exists", e))?;
    if !exists {
        return Err(not_found());
    }
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "changed", kind.table, Some(&id), body.clone()).await;
    let sql = format!(
        "SELECT COALESCE((SELECT s.row FROM ({}) s WHERE s.row->>'id' = $1), 'null'::jsonb)::text",
        record_select(kind.kind)
    );
    Ok(Json(json_rows(&state.db, &sql, &[id]).await?))
}

async fn delete_record(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let kind = record_kind(&kind)?;
    let id = uuid_or_invalid(&id, "Record")?;
    if kind.kind == "leads" {
        let converted: Option<bool> = sqlx::query_scalar(
            "SELECT status = 'converted' OR converted_client_id IS NOT NULL FROM leads WHERE id = $1::uuid",
        )
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| db_error("lead converted", e))?;
        if converted == Some(true) {
            return Err(invalid("This lead is already a client and cannot be deleted."));
        }
    }
    audit(&state.db, &admin, "deleted", kind.table, Some(&id), json!({ "archived": true })).await;
    let sql = format!("DELETE FROM {} WHERE id = $1::uuid", kind.table);
    let done = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete record", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------------------
// A.6 Packages and services
// ---------------------------------------------------------------------------

async fn list_catalog(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let value = json_rows(
        &state.db,
        r#"SELECT jsonb_build_object(
            'packages', (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                'id', p.id, 'kind', 'package', 'code', p.code, 'name', p.name, 'description', COALESCE(p.description, ''),
                'price', p.price_minor / 100.0, 'currency', p.currency, 'is_active', p.is_active,
                'services', (SELECT COALESCE(jsonb_agg(s.name ORDER BY s.name), '[]'::jsonb) FROM package_services ps JOIN services s ON s.id = ps.service_id WHERE ps.package_id = p.id),
                'service_ids', (SELECT COALESCE(jsonb_agg(ps.service_id), '[]'::jsonb) FROM package_services ps WHERE ps.package_id = p.id)
              ) ORDER BY p.name), '[]'::jsonb) FROM packages p),
            'services', (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                'id', s.id, 'kind', 'service', 'code', s.code, 'name', s.name, 'description', COALESCE(s.description, ''),
                'price', COALESCE(s.default_price_minor, 0) / 100.0, 'currency', COALESCE(s.currency, 'PHP'), 'is_active', s.is_active
              ) ORDER BY s.name), '[]'::jsonb) FROM services s)
          )::text"#,
        &[],
    )
    .await?;
    Ok(Json(value))
}

fn price_minor(body: &Value) -> Option<i64> {
    number(body, "price").map(|p| (p * 100.0).round() as i64)
}

async fn set_package_services(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    package_id: &str,
    body: &Value,
) -> Result<(), ApiError> {
    let Some(ids) = body.get("service_ids").and_then(Value::as_array) else {
        return Ok(());
    };
    sqlx::query("DELETE FROM package_services WHERE package_id = $1::uuid")
        .bind(package_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_error("clear package services", e))?;
    for id in ids {
        let id = uuid_or_invalid(id.as_str().unwrap_or(""), "Service")?;
        sqlx::query(
            "INSERT INTO package_services (package_id, service_id) VALUES ($1::uuid, $2::uuid) ON CONFLICT DO NOTHING",
        )
        .bind(package_id)
        .bind(&id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_error("package service", e))?;
    }
    Ok(())
}

async fn create_catalog(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let kind = text_or(&body, "kind", "package");
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter a name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() { slug(name) } else { slug(given) }
    };
    let currency = text_or(&body, "currency", "PHP").to_uppercase();
    if !currency_ok(&currency) {
        return Err(invalid("Currency must be a 3-letter code."));
    }
    let price = price_minor(&body).unwrap_or(0);
    if price < 0 {
        return Err(invalid("Price cannot be negative."));
    }
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let id: String = if kind == "service" {
        sqlx::query_scalar(
            "INSERT INTO services (code, name, description, default_price_minor, currency) VALUES ($1, $2, NULLIF($3, ''), $4, $5) RETURNING id::text",
        )
        .bind(&code)
        .bind(name)
        .bind(text_or(&body, "description", ""))
        .bind(price)
        .bind(&currency)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_error("create service", e))?
    } else {
        let id: String = sqlx::query_scalar(
            "INSERT INTO packages (code, name, description, price_minor, currency) VALUES ($1, $2, NULLIF($3, ''), $4, $5) RETURNING id::text",
        )
        .bind(&code)
        .bind(name)
        .bind(text_or(&body, "description", ""))
        .bind(price)
        .bind(&currency)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_error("create package", e))?;
        set_package_services(&mut tx, &id, &body).await?;
        id
    };
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "created", kind, Some(&id), json!({ "name": name })).await;
    Ok(Json(json!({ "id": id })))
}

async fn update_catalog(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Item")?;
    let currency = text(&body, "currency").map(str::to_uppercase);
    if let Some(c) = &currency {
        if !currency_ok(c) {
            return Err(invalid("Currency must be a 3-letter code."));
        }
    }
    let price = price_minor(&body);
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let done = if kind == "service" {
        sqlx::query(
            "UPDATE services SET name = COALESCE(NULLIF($2, ''), name),
                description = CASE WHEN $3::text IS NULL THEN description ELSE NULLIF($3, '') END,
                default_price_minor = COALESCE($4, default_price_minor),
                currency = COALESCE($5, currency),
                is_active = COALESCE($6, is_active)
             WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(text_or(&body, "name", ""))
        .bind(body.get("description").and_then(Value::as_str))
        .bind(price)
        .bind(&currency)
        .bind(boolean(&body, "is_active"))
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("update service", e))?
    } else if kind == "package" {
        let done = sqlx::query(
            "UPDATE packages SET name = COALESCE(NULLIF($2, ''), name),
                description = CASE WHEN $3::text IS NULL THEN description ELSE NULLIF($3, '') END,
                price_minor = COALESCE($4, price_minor),
                currency = COALESCE($5, currency),
                is_active = COALESCE($6, is_active)
             WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(text_or(&body, "name", ""))
        .bind(body.get("description").and_then(Value::as_str))
        .bind(price)
        .bind(&currency)
        .bind(boolean(&body, "is_active"))
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("update package", e))?;
        set_package_services(&mut tx, &id, &body).await?;
        done
    } else {
        return Err(not_found());
    };
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "changed", &kind, Some(&id), body.clone()).await;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_catalog(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Item")?;
    let table = match kind.as_str() {
        "service" => "services",
        "package" => "packages",
        _ => return Err(not_found()),
    };
    audit(&state.db, &admin, "deleted", table, Some(&id), json!({ "archived": true })).await;
    let done = sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table} WHERE id = $1::uuid")))
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete catalog", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------------------
// A.7 Masterlists
// ---------------------------------------------------------------------------

struct MasterList {
    list: &'static str,
    table: &'static str,
}

fn master_list(list: &str) -> Result<MasterList, ApiError> {
    let (list, table) = match list {
        "document_types" => ("document_types", "document_types"),
        "stages" => ("stages", "stages"),
        "programs" => ("programs", "programs"),
        "schools" => ("schools", "schools"),
        "lead_sources" => ("lead_sources", "lead_sources"),
        "countries" => ("countries", "countries"),
        _ => return Err(not_found()),
    };
    Ok(MasterList { list, table })
}

fn master_select(list: &str) -> &'static str {
    match list {
        "document_types" => "SELECT jsonb_build_object('id', t.id, 'code', t.code, 'name', t.name, 'requires_expiry', t.requires_expiry, 'is_sensitive', t.is_sensitive, 'is_active', t.is_active) AS row, t.name AS sort FROM document_types t",
        "stages" => "SELECT jsonb_build_object('id', t.id, 'code', t.code, 'name', t.name, 'scope', t.scope, 'sort_order', t.sort_order, 'department', COALESCE(d.name, ''), 'department_id', t.department_id, 'is_active', t.is_active) AS row, t.scope || lpad(t.sort_order::text, 6, '0') AS sort FROM stages t LEFT JOIN departments d ON d.id = t.department_id",
        "programs" => "SELECT jsonb_build_object('id', t.id, 'name', t.name, 'school_id', t.school_id, 'school', s.name, 'level', COALESCE(t.level, ''), 'duration_months', t.duration_months, 'tuition', t.tuition_minor / 100.0, 'currency', COALESCE(t.currency, ''), 'is_active', t.is_active) AS row, t.name AS sort FROM programs t JOIN schools s ON s.id = t.school_id",
        "schools" => "SELECT jsonb_build_object('id', t.id, 'name', t.name, 'country_id', t.country_id, 'country', COALESCE(c.name, ''), 'city', COALESCE(t.city, ''), 'website', COALESCE(t.website, ''), 'is_active', t.is_active) AS row, t.name AS sort FROM schools t LEFT JOIN countries c ON c.id = t.country_id",
        "lead_sources" => "SELECT jsonb_build_object('id', t.id, 'code', t.code, 'name', t.name, 'is_active', t.is_active) AS row, t.name AS sort FROM lead_sources t",
        _ => "SELECT jsonb_build_object('id', t.id, 'code', t.iso2, 'name', t.name, 'dial_code', COALESCE(t.dial_code, ''), 'is_destination', t.is_destination, 'is_active', t.is_active) AS row, t.name AS sort FROM countries t",
    }
}

async fn master_rows(db: &PgPool, list: &str) -> Result<Value, ApiError> {
    let sql = format!(
        "SELECT COALESCE(jsonb_agg(s.row ORDER BY s.sort), '[]'::jsonb)::text FROM ({}) s",
        master_select(list)
    );
    json_rows(db, &sql, &[]).await
}

async fn list_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(list): Path<String>,
) -> ApiResult {
    require_admin(&state, &headers)?;
    let list = master_list(&list)?;
    Ok(Json(json!({ "list": list.list, "rows": master_rows(&state.db, list.list).await? })))
}

async fn create_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(list): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let list = master_list(&list)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter a name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() { slug(name) } else { given.to_lowercase() }
    };
    let id: String = match list.list {
        "document_types" => sqlx::query_scalar(
            "INSERT INTO document_types (code, name, requires_expiry, is_sensitive) VALUES ($1, $2, $3, $4) RETURNING id::text",
        )
        .bind(&code)
        .bind(name)
        .bind(boolean(&body, "requires_expiry").unwrap_or(false))
        .bind(boolean(&body, "is_sensitive").unwrap_or(false))
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("create document type", e))?,
        "stages" => {
            let scope = text_or(&body, "scope", "client");
            if !matches!(scope, "lead" | "client") {
                return Err(invalid("Scope must be lead or client."));
            }
            let department = optional_id(&body, "department_id")?.flatten();
            sqlx::query_scalar(
                "INSERT INTO stages (scope, code, name, sort_order, department_id) VALUES ($1, $2, $3, COALESCE($4, 0), $5::uuid) RETURNING id::text",
            )
            .bind(scope)
            .bind(&code)
            .bind(name)
            .bind(integer(&body, "sort_order").map(|v| v as i32))
            .bind(department)
            .fetch_one(&state.db)
            .await
            .map_err(|e| db_error("create stage", e))?
        }
        "programs" => {
            let school = uuid_or_invalid(text_or(&body, "school_id", ""), "School")?;
            let currency = text(&body, "currency").filter(|c| !c.is_empty()).map(str::to_uppercase);
            if let Some(c) = &currency {
                if !currency_ok(c) {
                    return Err(invalid("Currency must be a 3-letter code."));
                }
            }
            sqlx::query_scalar(
                "INSERT INTO programs (school_id, name, level, duration_months, tuition_minor, currency) VALUES ($1::uuid, $2, NULLIF($3, ''), $4, $5, $6) RETURNING id::text",
            )
            .bind(&school)
            .bind(name)
            .bind(text_or(&body, "level", ""))
            .bind(integer(&body, "duration_months").map(|v| v as i32))
            .bind(price_minor_key(&body, "tuition"))
            .bind(currency)
            .fetch_one(&state.db)
            .await
            .map_err(|e| db_error("create program", e))?
        }
        "schools" => {
            let country = optional_id(&body, "country_id")?.flatten();
            sqlx::query_scalar(
                "INSERT INTO schools (name, country_id, city, website) VALUES ($1, $2::uuid, NULLIF($3, ''), NULLIF($4, '')) RETURNING id::text",
            )
            .bind(name)
            .bind(country)
            .bind(text_or(&body, "city", ""))
            .bind(text_or(&body, "website", ""))
            .fetch_one(&state.db)
            .await
            .map_err(|e| db_error("create school", e))?
        }
        "lead_sources" => sqlx::query_scalar(
            "INSERT INTO lead_sources (code, name) VALUES ($1, $2) RETURNING id::text",
        )
        .bind(&code)
        .bind(name)
        .fetch_one(&state.db)
        .await
        .map_err(|e| db_error("create lead source", e))?,
        _ => {
            let iso2 = text_or(&body, "code", "").to_uppercase();
            if iso2.len() != 2 || !iso2.bytes().all(|b| b.is_ascii_uppercase()) {
                return Err(invalid("Enter the 2-letter country code."));
            }
            sqlx::query_scalar(
                "INSERT INTO countries (iso2, name, dial_code, is_destination) VALUES ($1, $2, NULLIF($3, ''), $4) RETURNING id::text",
            )
            .bind(&iso2)
            .bind(name)
            .bind(text_or(&body, "dial_code", ""))
            .bind(boolean(&body, "is_destination").unwrap_or(false))
            .fetch_one(&state.db)
            .await
            .map_err(|e| db_error("create country", e))?
        }
    };
    audit(&state.db, &admin, "created", list.table, Some(&id), json!({ "name": name })).await;
    Ok(Json(json!({ "id": id, "rows": master_rows(&state.db, list.list).await? })))
}

fn price_minor_key(body: &Value, key: &str) -> Option<i64> {
    number(body, key).map(|p| (p * 100.0).round() as i64)
}

async fn update_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((list, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let list = master_list(&list)?;
    let id = uuid_or_invalid(&id, "Row")?;
    let name = text_or(&body, "name", "");
    let active = boolean(&body, "is_active");
    let done = match list.list {
        "document_types" => sqlx::query(
            "UPDATE document_types SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                requires_expiry = COALESCE($4, requires_expiry), is_sensitive = COALESCE($5, is_sensitive) WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(name)
        .bind(active)
        .bind(boolean(&body, "requires_expiry"))
        .bind(boolean(&body, "is_sensitive"))
        .execute(&state.db)
        .await,
        "stages" => {
            let department = optional_id(&body, "department_id")?;
            sqlx::query(
                "UPDATE stages SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                    sort_order = COALESCE($4, sort_order),
                    department_id = CASE WHEN $5 THEN $6::uuid ELSE department_id END
                 WHERE id = $1::uuid",
            )
            .bind(&id)
            .bind(name)
            .bind(active)
            .bind(integer(&body, "sort_order").map(|v| v as i32))
            .bind(department.is_some())
            .bind(department.flatten())
            .execute(&state.db)
            .await
        }
        "programs" => {
            let school = optional_id(&body, "school_id")?.flatten();
            let currency = text(&body, "currency").filter(|c| !c.is_empty()).map(str::to_uppercase);
            if let Some(c) = &currency {
                if !currency_ok(c) {
                    return Err(invalid("Currency must be a 3-letter code."));
                }
            }
            sqlx::query(
                "UPDATE programs SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                    school_id = COALESCE($4::uuid, school_id),
                    level = CASE WHEN $5::text IS NULL THEN level ELSE NULLIF($5, '') END,
                    duration_months = COALESCE($6, duration_months),
                    tuition_minor = COALESCE($7, tuition_minor),
                    currency = COALESCE($8, currency)
                 WHERE id = $1::uuid",
            )
            .bind(&id)
            .bind(name)
            .bind(active)
            .bind(school)
            .bind(body.get("level").and_then(Value::as_str))
            .bind(integer(&body, "duration_months").map(|v| v as i32))
            .bind(price_minor_key(&body, "tuition"))
            .bind(currency)
            .execute(&state.db)
            .await
        }
        "schools" => {
            let country = optional_id(&body, "country_id")?;
            sqlx::query(
                "UPDATE schools SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                    country_id = CASE WHEN $4 THEN $5::uuid ELSE country_id END,
                    city = CASE WHEN $6::text IS NULL THEN city ELSE NULLIF($6, '') END,
                    website = CASE WHEN $7::text IS NULL THEN website ELSE NULLIF($7, '') END
                 WHERE id = $1::uuid",
            )
            .bind(&id)
            .bind(name)
            .bind(active)
            .bind(country.is_some())
            .bind(country.flatten())
            .bind(body.get("city").and_then(Value::as_str))
            .bind(body.get("website").and_then(Value::as_str))
            .execute(&state.db)
            .await
        }
        "lead_sources" => sqlx::query(
            "UPDATE lead_sources SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active) WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(name)
        .bind(active)
        .execute(&state.db)
        .await,
        _ => sqlx::query(
            "UPDATE countries SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                is_destination = COALESCE($4, is_destination),
                dial_code = CASE WHEN $5::text IS NULL THEN dial_code ELSE NULLIF($5, '') END
             WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(name)
        .bind(active)
        .bind(boolean(&body, "is_destination"))
        .bind(body.get("dial_code").and_then(Value::as_str))
        .execute(&state.db)
        .await,
    }
    .map_err(|e| db_error("update masterlist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", list.table, Some(&id), body.clone()).await;
    Ok(Json(json!({ "rows": master_rows(&state.db, list.list).await? })))
}

async fn delete_master(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path((list, id)): Path<(String, String)>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let list = master_list(&list)?;
    let id = uuid_or_invalid(&id, "Row")?;
    audit(&state.db, &admin, "deleted", list.table, Some(&id), json!({ "archived": true })).await;
    let done = sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {} WHERE id = $1::uuid", list.table)))
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete masterlist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(Json(json!({ "rows": master_rows(&state.db, list.list).await? })))
}

// ---------------------------------------------------------------------------
// A.8 Institutions
// ---------------------------------------------------------------------------

const INSTITUTION_JSON: &str = r#"jsonb_build_object(
    'id', s.id, 'name', s.name, 'country_id', s.country_id, 'country', COALESCE(c.name, ''),
    'city', COALESCE(s.city, ''), 'website', COALESCE(s.website, ''), 'is_active', s.is_active,
    'commission_rate', s.commission_rate::float8, 'commission_note', COALESCE(s.commission_note, ''),
    'entry_requirements', COALESCE(s.entry_requirements, ''),
    'application_fee', s.application_fee_minor / 100.0, 'fee_currency', COALESCE(s.fee_currency, ''),
    'program_count', (SELECT COUNT(*) FROM programs p WHERE p.school_id = s.id)
)"#;

async fn list_institutions(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let sql = format!(
        "SELECT COALESCE(jsonb_agg({INSTITUTION_JSON} ORDER BY s.name), '[]'::jsonb)::text FROM schools s LEFT JOIN countries c ON c.id = s.country_id"
    );
    Ok(Json(json!({ "institutions": json_rows(&state.db, &sql, &[]).await? })))
}

async fn institution_detail(db: &PgPool, id: &str) -> Result<Value, ApiError> {
    let sql = format!(
        r#"SELECT COALESCE((SELECT {INSTITUTION_JSON} || jsonb_build_object('programs', COALESCE((
              SELECT jsonb_agg(jsonb_build_object(
                'id', p.id, 'name', p.name, 'level', COALESCE(p.level, ''), 'duration_months', p.duration_months,
                'tuition', p.tuition_minor / 100.0, 'currency', COALESCE(p.currency, ''), 'is_active', p.is_active,
                'intakes', COALESCE((SELECT jsonb_agg(jsonb_build_object('id', i.id, 'name', i.name,
                     'starts_on', COALESCE(i.starts_on::text, ''), 'closes_on', COALESCE(i.closes_on::text, '')) ORDER BY i.starts_on NULLS LAST, i.name)
                   FROM program_intakes i WHERE i.program_id = p.id), '[]'::jsonb)
              ) ORDER BY p.name) FROM programs p WHERE p.school_id = s.id), '[]'::jsonb))
            FROM schools s LEFT JOIN countries c ON c.id = s.country_id WHERE s.id = $1::uuid), 'null'::jsonb)::text"#
    );
    let value = json_rows(db, &sql, &[id.to_owned()]).await?;
    if value.is_null() {
        Err(not_found())
    } else {
        Ok(value)
    }
}

async fn get_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Institution")?;
    Ok(Json(institution_detail(&state.db, &id).await?))
}

fn commission(body: &Value) -> Result<Option<f64>, ApiError> {
    match number(body, "commission_rate") {
        Some(v) if !(0.0..=100.0).contains(&v) => Err(invalid("Commission rate must be between 0 and 100.")),
        other => Ok(other),
    }
}

async fn create_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the institution name."));
    }
    let country = optional_id(&body, "country_id")?.flatten();
    let rate = commission(&body)?;
    let currency = text(&body, "fee_currency").filter(|c| !c.is_empty()).map(str::to_uppercase);
    let id: String = sqlx::query_scalar(
        "INSERT INTO schools (name, country_id, city, website, commission_rate, commission_note, entry_requirements, application_fee_minor, fee_currency)
         VALUES ($1, $2::uuid, NULLIF($3, ''), NULLIF($4, ''), $5::float8, NULLIF($6, ''), NULLIF($7, ''), $8, $9) RETURNING id::text",
    )
    .bind(name)
    .bind(country)
    .bind(text_or(&body, "city", ""))
    .bind(text_or(&body, "website", ""))
    .bind(rate)
    .bind(text_or(&body, "commission_note", ""))
    .bind(text_or(&body, "entry_requirements", ""))
    .bind(price_minor_key(&body, "application_fee"))
    .bind(currency)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create institution", e))?;
    audit(&state.db, &admin, "created", "schools", Some(&id), json!({ "name": name })).await;
    Ok(Json(institution_detail(&state.db, &id).await?))
}

async fn update_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Institution")?;
    let country = optional_id(&body, "country_id")?;
    let rate = commission(&body)?;
    let currency = text(&body, "fee_currency").filter(|c| !c.is_empty()).map(str::to_uppercase);
    let done = sqlx::query(
        "UPDATE schools SET name = COALESCE(NULLIF($2, ''), name),
            country_id = CASE WHEN $3 THEN $4::uuid ELSE country_id END,
            city = CASE WHEN $5::text IS NULL THEN city ELSE NULLIF($5, '') END,
            website = CASE WHEN $6::text IS NULL THEN website ELSE NULLIF($6, '') END,
            commission_rate = CASE WHEN $7 THEN $8::float8 ELSE commission_rate END,
            commission_note = CASE WHEN $9::text IS NULL THEN commission_note ELSE NULLIF($9, '') END,
            entry_requirements = CASE WHEN $10::text IS NULL THEN entry_requirements ELSE NULLIF($10, '') END,
            application_fee_minor = COALESCE($11, application_fee_minor),
            fee_currency = COALESCE($12, fee_currency),
            is_active = COALESCE($13, is_active)
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "name", ""))
    .bind(country.is_some())
    .bind(country.flatten())
    .bind(body.get("city").and_then(Value::as_str))
    .bind(body.get("website").and_then(Value::as_str))
    .bind(body.get("commission_rate").is_some())
    .bind(rate)
    .bind(body.get("commission_note").and_then(Value::as_str))
    .bind(body.get("entry_requirements").and_then(Value::as_str))
    .bind(price_minor_key(&body, "application_fee"))
    .bind(currency)
    .bind(boolean(&body, "is_active"))
    .execute(&state.db)
    .await
    .map_err(|e| db_error("update institution", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "schools", Some(&id), body.clone()).await;
    Ok(Json(institution_detail(&state.db, &id).await?))
}

async fn delete_institution(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Institution")?;
    audit(&state.db, &admin, "deleted", "schools", Some(&id), json!({ "archived": true })).await;
    let done = sqlx::query("DELETE FROM schools WHERE id = $1::uuid")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete institution", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

async fn create_program(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> ApiResult {
    let id = uuid_or_invalid(&id, "Institution")?;
    if let Some(obj) = body.as_object_mut() {
        obj.insert("school_id".into(), Value::String(id.clone()));
    }
    let result = create_master(
        State(state.clone()),
        headers,
        Path("programs".to_owned()),
        Json(body),
    )
    .await?;
    Ok(Json(institution_detail(&state.db, &id).await.unwrap_or(result.0)))
}

async fn program_school(db: &PgPool, program_id: &str) -> Result<String, ApiError> {
    sqlx::query_scalar::<_, String>("SELECT school_id::text FROM programs WHERE id = $1::uuid")
        .bind(program_id)
        .fetch_optional(db)
        .await
        .map_err(|e| db_error("program school", e))?
        .ok_or_else(not_found)
}

async fn update_program(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let pid = uuid_or_invalid(&id, "Program")?;
    let school = program_school(&state.db, &pid).await?;
    let _ = update_master(
        State(state.clone()),
        headers,
        Path(("programs".to_owned(), pid)),
        Json(body),
    )
    .await?;
    Ok(Json(institution_detail(&state.db, &school).await?))
}

async fn delete_program(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let pid = uuid_or_invalid(&id, "Program")?;
    let school = program_school(&state.db, &pid).await?;
    let _ = delete_master(
        State(state.clone()),
        headers,
        Path(("programs".to_owned(), pid)),
    )
    .await?;
    Ok(Json(institution_detail(&state.db, &school).await?))
}

async fn create_intake(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let pid = uuid_or_invalid(&id, "Program")?;
    let school = program_school(&state.db, &pid).await?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the intake name, for example September 2027."));
    }
    let intake: String = sqlx::query_scalar(
        "INSERT INTO program_intakes (program_id, name, starts_on, closes_on)
         VALUES ($1::uuid, $2, NULLIF($3, '')::date, NULLIF($4, '')::date) RETURNING id::text",
    )
    .bind(&pid)
    .bind(name)
    .bind(text_or(&body, "starts_on", ""))
    .bind(text_or(&body, "closes_on", ""))
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create intake", e))?;
    audit(&state.db, &admin, "created", "program_intakes", Some(&intake), json!({ "name": name })).await;
    Ok(Json(institution_detail(&state.db, &school).await?))
}

async fn delete_intake(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Intake")?;
    let school: Option<String> = sqlx::query_scalar(
        "SELECT p.school_id::text FROM program_intakes i JOIN programs p ON p.id = i.program_id WHERE i.id = $1::uuid",
    )
    .bind(&id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| db_error("intake school", e))?;
    let Some(school) = school else {
        return Err(not_found());
    };
    sqlx::query("DELETE FROM program_intakes WHERE id = $1::uuid")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete intake", e))?;
    audit(&state.db, &admin, "deleted", "program_intakes", Some(&id), json!({})).await;
    Ok(Json(institution_detail(&state.db, &school).await?))
}

// ---------------------------------------------------------------------------
// A.9 Settings: checklists per country, application stages, visa checklists, fees, branding
// ---------------------------------------------------------------------------

async fn get_settings(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let branding = read_setting(&state.db, "branding").await?;
    let mfa = read_setting(&state.db, "mfa_policy").await?;
    let stages = master_rows(&state.db, "stages").await?;
    let checklists = checklist_rows(&state.db).await?;
    let fees = fee_rows(&state.db).await?;
    Ok(Json(json!({
        "branding": branding,
        "mfa_policy": mfa,
        "stages": stages,
        "checklists": checklists,
        "fees": fees
    })))
}

async fn put_branding(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let company = text_or(&body, "company_name", "");
    if company.is_empty() {
        return Err(invalid("Enter the company name."));
    }
    let color = text_or(&body, "primary_color", "#264dcd");
    if color.len() != 7 || !color.starts_with('#') || !color[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("Primary color must look like #264dcd."));
    }
    let value = json!({
        "company_name": company,
        "primary_color": color,
        "logo_url": text_or(&body, "logo_url", ""),
        "support_email": text_or(&body, "support_email", "")
    });
    write_setting(&state.db, &admin, "branding", &value).await?;
    audit(&state.db, &admin, "changed", "branding", None, value.clone()).await;
    Ok(Json(json!({ "branding": value })))
}

async fn checklist_rows(db: &PgPool) -> Result<Value, ApiError> {
    json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', k.id, 'country_id', k.country_id, 'country', c.name, 'kind', k.kind,
              'document_type_id', k.document_type_id, 'document_type', COALESCE(d.name, ''),
              'label', k.label, 'is_required', k.is_required, 'sort_order', k.sort_order
            ) ORDER BY c.name, k.kind, k.sort_order, k.label), '[]'::jsonb)::text
           FROM country_checklists k
           JOIN countries c ON c.id = k.country_id
           LEFT JOIN document_types d ON d.id = k.document_type_id"#,
        &[],
    )
    .await
}

async fn list_checklists(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    Ok(Json(json!({ "checklists": checklist_rows(&state.db).await? })))
}

async fn create_checklist(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let country = uuid_or_invalid(text_or(&body, "country_id", ""), "Country")?;
    let kind = text_or(&body, "kind", "document");
    if !matches!(kind, "document" | "visa") {
        return Err(invalid("Checklist kind must be document or visa."));
    }
    let label = text_or(&body, "label", "");
    if label.is_empty() {
        return Err(invalid("Enter the checklist item."));
    }
    let doc = optional_id(&body, "document_type_id")?.flatten();
    let id: String = sqlx::query_scalar(
        "INSERT INTO country_checklists (country_id, kind, document_type_id, label, is_required, sort_order)
         VALUES ($1::uuid, $2, $3::uuid, $4, $5, COALESCE($6, 0)) RETURNING id::text",
    )
    .bind(&country)
    .bind(kind)
    .bind(doc)
    .bind(label)
    .bind(boolean(&body, "is_required").unwrap_or(true))
    .bind(integer(&body, "sort_order").map(|v| v as i32))
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create checklist", e))?;
    audit(&state.db, &admin, "created", "country_checklists", Some(&id), json!({ "kind": kind, "label": label })).await;
    Ok(Json(json!({ "checklists": checklist_rows(&state.db).await? })))
}

async fn update_checklist(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Checklist item")?;
    let done = sqlx::query(
        "UPDATE country_checklists SET label = COALESCE(NULLIF($2, ''), label),
            is_required = COALESCE($3, is_required), sort_order = COALESCE($4, sort_order)
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "label", ""))
    .bind(boolean(&body, "is_required"))
    .bind(integer(&body, "sort_order").map(|v| v as i32))
    .execute(&state.db)
    .await
    .map_err(|e| db_error("update checklist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "country_checklists", Some(&id), body.clone()).await;
    Ok(Json(json!({ "checklists": checklist_rows(&state.db).await? })))
}

async fn delete_checklist(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Checklist item")?;
    let done = sqlx::query("DELETE FROM country_checklists WHERE id = $1::uuid")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete checklist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "deleted", "country_checklists", Some(&id), json!({})).await;
    Ok(Json(json!({ "checklists": checklist_rows(&state.db).await? })))
}

async fn fee_rows(db: &PgPool) -> Result<Value, ApiError> {
    json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', f.id, 'code', f.code, 'name', f.name, 'amount', f.amount_minor / 100.0, 'currency', f.currency,
              'country_id', f.country_id, 'country', COALESCE(c.name, ''),
              'branch_id', f.branch_id, 'branch', COALESCE(b.name, ''), 'is_active', f.is_active
            ) ORDER BY f.name), '[]'::jsonb)::text
           FROM fee_schedule f
           LEFT JOIN countries c ON c.id = f.country_id
           LEFT JOIN branches b ON b.id = f.branch_id"#,
        &[],
    )
    .await
}

async fn list_fees(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    Ok(Json(json!({ "fees": fee_rows(&state.db).await? })))
}

async fn create_fee(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the fee name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() { slug(name) } else { slug(given) }
    };
    let currency = text_or(&body, "currency", "PHP").to_uppercase();
    if !currency_ok(&currency) {
        return Err(invalid("Currency must be a 3-letter code."));
    }
    let country = optional_id(&body, "country_id")?.flatten();
    let branch = optional_id(&body, "branch_id")?.flatten();
    let id: String = sqlx::query_scalar(
        "INSERT INTO fee_schedule (code, name, amount_minor, currency, country_id, branch_id)
         VALUES ($1, $2, COALESCE($3, 0), $4, $5::uuid, $6::uuid) RETURNING id::text",
    )
    .bind(&code)
    .bind(name)
    .bind(price_minor_key(&body, "amount"))
    .bind(&currency)
    .bind(country)
    .bind(branch)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create fee", e))?;
    audit(&state.db, &admin, "created", "fee_schedule", Some(&id), json!({ "name": name })).await;
    Ok(Json(json!({ "fees": fee_rows(&state.db).await? })))
}

async fn update_fee(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Fee")?;
    let currency = text(&body, "currency").filter(|c| !c.is_empty()).map(str::to_uppercase);
    if let Some(c) = &currency {
        if !currency_ok(c) {
            return Err(invalid("Currency must be a 3-letter code."));
        }
    }
    let country = optional_id(&body, "country_id")?;
    let branch = optional_id(&body, "branch_id")?;
    let done = sqlx::query(
        "UPDATE fee_schedule SET name = COALESCE(NULLIF($2, ''), name),
            amount_minor = COALESCE($3, amount_minor), currency = COALESCE($4, currency),
            country_id = CASE WHEN $5 THEN $6::uuid ELSE country_id END,
            branch_id = CASE WHEN $7 THEN $8::uuid ELSE branch_id END,
            is_active = COALESCE($9, is_active)
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "name", ""))
    .bind(price_minor_key(&body, "amount"))
    .bind(currency)
    .bind(country.is_some())
    .bind(country.flatten())
    .bind(branch.is_some())
    .bind(branch.flatten())
    .bind(boolean(&body, "is_active"))
    .execute(&state.db)
    .await
    .map_err(|e| db_error("update fee", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "fee_schedule", Some(&id), body.clone()).await;
    Ok(Json(json!({ "fees": fee_rows(&state.db).await? })))
}

async fn delete_fee(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Fee")?;
    let done = sqlx::query("DELETE FROM fee_schedule WHERE id = $1::uuid")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("delete fee", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "deleted", "fee_schedule", Some(&id), json!({})).await;
    Ok(Json(json!({ "fees": fee_rows(&state.db).await? })))
}

// ---------------------------------------------------------------------------
// A.12 Reports and A.13 branches
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct ReportQuery {
    #[serde(default)]
    branch_id: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
}

async fn reports_json(db: &PgPool, filter: &ReportQuery) -> Result<Value, ApiError> {
    let binds = [
        filter.branch_id.trim().to_owned(),
        filter.from.trim().to_owned(),
        filter.to.trim().to_owned(),
    ];
    let lead_sources = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object('source', source, 'leads', leads, 'converted', converted,
                 'conversion_rate', CASE WHEN leads = 0 THEN 0 ELSE round(converted * 100.0 / leads, 1) END) ORDER BY leads DESC), '[]'::jsonb)::text
           FROM (
             SELECT COALESCE(src.name, 'Unknown') AS source, COUNT(*) AS leads,
                    COUNT(*) FILTER (WHERE l.status = 'converted') AS converted
             FROM leads l LEFT JOIN lead_sources src ON src.id = l.source_id
             WHERE ($1 = '' OR l.branch_id::text = $1)
               AND ($2 = '' OR l.created_at >= ($2::date)::timestamp AT TIME ZONE 'Asia/Manila')
               AND ($3 = '' OR l.created_at < (($3::date + 1)::timestamp AT TIME ZONE 'Asia/Manila'))
             GROUP BY 1
           ) s"#,
        &binds,
    )
    .await?;
    let conversions = json_rows(
        db,
        r#"SELECT jsonb_build_object(
              'leads', COUNT(*),
              'contacted', COUNT(*) FILTER (WHERE l.status IN ('contacted', 'qualified', 'converted')),
              'qualified', COUNT(*) FILTER (WHERE l.status IN ('qualified', 'converted')),
              'converted', COUNT(*) FILTER (WHERE l.status = 'converted'),
              'lost', COUNT(*) FILTER (WHERE l.status = 'lost'),
              'clients', (SELECT COUNT(*) FROM clients c WHERE ($1 = '' OR c.branch_id::text = $1)),
              'completed_clients', (SELECT COUNT(*) FROM clients c WHERE c.status = 'completed' AND ($1 = '' OR c.branch_id::text = $1))
            )::text
           FROM leads l
           WHERE ($1 = '' OR l.branch_id::text = $1)
             AND ($2 = '' OR l.created_at >= ($2::date)::timestamp AT TIME ZONE 'Asia/Manila')
             AND ($3 = '' OR l.created_at < (($3::date + 1)::timestamp AT TIME ZONE 'Asia/Manila'))"#,
        &binds,
    )
    .await?;
    let revenue = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object('month', month, 'currency', currency, 'collected', collected, 'payments', payments) ORDER BY month, currency), '[]'::jsonb)::text
           FROM (
             SELECT to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM') AS month,
                    p.currency::text AS currency, SUM(p.amount_minor) / 100.0 AS collected, COUNT(*) AS payments
             FROM payments p
             WHERE p.status = 'succeeded'
               AND ($1 = '' OR p.branch_id::text = $1)
               AND ($2 = '' OR COALESCE(p.received_at, p.created_at) >= ($2::date)::timestamp AT TIME ZONE 'Asia/Manila')
               AND ($3 = '' OR COALESCE(p.received_at, p.created_at) < (($3::date + 1)::timestamp AT TIME ZONE 'Asia/Manila'))
             GROUP BY 1, 2
           ) s"#,
        &binds,
    )
    .await?;
    let commission = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object('institution', name, 'country', country, 'commission_rate', rate,
                 'applications', applications, 'enrolled', enrolled) ORDER BY applications DESC, name), '[]'::jsonb)::text
           FROM (
             SELECT s.name, COALESCE(c.name, '') AS country, s.commission_rate::float8 AS rate,
                    COUNT(a.id) AS applications,
                    COUNT(a.id) FILTER (WHERE a.status = 'enrolled') AS enrolled
             FROM schools s
             LEFT JOIN countries c ON c.id = s.country_id
             LEFT JOIN client_applications a ON a.school_id = s.id
             GROUP BY s.id, s.name, c.name, s.commission_rate
           ) s"#,
        &[],
    )
    .await?;
    let proposals = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object('status', status, 'count', n, 'currency', currency, 'value', value) ORDER BY n DESC), '[]'::jsonb)::text
           FROM (
             SELECT p.status, p.currency::text AS currency, COUNT(*) AS n, SUM(p.total_minor) / 100.0 AS value
             FROM proposals p
             WHERE ($1 = '' OR p.branch_id::text = $1)
               AND ($2 = '' OR p.created_at >= ($2::date)::timestamp AT TIME ZONE 'Asia/Manila')
               AND ($3 = '' OR p.created_at < (($3::date + 1)::timestamp AT TIME ZONE 'Asia/Manila'))
             GROUP BY 1, 2
           ) s"#,
        &binds,
    )
    .await?;
    let branches = branch_results(db).await?;
    Ok(json!({
        "lead_sources": lead_sources,
        "conversions": conversions,
        "revenue": revenue,
        "commission": commission,
        "proposals": proposals,
        "branches": branches
    }))
}

async fn branch_results(db: &PgPool) -> Result<Value, ApiError> {
    json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', b.id, 'code', b.code, 'name', b.name, 'country_code', b.country_code,
              'timezone', b.timezone, 'is_active', b.is_active,
              'staff', (SELECT COUNT(DISTINCT a.staff_id) FROM staff_assignments a WHERE a.branch_id = b.id),
              'leads', (SELECT COUNT(*) FROM leads l WHERE l.branch_id = b.id),
              'unassigned_leads', (SELECT COUNT(*) FROM leads l WHERE l.branch_id = b.id AND l.assigned_to IS NULL AND l.status <> 'converted'),
              'clients', (SELECT COUNT(*) FROM clients c WHERE c.branch_id = b.id),
              'active_clients', (SELECT COUNT(*) FROM clients c WHERE c.branch_id = b.id AND c.status IN ('active', 'on_hold')),
              'converted', (SELECT COUNT(*) FROM leads l WHERE l.branch_id = b.id AND l.status = 'converted'),
              'proposals_accepted', (SELECT COUNT(*) FROM proposals p WHERE p.branch_id = b.id AND p.status = 'accepted'),
              'collected', COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.branch_id = b.id AND p.status = 'succeeded'), 0) / 100.0
            ) ORDER BY b.name), '[]'::jsonb)::text
           FROM branches b"#,
        &[],
    )
    .await
}

async fn reports(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<ReportQuery>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let value = reports_json(&state.db, &filter).await?;
    audit(&state.db, &admin, "viewed", "reports", None, json!({})).await;
    Ok(Json(value))
}

async fn list_branches(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let branches = branch_results(&state.db).await?;
    let caseload = json_rows(
        &state.db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', u.id, 'name', trim(u.first_name || ' ' || u.last_name), 'branch', COALESCE(b.name, ''),
              'branch_id', b.id,
              'leads', (SELECT COUNT(*) FROM leads l WHERE l.assigned_to = u.id AND l.status <> 'converted'),
              'clients', (SELECT COUNT(*) FROM clients c WHERE c.case_officer_id = u.id AND c.status IN ('active', 'on_hold')),
              'converted', (SELECT COUNT(*) FROM leads l WHERE l.assigned_to = u.id AND l.status = 'converted')
            ) ORDER BY b.name, u.first_name), '[]'::jsonb)::text
           FROM staff_users u
           LEFT JOIN LATERAL (
             SELECT br.id, br.name FROM staff_assignments a JOIN branches br ON br.id = a.branch_id
             WHERE a.staff_id = u.id ORDER BY a.is_primary DESC LIMIT 1
           ) b ON TRUE
           WHERE u.status = 'active'"#,
        &[],
    )
    .await?;
    Ok(Json(json!({ "branches": branches, "caseload": caseload })))
}

async fn create_branch(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the branch name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() { slug(name) } else { slug(given) }
    };
    let country = text_or(&body, "country_code", "PH").to_uppercase();
    if country.len() != 2 {
        return Err(invalid("Country must be a 2-letter code."));
    }
    let id: String = sqlx::query_scalar(
        "INSERT INTO branches (code, name, country_code, timezone) VALUES ($1, $2, $3, COALESCE(NULLIF($4, ''), 'Asia/Manila')) RETURNING id::text",
    )
    .bind(&code)
    .bind(name)
    .bind(&country)
    .bind(text_or(&body, "timezone", ""))
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("create branch", e))?;
    audit(&state.db, &admin, "created", "branches", Some(&id), json!({ "name": name })).await;
    Ok(Json(json!({ "branches": branch_results(&state.db).await? })))
}

async fn update_branch(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Branch")?;
    let country = text(&body, "country_code").filter(|c| !c.is_empty()).map(str::to_uppercase);
    if let Some(c) = &country {
        if c.len() != 2 {
            return Err(invalid("Country must be a 2-letter code."));
        }
    }
    let done = sqlx::query(
        "UPDATE branches SET name = COALESCE(NULLIF($2, ''), name), country_code = COALESCE($3, country_code),
            timezone = COALESCE(NULLIF($4, ''), timezone), is_active = COALESCE($5, is_active)
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(text_or(&body, "name", ""))
    .bind(country)
    .bind(text_or(&body, "timezone", ""))
    .bind(boolean(&body, "is_active"))
    .execute(&state.db)
    .await
    .map_err(|e| db_error("update branch", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "branches", Some(&id), body.clone()).await;
    Ok(Json(json!({ "branches": branch_results(&state.db).await? })))
}

// ---------------------------------------------------------------------------
// A.14 Clients: bulk reassign
// ---------------------------------------------------------------------------

async fn list_clients(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(filter): Query<RecordQuery>,
) -> ApiResult {
    require_admin(&state, &headers)?;
    let rows = records_json(&state.db, "clients", &filter).await?;
    Ok(Json(json!({ "rows": rows })))
}

async fn bulk_reassign(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let ids = body
        .get("client_ids")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("Choose at least one client."))?;
    if ids.is_empty() {
        return Err(invalid("Choose at least one client."));
    }
    let mut client_ids = Vec::new();
    for id in ids {
        client_ids.push(uuid_or_invalid(id.as_str().unwrap_or(""), "Client")?);
    }
    let officer = uuid_or_invalid(text_or(&body, "staff_id", ""), "Case officer")?;
    let officer_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff_users WHERE id = $1::uuid AND status = 'active')",
    )
    .bind(&officer)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("officer check", e))?;
    if !officer_ok {
        return Err(invalid("Choose an active staff member."));
    }
    let reason = text_or(&body, "reason", "Bulk reassigned by admin").to_owned();
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let mut changed = 0u64;
    for id in &client_ids {
        let done = sqlx::query("UPDATE clients SET case_officer_id = $2::uuid WHERE id = $1::uuid")
            .bind(id)
            .bind(&officer)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_error("reassign client", e))?;
        if done.rows_affected() == 0 {
            continue;
        }
        changed += done.rows_affected();
        sqlx::query(
            "UPDATE client_assignments SET unassigned_at = now()
             WHERE client_id = $1::uuid AND assignment_role = 'case_officer' AND unassigned_at IS NULL",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("close assignment", e))?;
        sqlx::query(
            "INSERT INTO client_assignments (client_id, staff_id, department_id, assignment_role, assigned_by)
             SELECT $1::uuid, $2::uuid, d.id, 'case_officer', $3::uuid
             FROM departments d
             ORDER BY CASE WHEN d.code = 'sales' THEN 0 ELSE 1 END, d.name
             LIMIT 1",
        )
        .bind(id)
        .bind(&officer)
        .bind(&admin.staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("client assignment", e))?;
    }
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(
        &state.db,
        &admin,
        "changed",
        "clients",
        None,
        json!({ "bulk_reassign": true, "staff_id": officer, "clients": client_ids, "reason": reason, "changed": changed }),
    )
    .await;
    Ok(Json(json!({ "changed": changed })))
}

// ---------------------------------------------------------------------------
// A.15 Archive recovery
// ---------------------------------------------------------------------------

async fn list_archive(State(state): State<Arc<ApiState>>, headers: HeaderMap) -> ApiResult {
    require_admin(&state, &headers)?;
    let rows = json_rows(
        &state.db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', a.id, 'source_table', a.source_table, 'source_id', a.source_id,
              'label', COALESCE(
                  NULLIF(trim(COALESCE(a.payload->>'first_name', '') || ' ' || COALESCE(a.payload->>'last_name', '')), ''),
                  a.payload->>'name', a.payload->>'lead_no', a.payload->>'client_no', a.payload->>'proposal_no',
                  a.payload->>'contract_no', a.payload->>'invoice_no', a.payload->>'payment_no', a.payload->>'email',
                  a.payload->>'file_name', a.payload->>'code', a.source_id::text),
              'deleted_by', COALESCE(trim(u.first_name || ' ' || u.last_name), ''),
              'deleted_at', to_char(a.deleted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI')
            ) ORDER BY a.deleted_at DESC), '[]'::jsonb)::text
           FROM archive_records a
           LEFT JOIN staff_users u ON u.id = a.deleted_by"#,
        &[],
    )
    .await?;
    Ok(Json(json!({ "rows": rows })))
}

fn restorable(table: &str) -> bool {
    matches!(
        table,
        "staff_users"
            | "leads"
            | "lead_comments"
            | "lead_schedules"
            | "events"
            | "clients"
            | "client_applicants"
            | "client_notes"
            | "client_documents"
            | "proposal_templates"
            | "proposals"
            | "contracts"
            | "invoices"
            | "payments"
            | "conversations"
            | "messages"
            | "message_templates"
            | "tasks"
            | "calendar_events"
            | "schools"
            | "programs"
            | "services"
            | "packages"
            | "document_types"
            | "stages"
            | "lead_sources"
            | "partner_institutions"
    )
}

async fn restore_archive(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Archive record")?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT source_table, source_id::text FROM archive_records WHERE id = $1::uuid",
    )
    .bind(&id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| db_error("archive lookup", e))?;
    let Some((table, source_id)) = row else {
        return Err(not_found());
    };
    if !restorable(&table) {
        return Err(invalid("This kind of record cannot be restored."));
    }
    let exists: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1::uuid)"
    )))
    .bind(&source_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error("restore exists", e))?;
    if exists {
        return Err(err(
            StatusCode::CONFLICT,
            "already_exists",
            "This record is already in the system.",
        ));
    }
    let sql = format!(
        "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table}, (SELECT payload FROM archive_records WHERE id = $1::uuid))"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| {
            if let sqlx::Error::Database(db) = &e {
                if db.code().as_deref() == Some("23503") {
                    return err(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "missing_parent",
                        "A record this one belongs to is missing. Restore that record first.",
                    );
                }
            }
            db_error("restore", e)
        })?;
    sqlx::query("DELETE FROM archive_records WHERE id = $1::uuid")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| db_error("archive cleanup", e))?;
    audit(
        &state.db,
        &admin,
        "restored",
        &table,
        Some(&source_id),
        json!({ "archive_id": id }),
    )
    .await;
    Ok(Json(json!({ "ok": true, "source_table": table, "source_id": source_id })))
}

// ---------------------------------------------------------------------------
// A.11 and A.14 Exports: spreadsheet (CSV), Excel (.xlsx) and PDF
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct ExportQuery {
    #[serde(default)]
    dataset: String,
    #[serde(default)]
    format: String,
    #[serde(default)]
    branch_id: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
}

struct Sheet {
    title: String,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn cell(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(b)) => {
            if *b {
                "yes".into()
            } else {
                "no".into()
            }
        }
        Some(Value::Number(n)) => {
            if let Some(f) = n.as_f64() {
                if f.fract() != 0.0 {
                    format!("{f:.2}")
                } else {
                    format!("{}", f as i64)
                }
            } else {
                n.to_string()
            }
        }
        Some(other) => other.to_string(),
    }
}

fn sheet_from(title: &str, headers: &[(&str, &str)], rows: &Value) -> Sheet {
    let rows = rows
        .as_array()
        .map(|list| {
            list.iter()
                .map(|row| headers.iter().map(|(key, _)| cell(row, key)).collect())
                .collect()
        })
        .unwrap_or_default();
    Sheet {
        title: title.to_owned(),
        headers: headers.iter().map(|(_, label)| label.to_string()).collect(),
        rows,
    }
}

async fn dashboard_sheets(db: &PgPool, branch: &str) -> Result<Vec<Sheet>, ApiError> {
    let summary = json_rows(
        db,
        r#"SELECT jsonb_build_array(jsonb_build_object(
              'new_leads', (SELECT COUNT(*) FROM leads l WHERE l.created_at >= date_trunc('month', now() AT TIME ZONE 'Asia/Manila') AT TIME ZONE 'Asia/Manila' AND ($1 = '' OR l.branch_id::text = $1)),
              'active_applications', (SELECT COUNT(*) FROM clients c WHERE c.status IN ('active', 'on_hold') AND ($1 = '' OR c.branch_id::text = $1)),
              'visas_granted', (SELECT COUNT(*) FROM clients c LEFT JOIN stages s ON s.id = c.stage_id WHERE (s.code = 'visa' OR c.status = 'completed') AND ($1 = '' OR c.branch_id::text = $1)),
              'collected_month', COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.status = 'succeeded' AND COALESCE(p.received_at, p.created_at) >= date_trunc('month', now() AT TIME ZONE 'Asia/Manila') AT TIME ZONE 'Asia/Manila' AND ($1 = '' OR p.branch_id::text = $1)), 0) / 100.0
            ))::text"#,
        &[branch.to_owned()],
    )
    .await?;
    let funnel = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object('stage', stage, 'leads', n) ORDER BY ord), '[]'::jsonb)::text
           FROM (
             SELECT s.stage, s.ord, (SELECT COUNT(*) FROM leads l WHERE l.status = s.stage AND ($1 = '' OR l.branch_id::text = $1)) AS n
             FROM (VALUES ('new', 1), ('contacted', 2), ('qualified', 3), ('converted', 4), ('lost', 5)) AS s(stage, ord)
           ) f"#,
        &[branch.to_owned()],
    )
    .await?;
    let leaders = json_rows(
        db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object('officer', officer, 'converted', converted, 'clients', clients) ORDER BY converted DESC, clients DESC), '[]'::jsonb)::text
           FROM (
             SELECT trim(u.first_name || ' ' || u.last_name) AS officer,
                    (SELECT COUNT(*) FROM leads l WHERE l.assigned_to = u.id AND l.status = 'converted' AND ($1 = '' OR l.branch_id::text = $1)) AS converted,
                    (SELECT COUNT(*) FROM clients c WHERE c.case_officer_id = u.id AND ($1 = '' OR c.branch_id::text = $1)) AS clients
             FROM staff_users u WHERE u.status = 'active'
           ) s"#,
        &[branch.to_owned()],
    )
    .await?;
    Ok(vec![
        sheet_from(
            "Main dashboard",
            &[
                ("new_leads", "New leads this month"),
                ("active_applications", "Active applications"),
                ("visas_granted", "Visas granted"),
                ("collected_month", "Money collected this month"),
            ],
            &summary,
        ),
        sheet_from("Journey funnel", &[("stage", "Stage"), ("leads", "Leads")], &funnel),
        sheet_from(
            "Consultant leaderboard",
            &[("officer", "Consultant"), ("converted", "Converted leads"), ("clients", "Clients")],
            &leaders,
        ),
    ])
}

async fn export(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    let admin = require_admin(&state, &headers)?;
    let dataset = if query.dataset.trim().is_empty() {
        "dashboard"
    } else {
        query.dataset.trim()
    };
    let format = if query.format.trim().is_empty() {
        "csv"
    } else {
        query.format.trim()
    };
    let branch = query.branch_id.trim().to_owned();
    let sheets: Vec<Sheet> = match dataset {
        "dashboard" => dashboard_sheets(&state.db, &branch).await?,
        "clients" => {
            let rows = records_json(
                &state.db,
                "clients",
                &RecordQuery {
                    branch_id: branch.clone(),
                    ..Default::default()
                },
            )
            .await?;
            vec![sheet_from(
                "Clients",
                &[
                    ("ref", "Client no"),
                    ("name", "Name"),
                    ("email", "Email"),
                    ("status", "Status"),
                    ("stage", "Stage"),
                    ("owner", "Case officer"),
                    ("branch", "Branch"),
                    ("country", "Country"),
                    ("created", "Created"),
                ],
                &rows,
            )]
        }
        "reports" => {
            let report = reports_json(
                &state.db,
                &ReportQuery {
                    branch_id: branch.clone(),
                    from: query.from.clone(),
                    to: query.to.clone(),
                },
            )
            .await?;
            vec![
                sheet_from(
                    "Lead sources",
                    &[
                        ("source", "Source"),
                        ("leads", "Leads"),
                        ("converted", "Converted"),
                        ("conversion_rate", "Conversion %"),
                    ],
                    &report["lead_sources"],
                ),
                sheet_from(
                    "Conversions",
                    &[
                        ("leads", "Leads"),
                        ("contacted", "Contacted"),
                        ("qualified", "Qualified"),
                        ("converted", "Converted"),
                        ("lost", "Lost"),
                        ("clients", "Clients"),
                        ("completed_clients", "Completed clients"),
                    ],
                    &json!([report["conversions"].clone()]),
                ),
                sheet_from(
                    "Revenue",
                    &[
                        ("month", "Month"),
                        ("currency", "Currency"),
                        ("collected", "Collected"),
                        ("payments", "Payments"),
                    ],
                    &report["revenue"],
                ),
                sheet_from(
                    "Commission",
                    &[
                        ("institution", "Institution"),
                        ("country", "Country"),
                        ("commission_rate", "Commission %"),
                        ("applications", "Applications"),
                        ("enrolled", "Enrolled"),
                    ],
                    &report["commission"],
                ),
                sheet_from(
                    "Proposal performance",
                    &[
                        ("status", "Status"),
                        ("currency", "Currency"),
                        ("count", "Proposals"),
                        ("value", "Value"),
                    ],
                    &report["proposals"],
                ),
            ]
        }
        "branches" => {
            let rows = branch_results(&state.db).await?;
            vec![sheet_from(
                "Branches",
                &[
                    ("name", "Branch"),
                    ("country_code", "Country"),
                    ("staff", "Staff"),
                    ("leads", "Leads"),
                    ("unassigned_leads", "Unassigned leads"),
                    ("clients", "Clients"),
                    ("active_clients", "Active clients"),
                    ("converted", "Converted leads"),
                    ("proposals_accepted", "Accepted proposals"),
                    ("collected", "Collected"),
                ],
                &rows,
            )]
        }
        "audit" => {
            let (sql, binds) = audit_sql(&AuditQuery {
                limit: Some(5000),
                action: String::new(),
                entity_type: String::new(),
                actor: String::new(),
                branch_id: branch.clone(),
                from: query.from.clone(),
                to: query.to.clone(),
                q: String::new(),
            });
            let rows = json_rows(&state.db, &sql, &binds).await?;
            vec![sheet_from(
                "Audit log",
                &[
                    ("at", "When"),
                    ("actor", "Who"),
                    ("action", "Action"),
                    ("entity_type", "Record type"),
                    ("entity_id", "Record"),
                    ("branch", "Branch"),
                    ("ip", "IP"),
                ],
                &rows,
            )]
        }
        other => {
            let kind = record_kind(other)?;
            let rows = records_json(
                &state.db,
                kind.kind,
                &RecordQuery {
                    branch_id: branch.clone(),
                    ..Default::default()
                },
            )
            .await?;
            vec![sheet_from(
                kind.kind,
                &[
                    ("ref", "Reference"),
                    ("name", "Name"),
                    ("status", "Status"),
                    ("branch", "Branch"),
                    ("country", "Country"),
                    ("created", "Created"),
                ],
                &rows,
            )]
        }
    };

    let (bytes, content_type, extension) = match format {
        "csv" | "spreadsheet" => (csv_bytes(&sheets), "text/csv; charset=utf-8", "csv"),
        "xlsx" | "excel" => (
            xlsx_bytes(&sheets),
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "xlsx",
        ),
        "pdf" => (pdf_bytes(&sheets), "application/pdf", "pdf"),
        _ => return Err(invalid("Format must be csv, xlsx or pdf.")),
    };
    audit(
        &state.db,
        &admin,
        "exported",
        dataset,
        None,
        json!({ "format": format, "branch_id": branch }),
    )
    .await;
    let filename = format!("{dataset}-{}.{extension}", stamp());
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    if let Ok(value) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

fn stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn csv_bytes(sheets: &[Sheet]) -> Vec<u8> {
    let mut out = String::from("\u{feff}");
    for (index, sheet) in sheets.iter().enumerate() {
        if sheets.len() > 1 {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(&csv_escape(&sheet.title));
            out.push('\n');
        }
        out.push_str(
            &sheet
                .headers
                .iter()
                .map(|h| csv_escape(h))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
        for row in &sheet.rows {
            out.push_str(
                &row.iter()
                    .map(|c| csv_escape(c))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push('\n');
        }
    }
    out.into_bytes()
}

fn xml_escape(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn column_name(mut index: usize) -> String {
    let mut name = String::new();
    index += 1;
    while index > 0 {
        let rem = (index - 1) % 26;
        name.insert(0, (b'A' + rem as u8) as char);
        index = (index - 1) / 26;
    }
    name
}

fn sheet_xml(sheet: &Sheet) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    let mut write_row = |row_no: usize, values: &[String], bold: bool| {
        xml.push_str(&format!("<row r=\"{row_no}\">"));
        for (col, value) in values.iter().enumerate() {
            let reference = format!("{}{}", column_name(col), row_no);
            let style = if bold { " s=\"1\"" } else { "" };
            if !bold && !value.is_empty() && value.parse::<f64>().is_ok() {
                xml.push_str(&format!("<c r=\"{reference}\"{style}><v>{value}</v></c>"));
            } else {
                xml.push_str(&format!(
                    "<c r=\"{reference}\" t=\"inlineStr\"{style}><is><t xml:space=\"preserve\">{}</t></is></c>",
                    xml_escape(value)
                ));
            }
        }
        xml.push_str("</row>");
    };
    write_row(1, &sheet.headers, true);
    for (index, row) in sheet.rows.iter().enumerate() {
        write_row(index + 2, row, false);
    }
    xml.push_str("</sheetData></worksheet>");
    xml
}

fn sheet_name(title: &str, index: usize) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
        .take(28)
        .collect();
    if cleaned.is_empty() {
        format!("Sheet{}", index + 1)
    } else {
        cleaned
    }
}

fn xlsx_bytes(sheets: &[Sheet]) -> Vec<u8> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>",
    );
    let mut workbook = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>",
    );
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (index, sheet) in sheets.iter().enumerate() {
        let n = index + 1;
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
        workbook.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>",
            xml_escape(&sheet_name(&sheet.title, index))
        ));
        rels.push_str(&format!(
            "<Relationship Id=\"rId{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>"
        ));
        files.push((
            format!("xl/worksheets/sheet{n}.xml"),
            sheet_xml(sheet).into_bytes(),
        ));
    }
    let styles_id = sheets.len() + 1;
    rels.push_str(&format!(
        "<Relationship Id=\"rId{styles_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>"
    ));
    content_types.push_str("</Types>");
    workbook.push_str("</sheets></workbook>");
    rels.push_str("</Relationships>");
    files.push(("xl/styles.xml".into(), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs></styleSheet>".as_bytes().to_vec()));
    files.push(("xl/workbook.xml".into(), workbook.into_bytes()));
    files.push(("xl/_rels/workbook.xml.rels".into(), rels.into_bytes()));
    files.push(("[Content_Types].xml".into(), content_types.into_bytes()));
    files.push((
        "_rels/.rels".into(),
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>".as_bytes().to_vec(),
    ));
    zip_store(&files)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// Minimal ZIP writer (stored, no compression) for .xlsx files.
fn zip_store(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn pdf_escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Simple landscape A4 PDF tables in Helvetica.
fn pdf_bytes(sheets: &[Sheet]) -> Vec<u8> {
    let width = 842.0_f64;
    let height = 595.0_f64;
    let margin = 36.0_f64;
    let line = 16.0_f64;
    let mut pages: Vec<String> = Vec::new();
    for sheet in sheets {
        let cols = sheet.headers.len().max(1);
        let col_w = (width - margin * 2.0) / cols as f64;
        let max_chars = ((col_w / 5.2) as usize).max(4);
        let mut index = 0;
        loop {
            let mut content = String::new();
            content.push_str(&format!(
                "BT /F2 14 Tf {margin} {} Td ({}) Tj ET\n",
                height - margin - 6.0,
                pdf_escape(&sheet.title)
            ));
            let mut y = height - margin - 30.0;
            let draw = |content: &mut String, y: f64, values: &[String], bold: bool| {
                let font = if bold { "/F2" } else { "/F1" };
                for (col, value) in values.iter().enumerate() {
                    let text: String = value.chars().take(max_chars).collect();
                    content.push_str(&format!(
                        "BT {font} 9 Tf {} {} Td ({}) Tj ET\n",
                        margin + col as f64 * col_w,
                        y,
                        pdf_escape(&text)
                    ));
                }
                content.push_str(&format!(
                    "0.8 0.8 0.8 RG 0.5 w {margin} {} m {} {} l S\n",
                    y - 4.0,
                    width - margin,
                    y - 4.0
                ));
            };
            draw(&mut content, y, &sheet.headers, true);
            y -= line;
            let mut page_rows: Vec<&Vec<String>> = Vec::new();
            while index < sheet.rows.len() && y > margin {
                page_rows.push(&sheet.rows[index]);
                index += 1;
            }
            for row in &page_rows {
                draw(&mut content, y, row, false);
                y -= line;
            }
            if sheet.rows.is_empty() {
                content.push_str(&format!("BT /F1 9 Tf {margin} {y} Td (No records.) Tj ET\n"));
            }
            pages.push(content);
            if index >= sheet.rows.len() {
                break;
            }
        }
    }
    if pages.is_empty() {
        pages.push(String::new());
    }
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let page_count = pages.len();
    let kids: Vec<String> = (0..page_count).map(|i| format!("{} 0 R", 5 + i * 2)).collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            page_count
        )
        .into_bytes(),
    );
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec());
    for (i, content) in pages.iter().enumerate() {
        let content_id = 6 + i * 2;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content.as_bytes());
        stream.extend_from_slice(b"\nendstream");
        objects.push(stream);
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

// ---------------------------------------------------------------------------
// Staff access requests (from /auth/staff/request-access)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct AccessRequestQuery {
    #[serde(default)]
    status: Option<String>,
}

const ACCESS_REQUEST_JSON: &str = r#"jsonb_build_object(
    'id', r.id,
    'full_name', r.full_name,
    'email', r.email::text,
    'team', COALESCE(r.team, ''),
    'reason', COALESCE(r.reason, ''),
    'status', r.status,
    'created_at', to_char(r.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'),
    'reviewed_at', COALESCE(to_char(r.reviewed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), ''),
    'reviewed_by', COALESCE((SELECT trim(a.first_name || ' ' || a.last_name) FROM staff_users a WHERE a.id = r.reviewed_by), ''),
    'account_id', COALESCE(u.id::text, ''),
    'account_status', COALESCE(u.status, ''),
    'account_has_role', COALESCE((SELECT EXISTS (SELECT 1 FROM staff_assignments sa WHERE sa.staff_id = u.id)), FALSE),
    'first_name', COALESCE(r.first_name, ''),
    'middle_name', COALESCE(r.middle_name, ''),
    'last_name', COALESCE(r.last_name, ''),
    'phone', COALESCE(r.phone, ''),
    'role_id', COALESCE(r.role_id::text, ''),
    'department_id', COALESCE(r.department_id::text, ''),
    'branch_id', COALESCE(r.branch_id::text, ''),
    'account_created_at', COALESCE(to_char(r.account_created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), '')
)"#;

async fn list_access_requests(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<AccessRequestQuery>,
) -> ApiResult {
    require_admin(&state, &headers)?;
    let status = query.status.unwrap_or_default().trim().to_lowercase();
    if !status.is_empty() && !matches!(status.as_str(), "pending" | "approved" | "rejected") {
        return Err(invalid("Status must be pending, approved or rejected."));
    }
    let sql = format!(
        "SELECT COALESCE(jsonb_agg({ACCESS_REQUEST_JSON}
             ORDER BY CASE r.status WHEN 'pending' THEN 0 ELSE 1 END, r.created_at DESC), '[]'::jsonb)::text
           FROM staff_access_requests r
           LEFT JOIN staff_users u ON u.email = r.email
          WHERE ($1 = '' OR r.status = $1)"
    );
    let requests = json_rows(&state.db, &sql, &[status]).await?;
    let counts = json_rows(
        &state.db,
        "SELECT jsonb_build_object(
            'pending', COUNT(*) FILTER (WHERE status = 'pending'),
            'approved', COUNT(*) FILTER (WHERE status = 'approved'),
            'rejected', COUNT(*) FILTER (WHERE status = 'rejected')
         )::text FROM staff_access_requests",
        &[],
    )
    .await?;
    Ok(Json(json!({ "requests": requests, "counts": counts })))
}

/// Splits the name typed on the request form into first and last name.
fn split_name(full_name: &str) -> (String, String) {
    let parts: Vec<&str> = full_name.split_whitespace().collect();
    match parts.len() {
        0 => ("Staff".to_owned(), "-".to_owned()),
        1 => (parts[0].to_owned(), parts[0].to_owned()),
        _ => (parts[0].to_owned(), parts[1..].join(" ")),
    }
}

/// Emails the link to set a new password and builds the reply for the admin page.
async fn access_email_result(
    state: &ApiState,
    staff_id: &str,
    email: &str,
    first_name: &str,
    done: &str,
) -> Value {
    match super::staff_recovery::send_access_approved_reset(state, staff_id, email, first_name).await {
        Ok(()) => json!({
            "email_sent": true,
            "message": format!("{done} A link to set a new password was emailed to {email}. The link expires in 5 minutes."),
        }),
        Err(reason) => json!({
            "email_sent": false,
            "message": format!("{done} The email to {email} could not be sent: {reason}. Use \"Resend email\" to try again."),
        }),
    }
}

/// Staff details an administrator edits on an access request before approving.
#[derive(Default)]
struct AccessRequestDetails {
    first_name: String,
    middle_name: Option<String>,
    last_name: String,
    email: String,
    phone: Option<String>,
    team: Option<String>,
    reason: Option<String>,
    role_id: Option<String>,
    department_id: Option<String>,
    branch_id: Option<String>,
}

fn clip(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

fn looks_like_email(email: &str) -> bool {
    if email.len() > 254 || email.len() < 5 || email.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match email.split_once('@') {
        Some((user, domain)) => !user.is_empty() && !domain.contains('@') && domain.contains('.'),
        None => false,
    }
}

/// Reads the edited staff details. Fields missing from the body keep the value
/// already saved on the request, or the value the person submitted.
async fn read_access_request_details(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    body: &Value,
) -> Result<(AccessRequestDetails, String), ApiError> {
    use sqlx::Row;
    let row = sqlx::query(
        "SELECT full_name, email::text AS email, COALESCE(team, '') AS team, COALESCE(reason, '') AS reason,
                COALESCE(first_name, '') AS first_name, COALESCE(middle_name, '') AS middle_name,
                COALESCE(last_name, '') AS last_name, COALESCE(phone, '') AS phone,
                COALESCE(role_id::text, '') AS role_id, COALESCE(department_id::text, '') AS department_id,
                COALESCE(branch_id::text, '') AS branch_id, status
           FROM staff_access_requests WHERE id = $1::uuid FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_error("load access request", e))?;
    let Some(row) = row else {
        return Err(not_found());
    };
    let pick = |key: &str, saved: String| -> String {
        match body.get(key).and_then(Value::as_str) {
            Some(value) => value.trim().to_owned(),
            None => saved,
        }
    };
    let full_name: String = row.get("full_name");
    let (split_first, split_last) = split_name(&full_name);
    let saved_first: String = row.get("first_name");
    let saved_last: String = row.get("last_name");
    let first_default = if saved_first.is_empty() { split_first } else { saved_first };
    let last_default = if saved_last.is_empty() { split_last } else { saved_last };
    let uuid_field = |key: &str, saved: String| -> Result<Option<String>, ApiError> {
        let value = pick(key, saved);
        if value.is_empty() {
            Ok(None)
        } else {
            Ok(Some(uuid_or_invalid(&value, key)?))
        }
    };
    let details = AccessRequestDetails {
        first_name: clip(&pick("first_name", first_default), 100),
        middle_name: Some(clip(&pick("middle_name", row.get("middle_name")), 100)).filter(|v| !v.is_empty()),
        last_name: clip(&pick("last_name", last_default), 100),
        email: clip(&pick("email", row.get("email")), 254).to_lowercase(),
        phone: Some(clip(&pick("phone", row.get("phone")), 50)).filter(|v| !v.is_empty()),
        team: Some(clip(&pick("team", row.get("team")), 200)).filter(|v| !v.is_empty()),
        reason: Some(clip(&pick("reason", row.get("reason")), 2000)).filter(|v| !v.is_empty()),
        role_id: uuid_field("role_id", row.get("role_id"))?,
        department_id: uuid_field("department_id", row.get("department_id"))?,
        branch_id: uuid_field("branch_id", row.get("branch_id"))?,
    };
    Ok((details, row.get("status")))
}

async fn write_access_request_details(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    d: &AccessRequestDetails,
) -> Result<(), ApiError> {
    let full_name = format!("{} {}", d.first_name, d.last_name).trim().to_owned();
    sqlx::query(
        "UPDATE staff_access_requests SET
            first_name = NULLIF($2, ''), middle_name = $3, last_name = NULLIF($4, ''),
            email = CASE WHEN $5 = '' THEN email ELSE $5::citext END,
            phone = $6, team = $7, reason = $8,
            full_name = CASE WHEN $9 = '' THEN full_name ELSE $9 END,
            role_id = $10::uuid, department_id = $11::uuid, branch_id = $12::uuid,
            updated_at = now()
          WHERE id = $1::uuid",
    )
    .bind(id)
    .bind(&d.first_name)
    .bind(&d.middle_name)
    .bind(&d.last_name)
    .bind(&d.email)
    .bind(&d.phone)
    .bind(&d.team)
    .bind(&d.reason)
    .bind(&full_name)
    .bind(&d.role_id)
    .bind(&d.department_id)
    .bind(&d.branch_id)
    .execute(&mut **tx)
    .await
    .map_err(|e| {
        if e.as_database_error().is_some_and(|db| db.is_unique_violation()) {
            invalid("Another pending request already uses this email.")
        } else {
            db_error("save access request details", e)
        }
    })?;
    Ok(())
}

/// What is still missing before the request can be approved, for a new account.
fn missing_access_request_details(d: &AccessRequestDetails) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if d.first_name.is_empty() {
        missing.push("first name");
    }
    if d.last_name.is_empty() {
        missing.push("last name");
    }
    if !looks_like_email(&d.email) {
        missing.push("valid email");
    }
    if d.role_id.is_none() {
        missing.push("role");
    }
    if d.department_id.is_none() {
        missing.push("department");
    }
    if d.branch_id.is_none() {
        missing.push("branch");
    }
    missing
}

/// Saves the administrator's edits on a pending request without approving it.
async fn save_access_request_details(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let (details, status) = read_access_request_details(&mut tx, &id, &body).await?;
    if status != "pending" {
        return Err(err(
            StatusCode::CONFLICT,
            "already_reviewed",
            format!("This request was already {status}, so its details can no longer be edited."),
        ));
    }
    if !details.email.is_empty() && !looks_like_email(&details.email) {
        return Err(invalid("Enter a valid email."));
    }
    write_access_request_details(&mut tx, &id, &details).await?;
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "changed", "staff_access_request", Some(&id), json!({ "email": details.email })).await;
    Ok(Json(json!({ "status": "saved", "message": "Details saved. No email was sent." })))
}

async fn approve_access_request(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<Value>>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    let body = body.map(|Json(v)| v).unwrap_or(Value::Null);

    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let (details, status) = read_access_request_details(&mut tx, &id, &body).await?;
    let email = details.email.clone();

    if status == "approved" {
        // Clicking approve again on an approved request emails a fresh password link.
        tx.commit().await.map_err(|e| db_error("commit", e))?;
        return resend_approved_link(&state, &admin, &id, "This request was already approved.").await;
    }
    if status != "pending" {
        return Err(err(
            StatusCode::CONFLICT,
            "already_reviewed",
            format!("This request was already {status}."),
        ));
    }

    let existing: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM staff_users WHERE email = $1::citext",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| db_error("look up staff account", e))?;

    if existing.is_none() {
        // New hire: keep the edited details on the request. No staff account is
        // created here; it is created when the person sets their password.
        let missing = missing_access_request_details(&details);
        if !missing.is_empty() {
            return Err(invalid(&format!(
                "No email was sent. Fill in the {} before approving.",
                missing.join(", ")
            )));
        }
        let assignment_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM roles WHERE id = $1::uuid)
                AND EXISTS (SELECT 1 FROM departments WHERE id = $2::uuid)
                AND EXISTS (SELECT 1 FROM branches WHERE id = $3::uuid)",
        )
        .bind(details.role_id.as_deref().unwrap_or(""))
        .bind(details.department_id.as_deref().unwrap_or(""))
        .bind(details.branch_id.as_deref().unwrap_or(""))
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_error("check assignment", e))?;
        if !assignment_exists {
            return Err(invalid("The chosen role, department or branch does not exist."));
        }
        write_access_request_details(&mut tx, &id, &details).await?;
        sqlx::query(
            "UPDATE staff_access_requests
                SET status = 'approved', reviewed_by = $2::uuid, reviewed_at = now(), updated_at = now()
              WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(&admin.staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("approve access request", e))?;
        tx.commit().await.map_err(|e| db_error("commit", e))?;

        let mut reply = request_link_email_result(
            &state,
            &id,
            &email,
            &details.first_name,
            "Request approved. The staff account will be created when the person sets their password.",
        )
        .await;
        let email_sent = reply.get("email_sent").and_then(Value::as_bool).unwrap_or(false);
        audit(
            &state.db,
            &admin,
            "approved",
            "staff_access_request",
            Some(&id),
            json!({ "email": email, "account": "pending_password", "email_sent": email_sent }),
        )
        .await;
        if let Some(object) = reply.as_object_mut() {
            object.insert("status".into(), json!("approved"));
            object.insert("account".into(), json!("pending_password"));
        }
        return Ok(Json(reply));
    }

    // The email already belongs to a staff account: keep the earlier behavior of
    // enabling it and emailing that account a link to set a new password.
    let role_id = details.role_id.clone();
    let department_id = details.department_id.clone();
    let branch_id = details.branch_id.clone();
    let existing = sqlx::query(
        "SELECT id::text AS id, status,
                EXISTS (SELECT 1 FROM staff_assignments sa WHERE sa.staff_id = staff_users.id) AS has_role
           FROM staff_users WHERE email = $1::citext FOR UPDATE",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| db_error("look up staff account", e))?;
    let Some(row) = existing else {
        return Err(invalid("The staff account changed while approving. Try again."));
    };
    use sqlx::Row;
    let assignment_given = role_id.is_some() || department_id.is_some() || branch_id.is_some();
    let complete_assignment = match (&role_id, &department_id, &branch_id) {
        (Some(r), Some(d), Some(b)) => Some((r.clone(), d.clone(), b.clone())),
        _ if assignment_given => {
            return Err(invalid("Choose a role, a department and a branch."));
        }
        _ => None,
    };
    let staff_id: String = row.get("id");
    let account_status: String = row.get("status");
    let has_role: bool = row.get("has_role");
    if !has_role && complete_assignment.is_none() {
        return Err(invalid(
            "This account has no role yet. Choose the role, department and branch.",
        ));
    }
    let mut account_action = "existing";
    if account_status != "active" {
        sqlx::query(
            "UPDATE staff_users SET status = 'active', failed_login_count = 0, locked_until = NULL
              WHERE id = $1::uuid",
        )
        .bind(&staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_error("enable staff account", e))?;
        account_action = "enabled";
    }
    if !has_role {
        if let Some((role, department, branch)) = &complete_assignment {
            sqlx::query(
                "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, TRUE)",
            )
            .bind(&staff_id)
            .bind(department)
            .bind(role)
            .bind(branch)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_error("assign role", e))?;
        }
    }
    let first_name: String = sqlx::query_scalar("SELECT first_name FROM staff_users WHERE id = $1::uuid")
        .bind(&staff_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_error("read staff name", e))?;

    sqlx::query(
        "UPDATE staff_access_requests
            SET status = 'approved', reviewed_by = $2::uuid, reviewed_at = now(), updated_at = now()
          WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(&admin.staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error("approve access request", e))?;
    tx.commit().await.map_err(|e| db_error("commit", e))?;

    let done = match account_action {
        "enabled" => "Request approved and the existing staff account was enabled.",
        _ => "Request approved. The staff account already existed.",
    };
    let mut reply = access_email_result(&state, &staff_id, &email, &first_name, done).await;
    let email_sent = reply.get("email_sent").and_then(Value::as_bool).unwrap_or(false);
    audit(
        &state.db,
        &admin,
        "approved",
        "staff_access_request",
        Some(&id),
        json!({ "email": email, "staff_id": staff_id, "account": account_action, "email_sent": email_sent }),
    )
    .await;
    if let Some(object) = reply.as_object_mut() {
        object.insert("status".into(), json!("approved"));
        object.insert("staff_id".into(), json!(staff_id));
        object.insert("account".into(), json!(account_action));
    }
    Ok(Json(reply))
}

/// Emails the setup link for an approved request that has no staff account yet.
async fn request_link_email_result(
    state: &ApiState,
    request_id: &str,
    email: &str,
    first_name: &str,
    done: &str,
) -> Value {
    match super::staff_recovery::send_access_request_setup_link(state, request_id, email, first_name).await {
        Ok(()) => json!({
            "email_sent": true,
            "message": format!("{done} A link to create the password was emailed to {email}. The link expires in 5 minutes."),
        }),
        Err(reason) => json!({
            "email_sent": false,
            "message": format!("{done} The email to {email} could not be sent: {reason}. Use \"Email password link again\" to try again."),
        }),
    }
}

/// Sends a fresh password link for an approved request: to the staff account if
/// one exists for the email, otherwise to the approved request itself.
async fn resend_approved_link(
    state: &ApiState,
    admin: &Admin,
    id: &str,
    done: &str,
) -> ApiResult {
    use sqlx::Row;
    let row = sqlx::query(
        "SELECT r.status, r.email::text AS email, COALESCE(r.first_name, '') AS first_name, r.full_name,
                u.id::text AS staff_id, u.first_name AS staff_first_name, u.status AS account_status
           FROM staff_access_requests r
           LEFT JOIN staff_users u ON u.email = r.email
          WHERE r.id = $1::uuid",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| db_error("load access request", e))?;
    let Some(row) = row else {
        return Err(not_found());
    };
    let status: String = row.get("status");
    if status != "approved" {
        return Err(invalid("Only approved requests can get another email."));
    }
    let email: String = row.get("email");
    let staff_id: Option<String> = row.get("staff_id");
    let mut reply = match staff_id {
        Some(staff_id) => {
            let account_status: Option<String> = row.get("account_status");
            if account_status.as_deref() != Some("active") {
                return Err(invalid("The staff account is not active. Enable it on the Users page first."));
            }
            let first_name: String = row.get::<Option<String>, _>("staff_first_name").unwrap_or_default();
            access_email_result(state, &staff_id, &email, &first_name, done).await
        }
        None => {
            let mut first_name: String = row.get("first_name");
            if first_name.is_empty() {
                let full_name: String = row.get("full_name");
                first_name = split_name(&full_name).0;
            }
            request_link_email_result(state, id, &email, &first_name, done).await
        }
    };
    let email_sent = reply.get("email_sent").and_then(Value::as_bool).unwrap_or(false);
    audit(
        &state.db,
        admin,
        "resent",
        "staff_access_request",
        Some(id),
        json!({ "email": email, "email_sent": email_sent }),
    )
    .await;
    if let Some(object) = reply.as_object_mut() {
        object.insert("status".into(), json!("approved"));
    }
    Ok(Json(reply))
}

async fn resend_access_email(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    resend_approved_link(&state, &admin, &id, "Done.").await
}

async fn reject_access_request(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    let admin = require_admin(&state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    let updated = sqlx::query(
        "UPDATE staff_access_requests
            SET status = 'rejected', reviewed_by = $2::uuid, reviewed_at = now(), updated_at = now()
          WHERE id = $1::uuid AND status = 'pending'",
    )
    .bind(&id)
    .bind(&admin.staff_id)
    .execute(&state.db)
    .await
    .map_err(|e| db_error("reject access request", e))?;
    if updated.rows_affected() == 0 {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM staff_access_requests WHERE id = $1::uuid)")
            .bind(&id)
            .fetch_one(&state.db)
            .await
            .map_err(|e| db_error("load access request", e))?;
        return Err(if exists {
            err(StatusCode::CONFLICT, "already_reviewed", "This request was already reviewed.")
        } else {
            not_found()
        });
    }
    audit(&state.db, &admin, "rejected", "staff_access_request", Some(&id), json!({})).await;
    Ok(Json(json!({ "status": "rejected", "message": "Request rejected. No account was created and no email was sent." })))
}
