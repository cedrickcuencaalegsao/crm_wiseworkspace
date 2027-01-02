pub use crate::domain::admin_rules::*;
use crate::infrastructure::admin_queries::{ACCESS_REQUEST_JSON, INSTITUTION_JSON, USER_JSON, audit_sql, master_select, record_select};
use http::{HeaderMap, HeaderValue};
use runtime::ApiState;

// Admin API (features.md section 6, A.4 to A.16).
// Every route here is for administrators only: the access token must carry the admin role.

use serde_json::{json, Value};
use sqlx::PgPool;

pub fn db_error(context: &str, error: sqlx::Error) -> DomainApiError {
    if let sqlx::Error::Database(db) = &error {
        let code = db.code().map(|c| c.to_string()).unwrap_or_default();
        if code == "23505" {
            return err(
                409,
                "duplicate",
                "A record with the same unique value already exists.",
            );
        }
        if code == "23503" {
            return err(
                422,
                "in_use",
                "This record is linked to other records, so it cannot be removed. Deactivate it instead.",
            );
        }
        if code == "23514" || code == "22P02" || code == "22007" || code == "22008" {
            return err(422, "invalid_request", "One of the values is not allowed.");
        }
    }
    tracing::error!(%error, context, "admin query failed");
    err(500, "unexpected", "Something went wrong.")
}

/// Admin-only gate. The token must be valid and carry the admin role.
pub fn require_admin(state: &ApiState, headers: &HeaderMap) -> Result<Admin, DomainApiError> {
    let token = headers
        .get(http::header::AUTHORIZATION)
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
            403,
            "forbidden",
            "Only administrators can use this page.",
        ));
    }
    Ok(Admin {
        staff_id: identity.staff_id.to_string(),
        branch_id: identity.branch_id.map(|id| id.to_string()),
    })
}

/// Runs a query that returns one JSON text column.
pub async fn json_rows(db: &PgPool, sql: &str, binds: &[String]) -> Result<Value, DomainApiError> {
    let text = crate::infrastructure::admin_queries::json_rows_text(db, sql, binds).await
        .map_err(|e| db_error("admin json rows", e))?;
    serde_json::from_str(&text).map_err(|_| err(500, "unexpected", "Something went wrong."))
}

pub async fn audit(
    db: &PgPool,
    admin: &Admin,
    action: &str,
    entity_type: &str,
    entity_id: Option<&str>,
    meta: Value,
) {
    let entity_id = entity_id.filter(|id| is_uuid(id)).map(str::to_owned);
    let result = crate::infrastructure::admin_queries::admin_1(db, &admin.staff_id, action, entity_type, entity_id, &admin.branch_id, meta.to_string()).await;
    if let Err(error) = result {
        tracing::error!(%error, "admin audit insert failed");
    }
}

// ---------------------------------------------------------------------------
// Lookups
// ---------------------------------------------------------------------------

pub async fn lookups(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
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
    Ok(value)
}

// ---------------------------------------------------------------------------
// A.4 Users, roles and departments
// ---------------------------------------------------------------------------


pub async fn list_users(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    let sql = format!(
        "SELECT COALESCE(jsonb_agg({USER_JSON} ORDER BY u.first_name, u.last_name), '[]'::jsonb)::text FROM staff_users u"
    );
    Ok(json!({ "users": json_rows(&state.db, &sql, &[]).await? }))
}

pub async fn user_json(db: &PgPool, id: &str) -> Result<Value, DomainApiError> {
    let sql = format!("SELECT COALESCE((SELECT {USER_JSON} FROM staff_users u WHERE u.id = $1::uuid), 'null'::jsonb)::text");
    let value = json_rows(db, &sql, &[id.to_owned()]).await?;
    if value.is_null() {
        Err(not_found())
    } else {
        Ok(value)
    }
}

pub async fn get_user(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    user_json(&state.db, &id).await
}

pub async fn write_assignments(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    staff_id: &str,
    assignments: &[AssignmentInput],
) -> Result<(), DomainApiError> {
    crate::infrastructure::admin_queries::admin_2(&mut **tx, staff_id).await
        .map_err(|e| db_error("clear assignments", e))?;
    for (index, a) in assignments.iter().enumerate() {
        crate::infrastructure::admin_queries::admin_3(&mut **tx, staff_id, &a.department_id, &a.role_id, &a.branch_id, index == 0).await
        .map_err(|e| db_error("insert assignment", e))?;
    }
    Ok(())
}

pub async fn create_user(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
        return Err(invalid(
            "The temporary password must be at least 8 characters.",
        ));
    }
    let assignments = parse_assignments(&body)?
        .ok_or_else(|| invalid("Give the user at least one role, department and branch."))?;
    let hash = hash_password(password)?;
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let id: String = crate::infrastructure::admin_queries::admin_4(&mut *tx, &email, &hash, first_name, last_name, text_or(&body, "phone", "")).await
    .map_err(|e| db_error("create user", e))?;
    write_assignments(&mut tx, &id, &assignments).await?;
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "staff_user",
        Some(&id),
        json!({ "email": email }),
    )
    .await;
    user_json(&state.db, &id).await
}

pub async fn update_user(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
    if let Some(first_name) = text(&body, "first_name") {
        if first_name.is_empty() || first_name.chars().count() > 200 {
            return Err(invalid("Enter the first name (at most 200 characters)."));
        }
    }
    if let Some(last_name) = text(&body, "last_name") {
        if last_name.is_empty() || last_name.chars().count() > 200 {
            return Err(invalid("Enter the last name (at most 200 characters)."));
        }
    }
    if let Some(middle_name) = text(&body, "middle_name") {
        if middle_name.chars().count() > 100 {
            return Err(invalid("The middle name must be at most 100 characters."));
        }
    }
    if let Some(email) = text(&body, "email") {
        if !email.is_empty() && (!email.contains('@') || email.len() < 5 || email.len() > 320) {
            return Err(invalid("Enter a valid email."));
        }
    }
    if let Some(phone) = text(&body, "phone") {
        if phone.chars().count() > 40 {
            return Err(invalid("The phone number must be at most 40 characters."));
        }
    }
    if id == admin.staff_id {
        if let Some(list) = &assignments {
            let keeps_admin: Option<bool> = crate::infrastructure::admin_queries::admin_5(&state.db, list.iter().map(|a| a.role_id.clone()).collect::<Vec<_>>()).await
            .map_err(|e| db_error("role check", e))?;
            if keeps_admin != Some(true) {
                return Err(invalid(
                    "You cannot remove the admin role from your own account.",
                ));
            }
        }
    }
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let updated = crate::infrastructure::admin_queries::admin_6(&mut *tx, &id, text_or(&body, "first_name", ""), text_or(&body, "last_name", ""), text_or(&body, "email", "").to_lowercase(), body.get("phone").and_then(Value::as_str).map(str::trim), text_or(&body, "status", "")).await
    .map_err(|e| db_error("update user", e))?;
    if updated.rows_affected() == 0 {
        return Err(not_found());
    }
    if let Some(list) = &assignments {
        write_assignments(&mut tx, &id, list).await?;
    }
    if let Some(middle_name) = text(&body, "middle_name") {
        crate::infrastructure::admin_queries::update_staff_middle_name(&mut *tx, &id, middle_name)
            .await
            .map_err(|e| db_error("update middle name", e))?;
    }
    if boolean(&body, "unlock") == Some(true) {
        crate::infrastructure::admin_queries::unlock_staff_user(&mut *tx, &id)
            .await
            .map_err(|e| db_error("unlock user", e))?;
    }
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(&state.db, &admin, "changed", "staff_user", Some(&id), json!({ "fields": body.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() })).await;
    user_json(&state.db, &id).await
}

pub async fn reset_password(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    let password = body.get("password").and_then(Value::as_str).unwrap_or("");
    if password.len() < 8 {
        return Err(invalid("The password must be at least 8 characters."));
    }
    let hash = hash_password(password)?;
    let done = crate::infrastructure::admin_queries::admin_7(&state.db, &id, &hash).await
    .map_err(|e| db_error("reset password", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "staff_user",
        Some(&id),
        json!({ "password_reset": true }),
    )
    .await;
    Ok(json!({ "ok": true }))
}

pub async fn list_roles(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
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
    Ok(json!({ "roles": value }))
}

pub async fn create_role(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the role name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() {
            slug(name)
        } else {
            slug(given)
        }
    };
    let id: String = crate::infrastructure::admin_queries::admin_8(&state.db, &code, name, text_or(&body, "description", "")).await
    .map_err(|e| db_error("create role", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "role",
        Some(&id),
        json!({ "code": code }),
    )
    .await;
    Ok(json!({ "id": id }))
}

pub async fn update_role(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let done = crate::infrastructure::admin_queries::admin_9(&state.db, &id, text_or(&body, "name", ""), body.get("description").and_then(Value::as_str)).await
    .map_err(|e| db_error("update role", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(&state.db, &admin, "changed", "role", Some(&id), json!({})).await;
    Ok(json!({ "ok": true }))
}

pub async fn role_detail(db: &PgPool, id: &str) -> Result<Value, DomainApiError> {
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
pub async fn get_role(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    role_detail(&state.db, &id).await
}

/// Replaces the permissions granted to a role with the given permission ids.
pub async fn put_role_permissions(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
    let exists: bool =
        crate::infrastructure::admin_queries::admin_10(&state.db, &id).await
            .map_err(|e| db_error("check role", e))?;
    if !exists {
        return Err(not_found());
    }
    let known: i64 =
        crate::infrastructure::admin_queries::admin_11(&state.db, &ids).await
            .map_err(|e| db_error("check permissions", e))?;
    if known != ids.len() as i64 {
        return Err(invalid("One of the permissions does not exist."));
    }
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error("save role permissions", e))?;
    crate::infrastructure::admin_queries::admin_12(&mut *tx, &id, &ids).await
    .map_err(|e| db_error("save role permissions", e))?;
    crate::infrastructure::admin_queries::admin_13(&mut *tx, &id, &ids).await
    .map_err(|e| db_error("save role permissions", e))?;
    tx.commit()
        .await
        .map_err(|e| db_error("save role permissions", e))?;
    audit(
        &state.db,
        &admin,
        "changed",
        "role",
        Some(&id),
        json!({ "permissions": ids.len() }),
    )
    .await;
    role_detail(&state.db, &id).await
}

/// Gives a staff account this role in one department and branch.
pub async fn add_role_user(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let staff_id = uuid_or_invalid(text_or(&body, "staff_id", ""), "User")?;
    let department_id = uuid_or_invalid(text_or(&body, "department_id", ""), "Department")?;
    let branch_id = uuid_or_invalid(text_or(&body, "branch_id", ""), "Branch")?;
    let role_exists: bool =
        crate::infrastructure::admin_queries::admin_14(&state.db, &id).await
            .map_err(|e| db_error("check role", e))?;
    if !role_exists {
        return Err(not_found());
    }
    let staff_exists: bool =
        crate::infrastructure::admin_queries::admin_15(&state.db, &staff_id).await
            .map_err(|e| db_error("check user", e))?;
    if !staff_exists {
        return Err(invalid("Choose a user."));
    }
    let inserted = crate::infrastructure::admin_queries::admin_16(&state.db, &staff_id, &department_id, &id, &branch_id).await
    .map_err(|e| db_error("add role user", e))?;
    if inserted.rows_affected() == 0 {
        let duplicate: bool = crate::infrastructure::admin_queries::admin_17(&state.db, &staff_id, &department_id, &id, &branch_id).await
        .map_err(|e| db_error("check role user", e))?;
        if duplicate {
            return Err(invalid(
                "This user already has this role in that department and branch.",
            ));
        }
        return Err(invalid("Choose a department and a branch."));
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "role",
        Some(&id),
        json!({ "added_user": staff_id }),
    )
    .await;
    role_detail(&state.db, &id).await
}

/// Takes this role away from one assignment. A user keeps at least one role,
/// and the administrator role always keeps at least one active user.
pub async fn remove_role_user(
    state: &ApiState,
    headers: HeaderMap,
    (id, assignment_id): (String, String),
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Role")?;
    let assignment_id = uuid_or_invalid(&assignment_id, "Assignment")?;
    let row: Option<(String, bool, bool, i64)> = crate::infrastructure::admin_queries::admin_18(&state.db, &assignment_id, &id).await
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
        let others: i64 = crate::infrastructure::admin_queries::admin_19(&state.db, &id, &staff_id).await
        .map_err(|e| db_error("count administrators", e))?;
        if others == 0 {
            return Err(invalid(
                "At least one active user must keep the administrator role.",
            ));
        }
    }
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error("remove role user", e))?;
    crate::infrastructure::admin_queries::admin_20(&mut *tx, &assignment_id).await
        .map_err(|e| db_error("remove role user", e))?;
    if was_primary {
        crate::infrastructure::admin_queries::admin_21(&mut *tx, &staff_id).await
        .map_err(|e| db_error("move primary assignment", e))?;
    }
    tx.commit()
        .await
        .map_err(|e| db_error("remove role user", e))?;
    audit(
        &state.db,
        &admin,
        "changed",
        "role",
        Some(&id),
        json!({ "removed_user": staff_id }),
    )
    .await;
    role_detail(&state.db, &id).await
}

pub async fn list_departments(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    let value = json_rows(
        &state.db,
        r#"SELECT COALESCE(jsonb_agg(jsonb_build_object(
              'id', d.id, 'code', d.code, 'name', d.name, 'is_active', d.is_active,
              'users', (SELECT COUNT(DISTINCT a.staff_id) FROM staff_assignments a WHERE a.department_id = d.id)
            ) ORDER BY d.name), '[]'::jsonb)::text FROM departments d"#,
        &[],
    )
    .await?;
    Ok(json!({ "departments": value }))
}

pub async fn create_department(
    state: &ApiState,
    headers: HeaderMap,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the department name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() {
            slug(name)
        } else {
            slug(given)
        }
    };
    let id: String = crate::infrastructure::admin_queries::admin_22(&state.db, &code, name).await
    .map_err(|e| db_error("create department", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "department",
        Some(&id),
        json!({ "code": code }),
    )
    .await;
    Ok(json!({ "id": id }))
}

pub async fn update_department(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Department")?;
    let done = crate::infrastructure::admin_queries::admin_23(&state.db, &id, text_or(&body, "name", ""), boolean(&body, "is_active")).await
    .map_err(|e| db_error("update department", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "department",
        Some(&id),
        json!({}),
    )
    .await;
    Ok(json!({ "ok": true }))
}

// ---------------------------------------------------------------------------
// A.5 MFA policy and audit log viewer
// ---------------------------------------------------------------------------

pub async fn read_setting(db: &PgPool, key: &str) -> Result<Value, DomainApiError> {
    let text: Option<String> =
        crate::infrastructure::admin_queries::admin_24(db, key).await
            .map_err(|e| db_error("read setting", e))?;
    Ok(text
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null))
}

pub async fn write_setting(
    db: &PgPool,
    admin: &Admin,
    key: &str,
    value: &Value,
) -> Result<(), DomainApiError> {
    crate::infrastructure::admin_queries::admin_25(db, key, value.to_string(), &admin.staff_id).await
    .map_err(|e| db_error("write setting", e))?;
    Ok(())
}

pub async fn mfa_policy_json(db: &PgPool) -> Result<Value, DomainApiError> {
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
    let enabled = list
        .iter()
        .filter(|u| u["mfa_enabled"] == json!(true))
        .count();
    Ok(json!({
        "mode": mode,
        "users": users,
        "enabled_count": enabled,
        "total": list.len(),
        "challenge_available": false,
        "note": "Sign-in does not ask for a second factor yet. Accounts marked as MFA required cannot finish signing in until that step exists, so the policy is saved but not enforced at sign-in."
    }))
}

pub async fn get_mfa_policy(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    mfa_policy_json(&state.db).await
}

pub async fn put_mfa_policy(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let mode = text_or(&body, "mode", "");
    if !matches!(mode, "optional" | "required_admins" | "required_all") {
        return Err(invalid(
            "Mode must be optional, required_admins or required_all.",
        ));
    }
    write_setting(&state.db, &admin, "mfa_policy", &json!({ "mode": mode })).await?;
    audit(
        &state.db,
        &admin,
        "changed",
        "mfa_policy",
        None,
        json!({ "mode": mode }),
    )
    .await;
    mfa_policy_json(&state.db).await
}

pub async fn put_user_mfa(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "User")?;
    let enabled =
        boolean(&body, "enabled").ok_or_else(|| invalid("enabled must be true or false."))?;
    let done = crate::infrastructure::admin_queries::admin_26(&state.db, &id, enabled).await
        .map_err(|e| db_error("user mfa", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "staff_user",
        Some(&id),
        json!({ "mfa_enabled": enabled }),
    )
    .await;
    mfa_policy_json(&state.db).await
}

pub async fn list_audit(
    state: &ApiState,
    headers: HeaderMap,
    filter: AuditQuery,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
    Ok(json!({ "rows": rows, "actions": actions, "entity_types": entities }))
}

pub async fn records_json(
    db: &PgPool,
    kind: &str,
    filter: &RecordQuery,
) -> Result<Value, DomainApiError> {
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

pub async fn list_records(
    state: &ApiState,
    headers: HeaderMap,
    kind: String,
    filter: RecordQuery,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let kind = record_kind(&kind)?;
    let rows = records_json(&state.db, kind.kind, &filter).await?;
    audit(
        &state.db,
        &admin,
        "viewed",
        kind.table,
        None,
        json!({ "list": kind.kind }),
    )
    .await;
    Ok(json!({ "kind": kind.kind, "rows": rows }))
}

pub async fn get_record(
    state: &ApiState,
    headers: HeaderMap,
    (kind, id): (String, String),
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
    let detail_sql = format!(
        "SELECT to_jsonb(t)::text FROM {} t WHERE t.id = $1::uuid",
        kind.table
    );
    let detail = json_rows(&state.db, &detail_sql, std::slice::from_ref(&id)).await?;
    audit(
        &state.db,
        &admin,
        "viewed",
        kind.table,
        Some(&id),
        json!({}),
    )
    .await;
    Ok(json!({ "row": row, "detail": detail }))
}

pub async fn update_record(
    state: &ApiState,
    headers: HeaderMap,
    (kind, id): (String, String),
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let kind = record_kind(&kind)?;
    let id = uuid_or_invalid(&id, "Record")?;
    let status = text(&body, "status")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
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
        let done = crate::infrastructure::admin_queries::admin_27(&mut *tx, &sql, &id, status).await
            .map_err(|e| db_error("update status", e))?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
    }
    if let Some(branch) = &branch {
        if branch.is_none() && matches!(kind.kind, "leads" | "clients" | "proposals") {
            return Err(invalid("This record must keep a branch."));
        }
        let sql = format!(
            "UPDATE {} SET branch_id = $2::uuid WHERE id = $1::uuid",
            kind.table
        );
        crate::infrastructure::admin_queries::admin_28(&mut *tx, &sql, &id, branch).await
            .map_err(|e| db_error("update branch", e))?;
    }
    if let Some(country) = &country {
        let sql = format!(
            "UPDATE {} SET {country_column} = $2::uuid WHERE id = $1::uuid",
            kind.table
        );
        crate::infrastructure::admin_queries::admin_29(&mut *tx, &sql, &id, country).await
            .map_err(|e| db_error("update country", e))?;
    }
    if let Some(owner) = &owner {
        match kind.kind {
            "leads" => {
                let previous: Option<String> =
                    crate::infrastructure::admin_queries::admin_30(&mut *tx, &id).await
                        .map_err(|e| db_error("lead owner", e))?
                        .flatten();
                crate::infrastructure::admin_queries::admin_31(&mut *tx, &id, owner).await
                    .map_err(|e| db_error("lead owner update", e))?;
                if let Some(to) = owner {
                    crate::infrastructure::admin_queries::admin_32(&mut *tx, &id, &previous, to, &admin.staff_id).await
                    .map_err(|e| db_error("lead assignment", e))?;
                }
            }
            "clients" => {
                crate::infrastructure::admin_queries::admin_33(&mut *tx, &id, owner).await
                    .map_err(|e| db_error("client owner update", e))?;
            }
            "proposals" => {
                if let Some(to) = owner {
                    crate::infrastructure::admin_queries::admin_34(&mut *tx, &id, to).await
                        .map_err(|e| db_error("proposal owner update", e))?;
                }
            }
            _ => {}
        }
    }
    let exists: bool = crate::infrastructure::admin_queries::admin_35(&mut *tx, kind.table, &id).await
    .map_err(|e| db_error("record exists", e))?;
    if !exists {
        return Err(not_found());
    }
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(
        &state.db,
        &admin,
        "changed",
        kind.table,
        Some(&id),
        body.clone(),
    )
    .await;
    let sql = format!(
        "SELECT COALESCE((SELECT s.row FROM ({}) s WHERE s.row->>'id' = $1), 'null'::jsonb)::text",
        record_select(kind.kind)
    );
    json_rows(&state.db, &sql, &[id]).await
}

pub async fn delete_record(
    state: &ApiState,
    headers: HeaderMap,
    (kind, id): (String, String),
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let kind = record_kind(&kind)?;
    let id = uuid_or_invalid(&id, "Record")?;
    if kind.kind == "leads" {
        let converted: Option<bool> = crate::infrastructure::admin_queries::admin_36(&state.db, &id).await
        .map_err(|e| db_error("lead converted", e))?;
        if converted == Some(true) {
            return Err(invalid(
                "This lead is already a client and cannot be deleted.",
            ));
        }
    }
    audit(
        &state.db,
        &admin,
        "deleted",
        kind.table,
        Some(&id),
        json!({ "archived": true }),
    )
    .await;
    let sql = format!("DELETE FROM {} WHERE id = $1::uuid", kind.table);
    let done = crate::infrastructure::admin_queries::admin_37(&state.db, &sql, &id).await
        .map_err(|e| db_error("delete record", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(json!({ "ok": true }))
}

// ---------------------------------------------------------------------------
// A.6 Packages and services
// ---------------------------------------------------------------------------

pub async fn list_catalog(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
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
    Ok(value)
}

pub async fn set_package_services(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    package_id: &str,
    body: &Value,
) -> Result<(), DomainApiError> {
    let Some(ids) = body.get("service_ids").and_then(Value::as_array) else {
        return Ok(());
    };
    crate::infrastructure::admin_queries::admin_38(&mut **tx, package_id).await
        .map_err(|e| db_error("clear package services", e))?;
    for id in ids {
        let id = uuid_or_invalid(id.as_str().unwrap_or(""), "Service")?;
        crate::infrastructure::admin_queries::admin_39(&mut **tx, package_id, &id).await
        .map_err(|e| db_error("package service", e))?;
    }
    Ok(())
}

pub async fn create_catalog(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let kind = text_or(&body, "kind", "package");
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter a name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() {
            slug(name)
        } else {
            slug(given)
        }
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
        crate::infrastructure::admin_queries::admin_40(&mut *tx, &code, name, text_or(&body, "description", ""), price, &currency).await
        .map_err(|e| db_error("create service", e))?
    } else {
        let id: String = crate::infrastructure::admin_queries::admin_41(&mut *tx, &code, name, text_or(&body, "description", ""), price, &currency).await
        .map_err(|e| db_error("create package", e))?;
        set_package_services(&mut tx, &id, &body).await?;
        id
    };
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        kind,
        Some(&id),
        json!({ "name": name }),
    )
    .await;
    Ok(json!({ "id": id }))
}

pub async fn update_catalog(
    state: &ApiState,
    headers: HeaderMap,
    (kind, id): (String, String),
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
        crate::infrastructure::admin_queries::admin_42(&mut *tx, &id, text_or(&body, "name", ""), body.get("description").and_then(Value::as_str), price, &currency, boolean(&body, "is_active")).await
        .map_err(|e| db_error("update service", e))?
    } else if kind == "package" {
        let done = crate::infrastructure::admin_queries::admin_43(&mut *tx, &id, text_or(&body, "name", ""), body.get("description").and_then(Value::as_str), price, &currency, boolean(&body, "is_active")).await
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
    Ok(json!({ "ok": true }))
}

pub async fn delete_catalog(
    state: &ApiState,
    headers: HeaderMap,
    (kind, id): (String, String),
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Item")?;
    let table = match kind.as_str() {
        "service" => "services",
        "package" => "packages",
        _ => return Err(not_found()),
    };
    audit(
        &state.db,
        &admin,
        "deleted",
        table,
        Some(&id),
        json!({ "archived": true }),
    )
    .await;
    let done = crate::infrastructure::admin_queries::admin_44(&state.db, table, &id).await
    .map_err(|e| db_error("delete catalog", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(json!({ "ok": true }))
}

pub async fn master_rows(db: &PgPool, list: &str) -> Result<Value, DomainApiError> {
    let sql = format!(
        "SELECT COALESCE(jsonb_agg(s.row ORDER BY s.sort), '[]'::jsonb)::text FROM ({}) s",
        master_select(list)
    );
    json_rows(db, &sql, &[]).await
}

pub async fn list_master(state: &ApiState, headers: HeaderMap, list: String) -> DomainApiResult {
    require_admin(state, &headers)?;
    let list = master_list(&list)?;
    Ok(json!({ "list": list.list, "rows": master_rows(&state.db, list.list).await? }))
}

pub async fn create_master(
    state: &ApiState,
    headers: HeaderMap,
    list: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let list = master_list(&list)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter a name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() {
            slug(name)
        } else {
            given.to_lowercase()
        }
    };
    let id: String = match list.list {
        "document_types" => crate::infrastructure::admin_queries::admin_45(&state.db, &code, name, boolean(&body, "requires_expiry").unwrap_or(false), boolean(&body, "is_sensitive").unwrap_or(false)).await
        .map_err(|e| db_error("create document type", e))?,
        "stages" => {
            let scope = text_or(&body, "scope", "client");
            if !matches!(scope, "lead" | "client") {
                return Err(invalid("Scope must be lead or client."));
            }
            let department = optional_id(&body, "department_id")?.flatten();
            crate::infrastructure::admin_queries::admin_46(&state.db, scope, &code, name, integer(&body, "sort_order").map(|v| v as i32), department).await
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
            crate::infrastructure::admin_queries::admin_47(&state.db, &school, name, text_or(&body, "level", ""), integer(&body, "duration_months").map(|v| v as i32), price_minor_key(&body, "tuition"), currency).await
            .map_err(|e| db_error("create program", e))?
        }
        "schools" => {
            let country = optional_id(&body, "country_id")?.flatten();
            crate::infrastructure::admin_queries::admin_48(&state.db, name, country, text_or(&body, "city", ""), text_or(&body, "website", "")).await
            .map_err(|e| db_error("create school", e))?
        }
        "lead_sources" => crate::infrastructure::admin_queries::admin_49(&state.db, &code, name).await
        .map_err(|e| db_error("create lead source", e))?,
        _ => {
            let iso2 = text_or(&body, "code", "").to_uppercase();
            if iso2.len() != 2 || !iso2.bytes().all(|b| b.is_ascii_uppercase()) {
                return Err(invalid("Enter the 2-letter country code."));
            }
            crate::infrastructure::admin_queries::admin_50(&state.db, &iso2, name, text_or(&body, "dial_code", ""), boolean(&body, "is_destination").unwrap_or(false)).await
            .map_err(|e| db_error("create country", e))?
        }
    };
    audit(
        &state.db,
        &admin,
        "created",
        list.table,
        Some(&id),
        json!({ "name": name }),
    )
    .await;
    Ok(json!({ "id": id, "rows": master_rows(&state.db, list.list).await? }))
}

pub async fn update_master(
    state: &ApiState,
    headers: HeaderMap,
    (list, id): (String, String),
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let list = master_list(&list)?;
    let id = uuid_or_invalid(&id, "Row")?;
    let name = text_or(&body, "name", "");
    let active = boolean(&body, "is_active");
    let done = match list.list {
        "document_types" => crate::infrastructure::admin_queries::admin_51(&state.db, &id, name, active, boolean(&body, "requires_expiry"), boolean(&body, "is_sensitive")).await,
        "stages" => {
            let department = optional_id(&body, "department_id")?;
            crate::infrastructure::admin_queries::admin_52(&state.db, &id, name, active, integer(&body, "sort_order").map(|v| v as i32), department.is_some(), department.flatten()).await
        }
        "programs" => {
            let school = optional_id(&body, "school_id")?.flatten();
            let currency = text(&body, "currency").filter(|c| !c.is_empty()).map(str::to_uppercase);
            if let Some(c) = &currency {
                if !currency_ok(c) {
                    return Err(invalid("Currency must be a 3-letter code."));
                }
            }
            crate::infrastructure::admin_queries::admin_53(&state.db, &id, name, active, school, body.get("level").and_then(Value::as_str), integer(&body, "duration_months").map(|v| v as i32), price_minor_key(&body, "tuition"), currency).await
        }
        "schools" => {
            let country = optional_id(&body, "country_id")?;
            crate::infrastructure::admin_queries::admin_54(&state.db, &id, name, active, country.is_some(), country.flatten(), body.get("city").and_then(Value::as_str), body.get("website").and_then(Value::as_str)).await
        }
        "lead_sources" => crate::infrastructure::admin_queries::admin_55(&state.db, &id, name, active).await,
        _ => crate::infrastructure::admin_queries::admin_56(&state.db, &id, name, active, boolean(&body, "is_destination"), body.get("dial_code").and_then(Value::as_str)).await,
    }
    .map_err(|e| db_error("update masterlist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        list.table,
        Some(&id),
        body.clone(),
    )
    .await;
    Ok(json!({ "rows": master_rows(&state.db, list.list).await? }))
}

pub async fn delete_master(
    state: &ApiState,
    headers: HeaderMap,
    (list, id): (String, String),
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let list = master_list(&list)?;
    let id = uuid_or_invalid(&id, "Row")?;
    audit(
        &state.db,
        &admin,
        "deleted",
        list.table,
        Some(&id),
        json!({ "archived": true }),
    )
    .await;
    let done = crate::infrastructure::admin_queries::admin_57(&state.db, list.table, &id).await
    .map_err(|e| db_error("delete masterlist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(json!({ "rows": master_rows(&state.db, list.list).await? }))
}

// ---------------------------------------------------------------------------
// A.8 Institutions
// ---------------------------------------------------------------------------


pub async fn list_institutions(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    let sql = format!(
        "SELECT COALESCE(jsonb_agg({INSTITUTION_JSON} ORDER BY s.name), '[]'::jsonb)::text FROM schools s LEFT JOIN countries c ON c.id = s.country_id"
    );
    Ok(json!({ "institutions": json_rows(&state.db, &sql, &[]).await? }))
}

pub async fn institution_detail(db: &PgPool, id: &str) -> Result<Value, DomainApiError> {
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

pub async fn get_institution(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Institution")?;
    institution_detail(&state.db, &id).await
}

pub async fn create_institution(
    state: &ApiState,
    headers: HeaderMap,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the institution name."));
    }
    let country = optional_id(&body, "country_id")?.flatten();
    let rate = commission(&body)?;
    let currency = text(&body, "fee_currency")
        .filter(|c| !c.is_empty())
        .map(str::to_uppercase);
    let id: String = crate::infrastructure::admin_queries::admin_58(&state.db, name, country, text_or(&body, "city", ""), text_or(&body, "website", ""), rate, text_or(&body, "commission_note", ""), text_or(&body, "entry_requirements", ""), price_minor_key(&body, "application_fee"), currency).await
    .map_err(|e| db_error("create institution", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "schools",
        Some(&id),
        json!({ "name": name }),
    )
    .await;
    institution_detail(&state.db, &id).await
}

pub async fn update_institution(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Institution")?;
    let country = optional_id(&body, "country_id")?;
    let rate = commission(&body)?;
    let currency = text(&body, "fee_currency")
        .filter(|c| !c.is_empty())
        .map(str::to_uppercase);
    let done = crate::infrastructure::admin_queries::admin_59(&state.db, &id, text_or(&body, "name", ""), country.is_some(), country.flatten(), body.get("city").and_then(Value::as_str), body.get("website").and_then(Value::as_str), body.get("commission_rate").is_some(), rate, body.get("commission_note").and_then(Value::as_str), body.get("entry_requirements").and_then(Value::as_str), price_minor_key(&body, "application_fee"), currency, boolean(&body, "is_active")).await
    .map_err(|e| db_error("update institution", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "schools",
        Some(&id),
        body.clone(),
    )
    .await;
    institution_detail(&state.db, &id).await
}

pub async fn delete_institution(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Institution")?;
    audit(
        &state.db,
        &admin,
        "deleted",
        "schools",
        Some(&id),
        json!({ "archived": true }),
    )
    .await;
    let done = crate::infrastructure::admin_queries::admin_60(&state.db, &id).await
        .map_err(|e| db_error("delete institution", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(json!({ "ok": true }))
}

pub async fn create_program(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    mut body: Value,
) -> DomainApiResult {
    let id = uuid_or_invalid(&id, "Institution")?;
    if let Some(obj) = body.as_object_mut() {
        obj.insert("school_id".into(), Value::String(id.clone()));
    }
    let result = create_master(state, headers, "programs".to_owned(), body).await?;
    Ok(institution_detail(&state.db, &id).await.unwrap_or(result))
}

pub async fn program_school(db: &PgPool, program_id: &str) -> Result<String, DomainApiError> {
    crate::infrastructure::admin_queries::admin_61(db, program_id).await
        .map_err(|e| db_error("program school", e))?
        .ok_or_else(not_found)
}

pub async fn update_program(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let pid = uuid_or_invalid(&id, "Program")?;
    let school = program_school(&state.db, &pid).await?;
    let _ = update_master(state, headers, ("programs".to_owned(), pid), body).await?;
    institution_detail(&state.db, &school).await
}

pub async fn delete_program(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    let pid = uuid_or_invalid(&id, "Program")?;
    let school = program_school(&state.db, &pid).await?;
    let _ = delete_master(state, headers, ("programs".to_owned(), pid)).await?;
    institution_detail(&state.db, &school).await
}

pub async fn create_intake(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let pid = uuid_or_invalid(&id, "Program")?;
    let school = program_school(&state.db, &pid).await?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid(
            "Enter the intake name, for example September 2027.",
        ));
    }
    let intake: String = crate::infrastructure::admin_queries::admin_62(&state.db, &pid, name, text_or(&body, "starts_on", ""), text_or(&body, "closes_on", "")).await
    .map_err(|e| db_error("create intake", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "program_intakes",
        Some(&intake),
        json!({ "name": name }),
    )
    .await;
    institution_detail(&state.db, &school).await
}

pub async fn delete_intake(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Intake")?;
    let school: Option<String> = crate::infrastructure::admin_queries::admin_63(&state.db, &id).await
    .map_err(|e| db_error("intake school", e))?;
    let Some(school) = school else {
        return Err(not_found());
    };
    crate::infrastructure::admin_queries::admin_64(&state.db, &id).await
        .map_err(|e| db_error("delete intake", e))?;
    audit(
        &state.db,
        &admin,
        "deleted",
        "program_intakes",
        Some(&id),
        json!({}),
    )
    .await;
    institution_detail(&state.db, &school).await
}

// ---------------------------------------------------------------------------
// A.9 Settings: checklists per country, application stages, visa checklists, fees, branding
// ---------------------------------------------------------------------------

pub async fn get_settings(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    let branding = read_setting(&state.db, "branding").await?;
    let mfa = read_setting(&state.db, "mfa_policy").await?;
    let stages = master_rows(&state.db, "stages").await?;
    let checklists = checklist_rows(&state.db).await?;
    let fees = fee_rows(&state.db).await?;
    Ok(json!({
        "branding": branding,
        "mfa_policy": mfa,
        "stages": stages,
        "checklists": checklists,
        "fees": fees
    }))
}

pub async fn put_branding(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let company = text_or(&body, "company_name", "");
    if company.is_empty() {
        return Err(invalid("Enter the company name."));
    }
    let color = text_or(&body, "primary_color", "#264dcd");
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid("Primary color must look like #264dcd."));
    }
    let value = json!({
        "company_name": company,
        "primary_color": color,
        "logo_url": text_or(&body, "logo_url", ""),
        "support_email": text_or(&body, "support_email", "")
    });
    write_setting(&state.db, &admin, "branding", &value).await?;
    audit(
        &state.db,
        &admin,
        "changed",
        "branding",
        None,
        value.clone(),
    )
    .await;
    Ok(json!({ "branding": value }))
}

pub async fn checklist_rows(db: &PgPool) -> Result<Value, DomainApiError> {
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

pub async fn list_checklists(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    Ok(json!({ "checklists": checklist_rows(&state.db).await? }))
}

pub async fn create_checklist(
    state: &ApiState,
    headers: HeaderMap,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
    let id: String = crate::infrastructure::admin_queries::admin_65(&state.db, &country, kind, doc, label, boolean(&body, "is_required").unwrap_or(true), integer(&body, "sort_order").map(|v| v as i32)).await
    .map_err(|e| db_error("create checklist", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "country_checklists",
        Some(&id),
        json!({ "kind": kind, "label": label }),
    )
    .await;
    Ok(json!({ "checklists": checklist_rows(&state.db).await? }))
}

pub async fn update_checklist(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Checklist item")?;
    let done = crate::infrastructure::admin_queries::admin_66(&state.db, &id, text_or(&body, "label", ""), boolean(&body, "is_required"), integer(&body, "sort_order").map(|v| v as i32)).await
    .map_err(|e| db_error("update checklist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "country_checklists",
        Some(&id),
        body.clone(),
    )
    .await;
    Ok(json!({ "checklists": checklist_rows(&state.db).await? }))
}

pub async fn delete_checklist(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Checklist item")?;
    let done = crate::infrastructure::admin_queries::admin_67(&state.db, &id).await
        .map_err(|e| db_error("delete checklist", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "deleted",
        "country_checklists",
        Some(&id),
        json!({}),
    )
    .await;
    Ok(json!({ "checklists": checklist_rows(&state.db).await? }))
}

pub async fn fee_rows(db: &PgPool) -> Result<Value, DomainApiError> {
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

pub async fn list_fees(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
    Ok(json!({ "fees": fee_rows(&state.db).await? }))
}

pub async fn create_fee(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the fee name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() {
            slug(name)
        } else {
            slug(given)
        }
    };
    let currency = text_or(&body, "currency", "PHP").to_uppercase();
    if !currency_ok(&currency) {
        return Err(invalid("Currency must be a 3-letter code."));
    }
    let country = optional_id(&body, "country_id")?.flatten();
    let branch = optional_id(&body, "branch_id")?.flatten();
    let id: String = crate::infrastructure::admin_queries::admin_68(&state.db, &code, name, price_minor_key(&body, "amount"), &currency, country, branch).await
    .map_err(|e| db_error("create fee", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "fee_schedule",
        Some(&id),
        json!({ "name": name }),
    )
    .await;
    Ok(json!({ "fees": fee_rows(&state.db).await? }))
}

pub async fn update_fee(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Fee")?;
    let currency = text(&body, "currency")
        .filter(|c| !c.is_empty())
        .map(str::to_uppercase);
    if let Some(c) = &currency {
        if !currency_ok(c) {
            return Err(invalid("Currency must be a 3-letter code."));
        }
    }
    let country = optional_id(&body, "country_id")?;
    let branch = optional_id(&body, "branch_id")?;
    let done = crate::infrastructure::admin_queries::admin_69(&state.db, &id, text_or(&body, "name", ""), price_minor_key(&body, "amount"), currency, country.is_some(), country.flatten(), branch.is_some(), branch.flatten(), boolean(&body, "is_active")).await
    .map_err(|e| db_error("update fee", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "fee_schedule",
        Some(&id),
        body.clone(),
    )
    .await;
    Ok(json!({ "fees": fee_rows(&state.db).await? }))
}

pub async fn delete_fee(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Fee")?;
    let done = crate::infrastructure::admin_queries::admin_70(&state.db, &id).await
        .map_err(|e| db_error("delete fee", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "deleted",
        "fee_schedule",
        Some(&id),
        json!({}),
    )
    .await;
    Ok(json!({ "fees": fee_rows(&state.db).await? }))
}

pub async fn reports_json(db: &PgPool, filter: &ReportQuery) -> Result<Value, DomainApiError> {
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

pub async fn branch_results(db: &PgPool) -> Result<Value, DomainApiError> {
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

pub async fn reports(state: &ApiState, headers: HeaderMap, filter: ReportQuery) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let value = reports_json(&state.db, &filter).await?;
    audit(&state.db, &admin, "viewed", "reports", None, json!({})).await;
    Ok(value)
}

pub async fn list_branches(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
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
    Ok(json!({ "branches": branches, "caseload": caseload }))
}

pub async fn create_branch(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let name = text_or(&body, "name", "");
    if name.is_empty() {
        return Err(invalid("Enter the branch name."));
    }
    let code = {
        let given = text_or(&body, "code", "");
        if given.is_empty() {
            slug(name)
        } else {
            slug(given)
        }
    };
    let country = text_or(&body, "country_code", "PH").to_uppercase();
    if country.len() != 2 {
        return Err(invalid("Country must be a 2-letter code."));
    }
    let id: String = crate::infrastructure::admin_queries::admin_71(&state.db, &code, name, &country, text_or(&body, "timezone", "")).await
    .map_err(|e| db_error("create branch", e))?;
    audit(
        &state.db,
        &admin,
        "created",
        "branches",
        Some(&id),
        json!({ "name": name }),
    )
    .await;
    Ok(json!({ "branches": branch_results(&state.db).await? }))
}

pub async fn update_branch(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Branch")?;
    let country = text(&body, "country_code")
        .filter(|c| !c.is_empty())
        .map(str::to_uppercase);
    if let Some(c) = &country {
        if c.len() != 2 {
            return Err(invalid("Country must be a 2-letter code."));
        }
    }
    let done = crate::infrastructure::admin_queries::admin_72(&state.db, &id, text_or(&body, "name", ""), country, text_or(&body, "timezone", ""), boolean(&body, "is_active")).await
    .map_err(|e| db_error("update branch", e))?;
    if done.rows_affected() == 0 {
        return Err(not_found());
    }
    audit(
        &state.db,
        &admin,
        "changed",
        "branches",
        Some(&id),
        body.clone(),
    )
    .await;
    Ok(json!({ "branches": branch_results(&state.db).await? }))
}

// ---------------------------------------------------------------------------
// A.14 Clients: bulk reassign
// ---------------------------------------------------------------------------

pub async fn list_clients(
    state: &ApiState,
    headers: HeaderMap,
    filter: RecordQuery,
) -> DomainApiResult {
    require_admin(state, &headers)?;
    let rows = records_json(&state.db, "clients", &filter).await?;
    Ok(json!({ "rows": rows }))
}

pub async fn bulk_reassign(state: &ApiState, headers: HeaderMap, body: Value) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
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
    let officer_ok: bool = crate::infrastructure::admin_queries::admin_73(&state.db, &officer).await
    .map_err(|e| db_error("officer check", e))?;
    if !officer_ok {
        return Err(invalid("Choose an active staff member."));
    }
    let reason = text_or(&body, "reason", "Bulk reassigned by admin").to_owned();
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let mut changed = 0u64;
    for id in &client_ids {
        let done = crate::infrastructure::admin_queries::admin_74(&mut *tx, id, &officer).await
            .map_err(|e| db_error("reassign client", e))?;
        if done.rows_affected() == 0 {
            continue;
        }
        changed += done.rows_affected();
        crate::infrastructure::admin_queries::admin_75(&mut *tx, id).await
        .map_err(|e| db_error("close assignment", e))?;
        crate::infrastructure::admin_queries::admin_76(&mut *tx, id, &officer, &admin.staff_id).await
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
    Ok(json!({ "changed": changed }))
}

// ---------------------------------------------------------------------------
// A.15 Archive recovery
// ---------------------------------------------------------------------------

pub async fn list_archive(state: &ApiState, headers: HeaderMap) -> DomainApiResult {
    require_admin(state, &headers)?;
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
    Ok(json!({ "rows": rows }))
}

pub async fn restore_archive(state: &ApiState, headers: HeaderMap, id: String) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Archive record")?;
    let row: Option<(String, String)> = crate::infrastructure::admin_queries::admin_77(&state.db, &id).await
    .map_err(|e| db_error("archive lookup", e))?;
    let Some((table, source_id)) = row else {
        return Err(not_found());
    };
    if !restorable(&table) {
        return Err(invalid("This kind of record cannot be restored."));
    }
    let exists: bool = crate::infrastructure::admin_queries::admin_78(&state.db, &table, &source_id).await
    .map_err(|e| db_error("restore exists", e))?;
    if exists {
        return Err(err(
            409,
            "already_exists",
            "This record is already in the system.",
        ));
    }
    let sql = format!(
        "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table}, (SELECT payload FROM archive_records WHERE id = $1::uuid))"
    );
    crate::infrastructure::admin_queries::admin_79(&state.db, &sql, &id).await
        .map_err(|e| {
            if let sqlx::Error::Database(db) = &e {
                if db.code().as_deref() == Some("23503") {
                    return err(
                        422,
                        "missing_parent",
                        "A record this one belongs to is missing. Restore that record first.",
                    );
                }
            }
            db_error("restore", e)
        })?;
    crate::infrastructure::admin_queries::admin_80(&state.db, &id).await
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
    Ok(json!({ "ok": true, "source_table": table, "source_id": source_id }))
}

pub async fn dashboard_sheets(db: &PgPool, branch: &str) -> Result<Vec<Sheet>, DomainApiError> {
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
        sheet_from(
            "Journey funnel",
            &[("stage", "Stage"), ("leads", "Leads")],
            &funnel,
        ),
        sheet_from(
            "Consultant leaderboard",
            &[
                ("officer", "Consultant"),
                ("converted", "Converted leads"),
                ("clients", "Clients"),
            ],
            &leaders,
        ),
    ])
}

pub async fn export(
    state: &ApiState,
    headers: HeaderMap,
    query: ExportQuery,
) -> Result<platform::FileDownload, DomainApiError> {
    let admin = require_admin(state, &headers)?;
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
    let content_type = if HeaderValue::from_str(content_type).is_ok() {
        content_type.to_owned()
    } else {
        "application/octet-stream".to_owned()
    };
    let disposition = format!("attachment; filename=\"{filename}\"");
    let content_disposition = if HeaderValue::from_str(&disposition).is_ok() {
        disposition
    } else {
        // Same as before: an invalid header value is simply not set.
        String::new()
    };
    Ok(platform::FileDownload {
        bytes,
        content_type,
        content_disposition,
    })
}


pub async fn list_access_requests(
    state: &ApiState,
    headers: HeaderMap,
    query: AccessRequestQuery,
) -> DomainApiResult {
    require_admin(state, &headers)?;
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
    Ok(json!({ "requests": requests, "counts": counts }))
}

/// Emails the link to set a new password and builds the reply for the admin page.
pub async fn access_email_result(
    state: &ApiState,
    staff_id: &str,
    email: &str,
    first_name: &str,
    done: &str,
) -> Value {
    match crate::application::staff_recovery::send_access_approved_reset(
        state, staff_id, email, first_name,
    )
    .await
    {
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

/// Reads the edited staff details. Fields missing from the body keep the value
/// already saved on the request, or the value the person submitted.
pub async fn read_access_request_details(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    body: &Value,
) -> Result<(AccessRequestDetails, String), DomainApiError> {
    use sqlx::Row;
    let row = crate::infrastructure::admin_queries::admin_81(&mut **tx, id).await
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
    let first_default = if saved_first.is_empty() {
        split_first
    } else {
        saved_first
    };
    let last_default = if saved_last.is_empty() {
        split_last
    } else {
        saved_last
    };
    let uuid_field = |key: &str, saved: String| -> Result<Option<String>, DomainApiError> {
        let value = pick(key, saved);
        if value.is_empty() {
            Ok(None)
        } else {
            Ok(Some(uuid_or_invalid(&value, key)?))
        }
    };
    let details = AccessRequestDetails {
        first_name: clip(&pick("first_name", first_default), 100),
        middle_name: Some(clip(&pick("middle_name", row.get("middle_name")), 100))
            .filter(|v| !v.is_empty()),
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

pub async fn write_access_request_details(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    d: &AccessRequestDetails,
) -> Result<(), DomainApiError> {
    let full_name = format!("{} {}", d.first_name, d.last_name)
        .trim()
        .to_owned();
    crate::infrastructure::admin_queries::admin_82(&mut **tx, id, &d.first_name, &d.middle_name, &d.last_name, &d.email, &d.phone, &d.team, &d.reason, &full_name, &d.role_id, &d.department_id, &d.branch_id).await
    .map_err(|e| {
        if e.as_database_error()
            .is_some_and(|db| db.is_unique_violation())
        {
            invalid("Another pending request already uses this email.")
        } else {
            db_error("save access request details", e)
        }
    })?;
    Ok(())
}

/// Saves the administrator's edits on a pending request without approving it.
pub async fn save_access_request_details(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Value,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let (details, status) = read_access_request_details(&mut tx, &id, &body).await?;
    if status != "pending" {
        return Err(err(
            409,
            "already_reviewed",
            format!("This request was already {status}, so its details can no longer be edited."),
        ));
    }
    if !details.email.is_empty() && !looks_like_email(&details.email) {
        return Err(invalid("Enter a valid email."));
    }
    write_access_request_details(&mut tx, &id, &details).await?;
    tx.commit().await.map_err(|e| db_error("commit", e))?;
    audit(
        &state.db,
        &admin,
        "changed",
        "staff_access_request",
        Some(&id),
        json!({ "email": details.email }),
    )
    .await;
    Ok(json!({ "status": "saved", "message": "Details saved. No email was sent." }))
}

pub async fn approve_access_request(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: Option<Value>,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    let body = body.unwrap_or(Value::Null);

    let mut tx = state.db.begin().await.map_err(|e| db_error("begin", e))?;
    let (details, status) = read_access_request_details(&mut tx, &id, &body).await?;
    let email = details.email.clone();

    if status == "approved" {
        // Clicking approve again on an approved request emails a fresh password link.
        tx.commit().await.map_err(|e| db_error("commit", e))?;
        return resend_approved_link(state, &admin, &id, "This request was already approved.")
            .await;
    }
    if status != "pending" {
        return Err(err(
            409,
            "already_reviewed",
            format!("This request was already {status}."),
        ));
    }

    let existing: Option<String> =
        crate::infrastructure::admin_queries::admin_83(&mut *tx, &email).await
            .map_err(|e| db_error("look up staff account", e))?;

    if existing.is_none() {
        // New hire: keep the edited details on the request. No staff account is
        // created here; it is created when the person sets their password.
        let missing = missing_access_request_details(&details);
        if !missing.is_empty() {
            return Err(invalid(format!(
                "No email was sent. Fill in the {} before approving.",
                missing.join(", ")
            )));
        }
        let assignment_exists: bool = crate::infrastructure::admin_queries::admin_84(&mut *tx, details.role_id.as_deref().unwrap_or(""), details.department_id.as_deref().unwrap_or(""), details.branch_id.as_deref().unwrap_or("")).await
        .map_err(|e| db_error("check assignment", e))?;
        if !assignment_exists {
            return Err(invalid(
                "The chosen role, department or branch does not exist.",
            ));
        }
        write_access_request_details(&mut tx, &id, &details).await?;
        crate::infrastructure::admin_queries::admin_85(&mut *tx, &id, &admin.staff_id).await
        .map_err(|e| db_error("approve access request", e))?;
        tx.commit().await.map_err(|e| db_error("commit", e))?;

        let mut reply = request_link_email_result(
            state,
            &id,
            &email,
            &details.first_name,
            "Request approved. The staff account will be created when the person sets their password.",
        )
        .await;
        let email_sent = reply
            .get("email_sent")
            .and_then(Value::as_bool)
            .unwrap_or(false);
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
        return Ok(reply);
    }

    // The email already belongs to a staff account: keep the earlier behavior of
    // enabling it and emailing that account a link to set a new password.
    let role_id = details.role_id.clone();
    let department_id = details.department_id.clone();
    let branch_id = details.branch_id.clone();
    let existing = crate::infrastructure::admin_queries::admin_86(&mut *tx, &email).await
    .map_err(|e| db_error("look up staff account", e))?;
    let Some(row) = existing else {
        return Err(invalid(
            "The staff account changed while approving. Try again.",
        ));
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
        crate::infrastructure::admin_queries::admin_87(&mut *tx, &staff_id).await
        .map_err(|e| db_error("enable staff account", e))?;
        account_action = "enabled";
    }
    if !has_role {
        if let Some((role, department, branch)) = &complete_assignment {
            crate::infrastructure::admin_queries::admin_88(&mut *tx, &staff_id, department, role, branch).await
            .map_err(|e| db_error("assign role", e))?;
        }
    }
    let first_name: String =
        crate::infrastructure::admin_queries::admin_89(&mut *tx, &staff_id).await
            .map_err(|e| db_error("read staff name", e))?;

    crate::infrastructure::admin_queries::admin_90(&mut *tx, &id, &admin.staff_id).await
    .map_err(|e| db_error("approve access request", e))?;
    tx.commit().await.map_err(|e| db_error("commit", e))?;

    let done = match account_action {
        "enabled" => "Request approved and the existing staff account was enabled.",
        _ => "Request approved. The staff account already existed.",
    };
    let mut reply = access_email_result(state, &staff_id, &email, &first_name, done).await;
    let email_sent = reply
        .get("email_sent")
        .and_then(Value::as_bool)
        .unwrap_or(false);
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
    Ok(reply)
}

/// Emails the setup link for an approved request that has no staff account yet.
pub async fn request_link_email_result(
    state: &ApiState,
    request_id: &str,
    email: &str,
    first_name: &str,
    done: &str,
) -> Value {
    match crate::application::staff_recovery::send_access_request_setup_link(
        state, request_id, email, first_name,
    )
    .await
    {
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
pub async fn resend_approved_link(
    state: &ApiState,
    admin: &Admin,
    id: &str,
    done: &str,
) -> DomainApiResult {
    use sqlx::Row;
    let row = crate::infrastructure::admin_queries::admin_91(&state.db, id).await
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
                return Err(invalid(
                    "The staff account is not active. Enable it on the Users page first.",
                ));
            }
            let first_name: String = row
                .get::<Option<String>, _>("staff_first_name")
                .unwrap_or_default();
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
    let email_sent = reply
        .get("email_sent")
        .and_then(Value::as_bool)
        .unwrap_or(false);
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
    Ok(reply)
}

pub async fn resend_access_email(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    resend_approved_link(state, &admin, &id, "Done.").await
}

pub async fn reject_access_request(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> DomainApiResult {
    let admin = require_admin(state, &headers)?;
    let id = uuid_or_invalid(&id, "Request")?;
    let updated = crate::infrastructure::admin_queries::admin_92(&state.db, &id, &admin.staff_id).await
    .map_err(|e| db_error("reject access request", e))?;
    if updated.rows_affected() == 0 {
        let exists: bool = crate::infrastructure::admin_queries::admin_93(&state.db, &id).await
        .map_err(|e| db_error("load access request", e))?;
        return Err(if exists {
            err(
                409,
                "already_reviewed",
                "This request was already reviewed.",
            )
        } else {
            not_found()
        });
    }
    audit(
        &state.db,
        &admin,
        "rejected",
        "staff_access_request",
        Some(&id),
        json!({}),
    )
    .await;
    Ok(
        json!({ "status": "rejected", "message": "Request rejected. No account was created and no email was sent." }),
    )
}
