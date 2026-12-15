use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Deserializer};
use sqlx::{PgPool, Postgres, Transaction};

use crate::ApiState;

const LEAD_SQL: &str = r#"
SELECT l.id::text AS id,
       l.lead_no,
       l.first_name,
       l.last_name,
       COALESCE(l.email::text, '') AS email,
       COALESCE(l.phone, '') AS phone,
       COALESCE(src.name, '') AS source,
       COALESCE(st.name, initcap(l.status)) AS stage,
       l.is_fsw,
       l.rank_score AS score,
       l.assigned_to::text AS assigned_to,
       COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
       to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
FROM leads l
LEFT JOIN lead_sources src ON src.id = l.source_id
LEFT JOIN stages st ON st.id = l.stage_id
LEFT JOIN staff_users u ON u.id = l.assigned_to
WHERE l.id = $1::uuid AND l.branch_id = $2::uuid
"#;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", post(create))
        .route("/{id}", get(one).patch(update).delete(remove))
}

#[derive(Deserialize)]
struct CreateLead {
    #[serde(default)]
    first_name: String,
    #[serde(default)]
    last_name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    is_fsw: bool,
    #[serde(default)]
    assigned_to: Option<String>,
    #[serde(default)]
    confirm_duplicate: bool,
}

#[derive(Deserialize)]
struct PatchLead {
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    last_name: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    phone: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    is_fsw: Option<bool>,
    #[serde(default)]
    stage: Option<String>,
    #[serde(default, deserialize_with = "optional_clear")]
    assigned_to: Option<Option<String>>,
    #[serde(default)]
    confirm_duplicate: bool,
}

#[derive(sqlx::FromRow)]
struct LeadRow {
    id: String,
    lead_no: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    source: String,
    stage: String,
    is_fsw: bool,
    score: i32,
    assigned_to: Option<String>,
    assignee_name: String,
    created_at: String,
}

#[derive(serde::Serialize)]
struct LeadBody {
    id: String,
    lead_no: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    source: String,
    stage: String,
    is_fsw: bool,
    score: i32,
    assigned_to: Option<String>,
    assignee_name: String,
    created_at: String,
}

#[derive(serde::Serialize)]
struct ErrorBody {
    error: String,
    message: String,
}

struct Caller {
    staff_id: String,
    branch_id: String,
    role: String,
}

struct Draft {
    first_name: String,
    last_name: String,
    email: String,
    phone: Option<String>,
    source_id: Option<String>,
    is_fsw: bool,
    assigned_to: Option<String>,
}

enum WriteError {
    Http((StatusCode, Json<ErrorBody>)),
    Unique,
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateLead>,
) -> Result<(StatusCode, Json<LeadBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let draft = draft_from_create(&state.db, &caller, &body).await?;
    if !body.confirm_duplicate {
        reject_duplicates(&state.db, &caller.branch_id, &draft.email, draft.phone.as_deref(), None).await?;
    }
    for attempt in 0..2 {
        match insert_lead(&state.db, &caller, &draft).await {
            Ok(lead) => {
                after_create(&state, &caller, &lead).await;
                return Ok((StatusCode::CREATED, Json(lead)));
            }
            Err(WriteError::Unique) if attempt == 0 => continue,
            Err(WriteError::Unique) => return Err(unexpected()),
            Err(WriteError::Http(error)) => return Err(error),
        }
    }
    Err(unexpected())
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let Some(row) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    Ok(Json(row.into_body()))
}

async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchLead>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let Some(current) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    let next = apply_patch(&state.db, &caller, &current, &body).await?;
    let stage_changed = body
        .stage
        .as_ref()
        .is_some_and(|stage| stage != &current.stage);
    let assignee_changed = next.assigned_to != current.assigned_to;
    if !body.confirm_duplicate && (next.email != current.email || next.phone != current.phone) {
        reject_duplicates(
            &state.db,
            &caller.branch_id,
            &next.email,
            empty_as_none(&next.phone),
            Some(&id),
        )
        .await?;
    }
    save_patch(&state.db, &caller, &id, &next).await?;
    let Some(row) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(unexpected());
    };
    let body = row.into_body();
    after_update(&state, &caller, &body, stage_changed, assignee_changed).await;
    Ok(Json(body))
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead delete transaction failed");
        unexpected()
    })?;
    let found = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid)",
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead delete lookup failed");
        unexpected()
    })?;
    if !found {
        return Err(not_found());
    }
    write_audit(&mut tx, &caller, "deleted", &id).await?;
    sqlx::query("DELETE FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid")
        .bind(&id)
        .bind(&caller.branch_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            if is_foreign_key(&error) {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(ErrorBody {
                        error: "lead_in_use".into(),
                        message: "This lead is already a client and cannot be deleted.".into(),
                    }),
                );
            }
            tracing::error!(%error, "lead delete failed");
            unexpected()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead delete commit failed");
        unexpected()
    })?;
    crate::sse::publish_refresh(&state.redis).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn after_create(state: &ApiState, caller: &Caller, lead: &LeadBody) {
    if let Some(assignee) = lead.assigned_to.as_deref() {
        tell_assignee(state, caller, lead, assignee, true, false).await;
    }
    crate::sse::publish_refresh(&state.redis).await;
}

async fn after_update(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    stage_changed: bool,
    assignee_changed: bool,
) {
    let mut told = None;
    if let Some(assignee) = lead.assigned_to.as_deref() {
        if stage_changed || assignee_changed {
            if tell_assignee(state, caller, lead, assignee, assignee_changed, stage_changed).await {
                told = Some(assignee.to_owned());
            }
        }
    }
    if stage_changed {
        tell_other_department(state, caller, lead, told.as_deref()).await;
    }
    crate::sse::publish_refresh(&state.redis).await;
}

async fn tell_assignee(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    assignee: &str,
    assignee_changed: bool,
    stage_changed: bool,
) -> bool {
    if assignee == caller.staff_id {
        return false;
    }
    let name = format!("{} {}", lead.first_name, lead.last_name);
    let (title, body) = if assignee_changed {
        (
            "Lead assigned",
            format!("{name} ({}) is assigned to you.", lead.lead_no),
        )
    } else if stage_changed {
        (
            "Lead moved",
            format!("{name} ({}) moved to {}.", lead.lead_no, lead.stage),
        )
    } else {
        return false;
    };
    crate::websocket::notify_staff(
        state,
        assignee,
        "lead",
        title,
        &body,
        &format!("/sales/leads/{}", lead.id),
    )
    .await;
    true
}

/// Tells the other department that a lead moved, skipping the actor and anyone already told.
async fn tell_other_department(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    already: Option<&str>,
) {
    let (codes, sales) = match caller.role.as_str() {
        "marketing_officer" => (vec!["sales_manager".to_owned(), "case_officer".to_owned()], true),
        "sales_manager" | "case_officer" => (vec!["marketing_officer".to_owned()], false),
        _ => return,
    };
    let people: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT DISTINCT a.staff_id::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.branch_id = $1::uuid
          AND r.code::text = ANY($2)
        "#,
    )
    .bind(&caller.branch_id)
    .bind(&codes)
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "other-department lookup failed");
        Vec::new()
    });
    let name = format!("{} {}", lead.first_name, lead.last_name);
    let body = format!("{name} ({}) moved to {}.", lead.lead_no, lead.stage);
    let link = if sales {
        format!("/sales/leads/{}", lead.id)
    } else {
        format!("/marketing/leads/{}", lead.id)
    };
    for person in people {
        if person == caller.staff_id || already == Some(person.as_str()) {
            continue;
        }
        crate::websocket::notify_staff(state, &person, "lead", "Lead moved", &body, &link).await;
    }
}

async fn authorize(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<Caller, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state.login.verify_access(&token).map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let found: Option<(String, String)> = sqlx::query_as(
        "SELECT a.branch_id::text, r.code::text
         FROM staff_assignments a
         JOIN roles r ON r.id = a.role_id
         WHERE a.staff_id = $1::uuid
           AND r.code IN ('marketing_officer', 'admin', 'sales_manager', 'case_officer')
         ORDER BY a.is_primary DESC
         LIMIT 1",
    )
    .bind(&staff)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead role lookup failed");
        unexpected()
    })?;
    let Some((branch_id, role)) = found else {
        return Err(forbidden());
    };
    Ok(Caller {
        staff_id: staff,
        branch_id,
        role,
    })
}

async fn draft_from_create(
    db: &PgPool,
    caller: &Caller,
    body: &CreateLead,
) -> Result<Draft, (StatusCode, Json<ErrorBody>)> {
    let first_name = required_name(&body.first_name, "First name")?;
    let last_name = required_name(&body.last_name, "Last name")?;
    let email = required_email(&body.email)?;
    let phone = optional_phone(&body.phone)?;
    let source_id = source_id(db, &body.source).await?;
    let assigned_to = optional_officer(db, &caller.branch_id, body.assigned_to.as_deref()).await?;
    Ok(Draft {
        first_name,
        last_name,
        email,
        phone,
        source_id,
        is_fsw: body.is_fsw,
        assigned_to,
    })
}

struct Patched {
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    source_id: Option<String>,
    stage_id: Option<String>,
    status: String,
    is_fsw: bool,
    assigned_to: Option<String>,
}

async fn apply_patch(
    db: &PgPool,
    caller: &Caller,
    current: &LeadRow,
    body: &PatchLead,
) -> Result<Patched, (StatusCode, Json<ErrorBody>)> {
    let first_name = match &body.first_name {
        Some(value) => required_name(value, "First name")?,
        None => current.first_name.clone(),
    };
    let last_name = match &body.last_name {
        Some(value) => required_name(value, "Last name")?,
        None => current.last_name.clone(),
    };
    let email = match &body.email {
        Some(value) => required_email(value)?,
        None => current.email.clone(),
    };
    let phone = match &body.phone {
        Some(value) => optional_phone(value)?.unwrap_or_default(),
        None => current.phone.clone(),
    };
    let source_id = match &body.source {
        Some(value) => source_id(db, value).await?,
        None => current_source_id(db, &current.id).await?,
    };
    let (stage_id, status) = match &body.stage {
        Some(value) => stage_for_name(db, value).await?,
        None => current_stage(db, &current.id).await?,
    };
    let is_fsw = body.is_fsw.unwrap_or(current.is_fsw);
    let assigned_to = match &body.assigned_to {
        None => current.assigned_to.clone(),
        Some(None) => None,
        Some(Some(value)) => optional_officer(db, &caller.branch_id, Some(value)).await?,
    };
    Ok(Patched {
        first_name,
        last_name,
        email,
        phone,
        source_id,
        stage_id,
        status,
        is_fsw,
        assigned_to,
    })
}

async fn insert_lead(db: &PgPool, caller: &Caller, draft: &Draft) -> Result<LeadBody, WriteError> {
    let mut tx = db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead insert transaction failed");
        WriteError::Http(unexpected())
    })?;
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(lead_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM leads
          WHERE lead_no LIKE 'LD-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-%'
        )
        INSERT INTO leads (
          branch_id, lead_no, first_name, last_name, email, phone,
          source_id, stage_id, status, is_fsw, rank_score, assigned_to, created_by
        )
        SELECT $1::uuid,
               'LD-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $2, $3, $4, $5,
               $6::uuid,
               (SELECT id FROM stages WHERE scope = 'lead' AND code = 'new'),
               'new', $7, 0, $8::uuid, $9::uuid
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(&caller.branch_id)
    .bind(&draft.first_name)
    .bind(&draft.last_name)
    .bind(&draft.email)
    .bind(&draft.phone)
    .bind(&draft.source_id)
    .bind(draft.is_fsw)
    .bind(&draft.assigned_to)
    .bind(&caller.staff_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        if is_unique(&error) {
            return WriteError::Unique;
        }
        tracing::error!(%error, "lead insert failed");
        WriteError::Http(unexpected())
    })?;
    write_audit(&mut tx, caller, "created", &id)
        .await
        .map_err(WriteError::Http)?;
    let Some(row) = load_lead_tx(&mut tx, &id, &caller.branch_id)
        .await
        .map_err(WriteError::Http)?
    else {
        return Err(WriteError::Http(unexpected()));
    };
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead insert commit failed");
        WriteError::Http(unexpected())
    })?;
    Ok(row.into_body())
}

async fn save_patch(
    db: &PgPool,
    caller: &Caller,
    id: &str,
    next: &Patched,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let mut tx = db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead update transaction failed");
        unexpected()
    })?;
    let phone = empty_as_none(&next.phone).map(str::to_owned);
    sqlx::query(
        r#"
        UPDATE leads
        SET first_name = $1,
            last_name = $2,
            email = $3,
            phone = $4,
            source_id = $5::uuid,
            stage_id = $6::uuid,
            status = $7,
            is_fsw = $8,
            assigned_to = $9::uuid
        WHERE id = $10::uuid AND branch_id = $11::uuid
        "#,
    )
    .bind(&next.first_name)
    .bind(&next.last_name)
    .bind(&next.email)
    .bind(&phone)
    .bind(&next.source_id)
    .bind(&next.stage_id)
    .bind(&next.status)
    .bind(next.is_fsw)
    .bind(&next.assigned_to)
    .bind(id)
    .bind(&caller.branch_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead update failed");
        unexpected()
    })?;
    write_audit(&mut tx, caller, "updated", id).await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead update commit failed");
        unexpected()
    })?;
    Ok(())
}

async fn reject_duplicates(
    db: &PgPool,
    branch_id: &str,
    email: &str,
    phone: Option<&str>,
    except_id: Option<&str>,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let phone = phone.unwrap_or("");
    let numbers: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT lead_no
        FROM leads
        WHERE branch_id = $1::uuid
          AND ($4::uuid IS NULL OR id <> $4::uuid)
          AND (
            ($2::text <> '' AND lower(email::text) = lower($2))
            OR ($3::text <> '' AND phone = $3)
          )
        ORDER BY lead_no
        "#,
    )
    .bind(branch_id)
    .bind(email)
    .bind(phone)
    .bind(except_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead duplicate lookup failed");
        unexpected()
    })?;
    if numbers.is_empty() {
        return Ok(());
    }
    Err((
        StatusCode::CONFLICT,
        Json(ErrorBody {
            error: "duplicate_lead".into(),
            message: format!("Possible duplicate: {}.", numbers.join(", ")),
        }),
    ))
}

async fn source_id(
    db: &PgPool,
    name: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let id: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM lead_sources WHERE lower(name) = lower($1) AND is_active",
    )
    .bind(name)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead source lookup failed");
        unexpected()
    })?;
    id.ok_or_else(|| {
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "unknown_source".into(),
                message: "Unknown lead source.".into(),
            }),
        )
    })
    .map(Some)
}

async fn optional_officer(
    db: &PgPool,
    branch_id: &str,
    raw: Option<&str>,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Some(id) = staff_id(raw) else {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "invalid_officer".into(),
                message: "Case officer must be a staff id.".into(),
            }),
        ));
    };
    let allowed: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM staff_assignments a
          JOIN roles r ON r.id = a.role_id
          WHERE a.staff_id = $1::uuid
            AND a.branch_id = $2::uuid
            AND r.code = 'case_officer'
        )
        "#,
    )
    .bind(&id)
    .bind(branch_id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead officer lookup failed");
        unexpected()
    })?;
    if !allowed {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "invalid_officer".into(),
                message: "Case officer is not in this branch.".into(),
            }),
        ));
    }
    Ok(Some(id))
}

async fn stage_for_name(
    db: &PgPool,
    name: &str,
) -> Result<(Option<String>, String), (StatusCode, Json<ErrorBody>)> {
    let name = name.trim();
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT id::text, code FROM stages WHERE scope = 'lead' AND name = $1",
    )
    .bind(name)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead stage lookup failed");
        unexpected()
    })?;
    let Some((id, code)) = row else {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "unknown_stage".into(),
                message: "Unknown lead stage.".into(),
            }),
        ));
    };
    Ok((Some(id), code))
}

async fn current_source_id(
    db: &PgPool,
    id: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar("SELECT source_id::text FROM leads WHERE id = $1::uuid")
        .bind(id)
        .fetch_one(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead source read failed");
            unexpected()
        })
}

async fn current_stage(
    db: &PgPool,
    id: &str,
) -> Result<(Option<String>, String), (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as("SELECT stage_id::text, status FROM leads WHERE id = $1::uuid")
        .bind(id)
        .fetch_one(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead stage read failed");
            unexpected()
        })
}

async fn load_lead(
    db: &PgPool,
    id: &str,
    branch_id: &str,
) -> Result<Option<LeadRow>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(LEAD_SQL)
        .bind(id)
        .bind(branch_id)
        .fetch_optional(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead read failed");
            unexpected()
        })
}

async fn load_lead_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<LeadRow>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(LEAD_SQL)
        .bind(id)
        .bind(branch_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead read failed");
            unexpected()
        })
}

async fn write_audit(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    action: &str,
    lead_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query(
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id)
         VALUES ('staff', $1::uuid, $2, 'lead', $3::uuid, $4::uuid)",
    )
    .bind(&caller.staff_id)
    .bind(action)
    .bind(lead_id)
    .bind(&caller.branch_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead audit insert failed");
        unexpected()
    })?;
    Ok(())
}

impl LeadRow {
    fn into_body(self) -> LeadBody {
        LeadBody {
            id: self.id,
            lead_no: self.lead_no,
            first_name: self.first_name,
            last_name: self.last_name,
            email: self.email,
            phone: self.phone,
            source: self.source,
            stage: self.stage,
            is_fsw: self.is_fsw,
            score: self.score,
            assigned_to: self.assigned_to,
            assignee_name: self.assignee_name,
            created_at: self.created_at,
        }
    }
}

fn required_name(raw: &str, label: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > 200 {
        return Err(invalid(format!("{label} is required.")));
    }
    Ok(value.to_owned())
}

fn required_email(raw: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() || !value.contains('@') || value.chars().count() > 320 {
        return Err(invalid("A valid email is required.".into()));
    }
    Ok(value.to_owned())
}

fn optional_phone(raw: &str) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > 40 {
        return Err(invalid("Phone is too long.".into()));
    }
    Ok(Some(value.to_owned()))
}

fn empty_as_none(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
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

fn optional_clear<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

fn is_foreign_key(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23503")
}

fn invalid(message: String) -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "invalid_request".into(),
            message,
        }),
    )
}

fn unauthorized() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(ErrorBody {
            error: "unauthorized".into(),
            message: "Sign in to continue.".into(),
        }),
    )
}

fn forbidden() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change leads.".into(),
        }),
    )
}

fn not_found() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Lead not found.".into(),
        }),
    )
}

fn unexpected() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody {
            error: "unexpected".into(),
            message: "Something went wrong.".into(),
        }),
    )
}
