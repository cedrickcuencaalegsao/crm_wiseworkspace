use std::{collections::HashMap, sync::Arc};

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};

use crate::ApiState;

use super::leads::{invalid, unexpected, ErrorBody};

const APPROVAL_DISCOUNT: i32 = 15;
const APPROVAL_PRICE: i64 = 15_000_000;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one).patch(update).put(update).delete(remove))
        .route("/{id}/sign", axum::routing::post(admin_sign))
}

#[derive(Deserialize)]
struct CreateProposal {
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    template: String,
    #[serde(default)]
    currency: String,
    #[serde(default)]
    price: i64,
    #[serde(default)]
    discount_pct: u32,
}

#[derive(Deserialize)]
struct ItemIn {
    #[serde(default)]
    name: String,
    #[serde(default)]
    amount: i64,
}

#[derive(Deserialize)]
struct PatchProposal {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    template: Option<String>,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    discount_pct: Option<u32>,
    #[serde(default)]
    items: Option<Vec<ItemIn>>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    decision: Option<String>,
    #[serde(default)]
    signature: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    save_version: bool,
}

#[derive(Clone, serde::Serialize)]
struct ItemBody {
    name: String,
    amount: i64,
}

#[derive(Clone, serde::Serialize)]
struct VersionBody {
    version: u32,
    note: String,
    at: String,
}

#[derive(Clone, serde::Serialize)]
struct CommentBody {
    id: String,
    author: String,
    body: String,
    at: String,
    /// True when the client asked for a revision with this comment.
    is_revision_request: bool,
    /// Proposal section the client asked to revise, if the request names one.
    section: Option<String>,
}

#[derive(sqlx::FromRow)]
struct SignatureJoinRow {
    proposal_id: String,
    #[sqlx(flatten)]
    signature: ProposalSignatureBody,
}

#[derive(Clone, serde::Serialize, sqlx::FromRow)]
struct ProposalSignatureBody {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
}

#[derive(Clone, serde::Serialize)]
struct ProposalBody {
    id: String,
    proposal_no: String,
    client_id: String,
    client_name: String,
    title: String,
    template: String,
    status: String,
    currency: String,
    price: i64,
    discount_pct: u32,
    items: Vec<ItemBody>,
    versions: Vec<VersionBody>,
    comments: Vec<CommentBody>,
    signature: String,
    approvals_needed: u8,
    approvals_done: u8,
    confirmed: bool,
    /// Set only on the approval response: "queued", "skipped_no_email", or null.
    approval_email_status: Option<String>,
    /// Lead this proposal belongs to, with its stored details. Null when not linked.
    lead: Option<ProposalLeadBody>,
    /// Electronic signatures the client recorded when approving this proposal.
    signatures: Vec<ProposalSignatureBody>,
}

/// A note (lead comment) or engagement logged on the linked lead.
#[derive(Clone, serde::Serialize)]
struct ProposalLeadNote {
    author: String,
    kind: String,
    body: String,
    at: String,
}

/// Lead data shown as part of the proposal content.
#[derive(Clone, serde::Serialize)]
struct ProposalLeadBody {
    id: String,
    lead_no: String,
    first_name: String,
    middle_name: String,
    last_name: String,
    email: String,
    phone: String,
    date_of_birth: String,
    nationality: String,
    residence: String,
    home_address: String,
    preferred_language: String,
    timezone: String,
    facebook: String,
    instagram: String,
    tiktok: String,
    linkedin: String,
    source: String,
    interest: String,
    inquiry_type: String,
    inquiry_other: String,
    destination: String,
    stage: String,
    status: String,
    is_fsw: bool,
    score: i32,
    assignee_name: String,
    created_by_name: String,
    client_no: String,
    partner_name: String,
    partner_kind: String,
    created_at: String,
    updated_at: String,
    notes: Vec<ProposalLeadNote>,
    engagements: Vec<ProposalLeadNote>,
}

#[derive(sqlx::FromRow)]
struct LeadLinkRow {
    proposal_id: String,
    id: String,
    lead_no: String,
    first_name: String,
    middle_name: String,
    last_name: String,
    email: String,
    phone: String,
    date_of_birth: String,
    nationality: String,
    residence: String,
    home_address: String,
    preferred_language: String,
    timezone: String,
    facebook: String,
    instagram: String,
    tiktok: String,
    linkedin: String,
    source: String,
    interest: String,
    inquiry_type: String,
    inquiry_other: String,
    destination: String,
    stage: String,
    status: String,
    is_fsw: bool,
    score: i32,
    assignee_name: String,
    created_by_name: String,
    client_no: String,
    partner_name: String,
    partner_kind: String,
    created_at: String,
    updated_at: String,
}

#[derive(sqlx::FromRow)]
struct LeadNoteRow {
    lead_id: String,
    author: String,
    kind: String,
    body: String,
    at: String,
}

#[derive(sqlx::FromRow)]
struct Head {
    id: String,
    proposal_no: String,
    client_id: String,
    client_name: String,
    title: String,
    template: String,
    status: String,
    currency: String,
    price: i64,
    discount_pct: i32,
    signature: String,
    version_id: Option<String>,
    approvals_done: i64,
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    version_id: String,
    name: String,
    amount: i64,
}

#[derive(sqlx::FromRow)]
struct VersionRow {
    proposal_id: String,
    version: i32,
    note: String,
    at: String,
}

#[derive(sqlx::FromRow)]
struct CommentRow {
    proposal_id: String,
    id: String,
    author: String,
    body: String,
    at: String,
    is_revision_request: bool,
    section: Option<String>,
}

struct Caller {
    staff_id: String,
    branch_id: String,
    role: String,
}

struct Stored {
    status: String,
    currency: String,
    price: i64,
    discount_pct: i32,
    title: String,
    template: String,
    signature: String,
    version_id: String,
    is_locked: bool,
}

/// Optional filters for the proposal list. The search term matches the proposal
/// number, title, client (or lead) name, template, and displayed status.
#[derive(Deserialize, Default)]
struct ListQuery {
    #[serde(default)]
    search: Option<String>,
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<ProposalBody>>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(like_pattern);
    let heads = load_heads(&state.db, &caller.branch_id, None, search.as_deref()).await?;
    Ok(Json(assemble(&state.db, heads).await?))
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ProposalBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id), None).await?;
    assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .map(Json)
        .ok_or_else(not_found)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateProposal>,
) -> Result<(StatusCode, Json<ProposalBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let title = required_title(&body.title)?;
    let template = label(&body.template, "Template")?;
    let currency = currency_code(&body.currency)?;
    if body.price <= 0 {
        return Err(invalid("Enter a valid amount.".into()));
    }
    let discount_pct = discount_pct(body.discount_pct)?;
    let client_id = client_in_branch(&state.db, &body.client_id, &caller.branch_id).await?;

    let mut created = None;
    for attempt in 0..2 {
        match insert_proposal(
            &state.db,
            &caller,
            &client_id,
            &title,
            &template,
            &currency,
            body.price,
            discount_pct,
        )
        .await
        {
            Ok(id) => {
                created = Some(id);
                break;
            }
            Err(error) if is_unique(&error) && attempt == 0 => continue,
            Err(error) if is_unique(&error) => {
                return Err(invalid("Could not allocate a proposal number.".into()));
            }
            Err(error) => {
                tracing::error!(%error, "proposal insert failed");
                return Err(unexpected());
            }
        }
    }
    let Some(id) = created else {
        return Err(unexpected());
    };
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id), None).await?;
    let body = assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(unexpected)?;
    Ok((StatusCode::CREATED, Json(body)))
}

async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchProposal>,
) -> Result<Json<ProposalBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    if body.decision.is_some() && !can_approve(&caller.role) {
        return Err(cannot_approve());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "proposal update transaction failed");
        unexpected()
    })?;
    let Some(mut stored) = lock_proposal(&mut tx, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    stored = apply_fields(&mut tx, &id, &stored, &body).await?;
    let mut approval_email_status = None;
    if let Some(status) = body.status.as_deref() {
        approval_email_status = apply_status(&mut tx, &caller, &id, &mut stored, status).await?;
    }
    let mut approval_email_status_decision = None;
    if let Some(decision) = body.decision.as_deref() {
        approval_email_status_decision =
            apply_decision(&mut tx, &caller, &id, &mut stored, decision).await?;
    }
    if approval_email_status_decision.is_some() {
        approval_email_status = approval_email_status_decision;
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "proposal update commit failed");
        unexpected()
    })?;
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id), None).await?;
    let mut proposal = assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(unexpected)?;
    proposal.approval_email_status = approval_email_status;
    Ok(Json(proposal))
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "proposal delete transaction failed");
        unexpected()
    })?;
    let found: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM proposals WHERE id = $1::uuid AND branch_id = $2::uuid FOR UPDATE",
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal delete lookup failed");
        unexpected()
    })?;
    if found.is_none() {
        return Err(not_found());
    }
    let linked: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(SELECT 1 FROM contracts WHERE proposal_id = $1::uuid)
            OR EXISTS(SELECT 1 FROM invoices WHERE proposal_id = $1::uuid)
            OR EXISTS(SELECT 1 FROM payments WHERE proposal_id = $1::uuid)
        "#,
    )
    .bind(&id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal link check failed");
        unexpected()
    })?;
    if linked {
        return Err(invalid(
            "This proposal is linked to a contract, invoice, or payment.".into(),
        ));
    }
    sqlx::query("SELECT set_config('app.current_user_id', $1, true)")
        .bind(&caller.staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal delete user context failed");
            unexpected()
        })?;
    sqlx::query("UPDATE proposals SET current_version_id = NULL WHERE id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal version unlink failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM proposal_approvals WHERE proposal_id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal approval delete failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM proposal_events WHERE proposal_id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal event delete failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM proposal_comments WHERE proposal_id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal comment delete failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM proposal_versions WHERE proposal_id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal version delete failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM proposals WHERE id = $1::uuid AND branch_id = $2::uuid")
        .bind(&id)
        .bind(&caller.branch_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal delete failed");
            unexpected()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "proposal delete commit failed");
        unexpected()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn insert_proposal(
    db: &PgPool,
    caller: &Caller,
    client_id: &str,
    title: &str,
    template: &str,
    currency: &str,
    price: i64,
    discount_pct: i32,
) -> Result<String, sqlx::Error> {
    let mut tx = db.begin().await?;
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(proposal_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM proposals
          WHERE proposal_no LIKE 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-%'
        )
        INSERT INTO proposals (
          proposal_no, client_id, branch_id, template_id, owner_id, status, currency, total_minor
        )
        SELECT 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               (SELECT id FROM proposal_templates WHERE name = $3 AND is_active LIMIT 1),
               $4::uuid,
               'draft',
               $5,
               $6
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(client_id)
    .bind(&caller.branch_id)
    .bind(template)
    .bind(&caller.staff_id)
    .bind(currency)
    .bind(price)
    .fetch_one(&mut *tx)
    .await?;
    let content = content_json(title, template, discount_pct, "", "Created from template.");
    let version_id: String = sqlx::query_scalar(
        r#"
        INSERT INTO proposal_versions (
          proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
          total_minor, currency, is_locked, created_by
        )
        VALUES ($1::uuid, 1, $2, $3, 0, 0, $3, $4, FALSE, $5::uuid)
        RETURNING id::text
        "#,
    )
    .bind(&id)
    .bind(&content)
    .bind(price)
    .bind(currency)
    .bind(&caller.staff_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO proposal_items (
          version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
        )
        VALUES ($1::uuid, 'fee', 'Professional fees', 1, $2, 0, 0)
        "#,
    )
    .bind(&version_id)
    .bind(price)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE proposals SET current_version_id = $2::uuid WHERE id = $1::uuid")
        .bind(&id)
        .bind(&version_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

async fn apply_fields(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
    stored: &Stored,
    body: &PatchProposal,
) -> Result<Stored, (StatusCode, Json<ErrorBody>)> {
    let title = match &body.title {
        Some(value) => required_title(value)?,
        None => stored.title.clone(),
    };
    let template = match &body.template {
        Some(value) => label(value, "Template")?,
        None => stored.template.clone(),
    };
    let currency = match &body.currency {
        Some(value) => currency_code(value)?,
        None => stored.currency.clone(),
    };
    let discount = match body.discount_pct {
        Some(value) => discount_pct(value)?,
        None => stored.discount_pct,
    };
    let signature = match &body.signature {
        Some(value) => label(value, "Signature")?,
        None => stored.signature.clone(),
    };
    let items = match &body.items {
        Some(rows) => Some(line_items(rows)?),
        None => None,
    };
    let changed = body.title.is_some()
        || body.template.is_some()
        || body.currency.is_some()
        || body.discount_pct.is_some()
        || body.items.is_some()
        || body.signature.is_some();
    if !changed && !body.save_version {
        return Ok(stored.clone());
    }
    let price = match &items {
        Some(rows) => rows.iter().map(|(_, amount)| *amount).sum(),
        None => stored.price,
    };
    let note = match body.note.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => "Updated".to_owned(),
    };
    let make_version = body.save_version || (stored.is_locked && changed);
    let version_id = if make_version {
        let version_no: i32 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(version_no), 0) + 1 FROM proposal_versions WHERE proposal_id = $1::uuid",
        )
        .bind(proposal_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal version number failed");
            unexpected()
        })?;
        let content = content_json(&title, &template, discount, &signature, &note);
        let new_id: String = sqlx::query_scalar(
            r#"
            INSERT INTO proposal_versions (
              proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
              total_minor, currency, is_locked, created_by
            )
            SELECT $1::uuid, $2,
                   $3 || COALESCE(
                     (SELECT jsonb_build_object('summary', old.content->'summary')
                      FROM proposal_versions old
                      WHERE old.id = $6::uuid AND old.content ? 'summary'),
                     '{}'::jsonb
                   ),
                   $4, 0, 0, $4, $5, FALSE, owner_id
            FROM proposals WHERE id = $1::uuid
            RETURNING id::text
            "#,
        )
        .bind(proposal_id)
        .bind(version_no)
        .bind(&content)
        .bind(price)
        .bind(&currency)
        .bind(&stored.version_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal version insert failed");
            unexpected()
        })?;
        if let Some(rows) = &items {
            insert_items(tx, &new_id, rows).await?;
        } else {
            sqlx::query(
                r#"
                INSERT INTO proposal_items (
                  version_id, kind, program_id, service_id, package_id, description,
                  quantity, unit_price_minor, discount_minor, sort_order
                )
                SELECT $1::uuid, kind, program_id, service_id, package_id, description,
                       quantity, unit_price_minor, discount_minor, sort_order
                FROM proposal_items WHERE version_id = $2::uuid
                "#,
            )
            .bind(&new_id)
            .bind(&stored.version_id)
            .execute(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal line copy failed");
                unexpected()
            })?;
        }
        sqlx::query("UPDATE proposals SET current_version_id = $2::uuid WHERE id = $1::uuid")
            .bind(proposal_id)
            .bind(&new_id)
            .execute(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal current version update failed");
                unexpected()
            })?;
        new_id
    } else {
        let content = serde_json::json!({
            "title": title,
            "template": template,
            "discount_pct": discount,
            "signature": signature,
        });
        let updated = sqlx::query(
            r#"
            UPDATE proposal_versions
            SET content = content || $2,
                subtotal_minor = $3,
                total_minor = $3,
                currency = $4
            WHERE id = $1::uuid AND is_locked = FALSE
            "#,
        )
        .bind(&stored.version_id)
        .bind(&content)
        .bind(price)
        .bind(&currency)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            if is_locked_edit(&error) {
                return invalid("This version is locked. Save a new version.".into());
            }
            tracing::error!(%error, "proposal version update failed");
            unexpected()
        })?;
        if updated.rows_affected() == 0 {
            return Err(invalid(
                "This version is locked. Save a new version.".into(),
            ));
        }
        if let Some(rows) = &items {
            sqlx::query("DELETE FROM proposal_items WHERE version_id = $1::uuid")
                .bind(&stored.version_id)
                .execute(&mut **tx)
                .await
                .map_err(|error| {
                    tracing::error!(%error, "proposal line replace failed");
                    unexpected()
                })?;
            insert_items(tx, &stored.version_id, rows).await?;
        }
        stored.version_id.clone()
    };
    sqlx::query("UPDATE proposals SET currency = $2, total_minor = $3 WHERE id = $1::uuid")
        .bind(proposal_id)
        .bind(&currency)
        .bind(price)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal total update failed");
            unexpected()
        })?;
    if body.template.is_some() {
        sqlx::query(
            r#"
            UPDATE proposals
            SET template_id = (
              SELECT id FROM proposal_templates WHERE name = $2 AND is_active LIMIT 1
            )
            WHERE id = $1::uuid
            "#,
        )
        .bind(proposal_id)
        .bind(&template)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal template update failed");
            unexpected()
        })?;
    }
    Ok(Stored {
        status: stored.status.clone(),
        currency,
        price,
        discount_pct: discount,
        title,
        template,
        signature,
        version_id,
        is_locked: false,
    })
}

async fn apply_status(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
    stored: &mut Stored,
    status: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let mut sent_email_status = None;
    let db_status = db_status(status)?;
    if db_status == "approved" {
        let done = approved_count(tx, proposal_id).await?;
        if done < i64::from(approvals_needed(stored.discount_pct, stored.price)) {
            return Err(invalid("This proposal still needs approval.".into()));
        }
    }
    match db_status {
        "pending_approval" => {
            ensure_approvals(
                tx,
                &caller.branch_id,
                proposal_id,
                &stored.version_id,
                stored,
            )
            .await?;
            set_status(tx, proposal_id, "pending_approval").await?;
        }
        "sent" => {
            sqlx::query(
                r#"
                UPDATE proposals
                SET status = 'sent', sent_at = COALESCE(sent_at, now())
                WHERE id = $1::uuid
                "#,
            )
            .bind(proposal_id)
            .execute(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal sent update failed");
                unexpected()
            })?;
            lock_version(tx, &stored.version_id).await?;
            insert_event(tx, caller, proposal_id, &stored.version_id, "sent").await?;
            stored.is_locked = true;
            // Marked sent: queue the client email (proposal_sent) in the same
            // transaction. Re-sending a revised proposal queues a fresh email
            // unless one for this proposal is still queued or running.
            sent_email_status = Some(queue_sent_email(tx, proposal_id).await?);
        }
        "viewed" => {
            set_status(tx, proposal_id, "viewed").await?;
            insert_event(tx, caller, proposal_id, &stored.version_id, "viewed").await?;
        }
        "accepted" => {
            sqlx::query(
                r#"
                UPDATE proposals
                SET status = 'accepted', accepted_at = COALESCE(accepted_at, now())
                WHERE id = $1::uuid
                "#,
            )
            .bind(proposal_id)
            .execute(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal accept update failed");
                unexpected()
            })?;
            insert_event(tx, caller, proposal_id, &stored.version_id, "accepted").await?;
        }
        "rejected" => {
            set_status(tx, proposal_id, "rejected").await?;
            reject_open_approvals(tx, proposal_id).await?;
        }
        other => set_status(tx, proposal_id, other).await?,
    }
    stored.status = db_status.to_owned();
    Ok(sent_email_status)
}

async fn apply_decision(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
    stored: &mut Stored,
    decision: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let prev_status = stored.status.clone();
    let mut approval_email_status = None;
    match decision.trim() {
        "approve" => {
            if stored.status == "rejected" {
                return Err(invalid(
                    "Start a new version before approving a rejected proposal.".into(),
                ));
            }
            ensure_approvals(
                tx,
                &caller.branch_id,
                proposal_id,
                &stored.version_id,
                stored,
            )
            .await?;
            sqlx::query(
                r#"
                UPDATE proposal_approvals
                SET status = 'approved', decided_at = now(), approver_id = $2::uuid
                WHERE id = (
                  SELECT id FROM proposal_approvals
                  WHERE proposal_id = $1::uuid AND status = 'pending'
                  ORDER BY level_no
                  LIMIT 1
                )
                "#,
            )
            .bind(proposal_id)
            .bind(&caller.staff_id)
            .execute(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal approve failed");
                unexpected()
            })?;
            let done = approved_count(tx, proposal_id).await?;
            let needed = i64::from(approvals_needed(stored.discount_pct, stored.price));
            if stored.status != "accepted" {
                let next = if done >= needed {
                    "approved"
                } else {
                    "pending_approval"
                };
                set_status(tx, proposal_id, next).await?;
                stored.status = next.to_owned();
            }
        }
        "reject" => {
            set_status(tx, proposal_id, "rejected").await?;
            reject_open_approvals(tx, proposal_id).await?;
            stored.status = "rejected".to_owned();
        }
        _ => return Err(invalid("Unknown decision.".into())),
    }
    // Final approval: queue the client email in the same transaction, so the job
    // exists only if the approval itself is committed. The worker sends it.
    if prev_status != "approved" && stored.status == "approved" {
        approval_email_status = Some(queue_approval_email(tx, proposal_id).await?);
    }
    Ok(approval_email_status)
}

/// Provisions an 'invited' client portal login for the proposal's client if one
/// does not exist yet (and the email is not already claimed by another portal
/// user), so the client can activate the portal from the emailed setup link.
/// The '!invited' password hash cannot verify, so the account stays locked
/// until the client chooses a password. Lead-only proposals (no client yet)
/// are skipped; conversion provisions the login instead.
async fn ensure_portal_login(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query(
        r#"
        INSERT INTO portal_users (client_id, email, password_hash, preferred_language, status)
        SELECT c.id, c.email, '!invited', c.preferred_language, 'invited'
        FROM proposals p
        JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid
          AND c.email IS NOT NULL
          AND trim(c.email::text) != ''
          AND NOT EXISTS (SELECT 1 FROM portal_users pu WHERE pu.client_id = c.id)
          AND NOT EXISTS (SELECT 1 FROM portal_users pu WHERE pu.email = c.email)
        "#,
    )
    .bind(proposal_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal portal user provision failed");
        unexpected()
    })?;
    Ok(())
}

/// Inserts a 'send_email' job ('proposal_sent') for a proposal marked sent, unless
/// the proposal has no client with an email or a job for this proposal is still
/// queued or running. A job that already succeeded does not block a new one, so a
/// revised or updated proposal that is sent again reaches the client again.
/// Returns "queued" or "skipped_no_email".
async fn queue_sent_email(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT COALESCE(p.client_id::text, ''), COALESCE(trim(c.email::text), '')
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid
        "#,
    )
    .bind(proposal_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal sent email client lookup failed");
        unexpected()
    })?;
    let (client_id, email) = row.unwrap_or_default();
    if client_id.is_empty() || email.is_empty() {
        tracing::info!(proposal_id, "sent email skipped: proposal has no client email yet");
        return Ok("skipped_no_email".to_owned());
    }
    ensure_portal_login(tx, proposal_id).await?;

    let existing: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM jobs
            WHERE queue = 'mail'
              AND kind = 'send_email'
              AND payload->>'event' = 'proposal_sent'
              AND payload->>'proposal_id' = $1
              AND status IN ('queued', 'running')
        )
        "#,
    )
    .bind(proposal_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal sent email job lookup failed");
        unexpected()
    })?;
    if !existing {
        sqlx::query(
            r#"
            INSERT INTO jobs (queue, kind, payload)
            VALUES (
                'mail',
                'send_email',
                jsonb_build_object(
                    'event', 'proposal_sent',
                    'proposal_id', $1::text,
                    'client_id', $2::text
                )
            )
            "#,
        )
        .bind(proposal_id)
        .bind(&client_id)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal sent email job insert failed");
            unexpected()
        })?;
    }
    Ok("queued".to_owned())
}

/// Inserts a 'send_email' job for the approved proposal unless the client has no
/// email or a job for this proposal is already queued, running or succeeded.
/// Returns "queued" or "skipped_no_email".
async fn queue_approval_email(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT COALESCE(p.client_id::text, ''), COALESCE(trim(c.email::text), '')
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid
        "#,
    )
    .bind(proposal_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal approval email client lookup failed");
        unexpected()
    })?;
    let (client_id, email) = row.unwrap_or_default();
    if email.is_empty() {
        tracing::info!(proposal_id, "approval email skipped: client has no email");
        return Ok("skipped_no_email".to_owned());
    }
    if !client_id.is_empty() {
        ensure_portal_login(tx, proposal_id).await?;
    }

    let existing: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM jobs
            WHERE queue = 'mail'
              AND kind = 'send_email'
              AND payload->>'event' = 'proposal_approved'
              AND payload->>'proposal_id' = $1
              AND status IN ('queued', 'running', 'succeeded')
        )
        "#,
    )
    .bind(proposal_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal approval email job lookup failed");
        unexpected()
    })?;
    if !existing {
        sqlx::query(
            r#"
            INSERT INTO jobs (queue, kind, payload)
            VALUES (
                'mail',
                'send_email',
                jsonb_build_object(
                    'event', 'proposal_approved',
                    'proposal_id', $1::text,
                    'client_id', $2::text
                )
            )
            "#,
        )
        .bind(proposal_id)
        .bind(&client_id)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal approval email job insert failed");
            unexpected()
        })?;
    }
    Ok("queued".to_owned())
}

async fn ensure_approvals(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
    proposal_id: &str,
    version_id: &str,
    stored: &Stored,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let needed = approvals_needed(stored.discount_pct, stored.price);
    let existing: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM proposal_approvals WHERE version_id = $1::uuid")
            .bind(version_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal approval count failed");
                unexpected()
            })?;
    if existing >= i64::from(needed) {
        return Ok(());
    }
    let approver = sales_manager_id(tx, branch_id).await?;
    for level in 1..=needed {
        sqlx::query(
            r#"
            INSERT INTO proposal_approvals (proposal_id, version_id, level_no, approver_id, status)
            VALUES ($1::uuid, $2::uuid, $3, $4::uuid, 'pending')
            ON CONFLICT (version_id, level_no) DO NOTHING
            "#,
        )
        .bind(proposal_id)
        .bind(version_id)
        .bind(i32::from(level))
        .bind(&approver)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal approval insert failed");
            unexpected()
        })?;
    }
    Ok(())
}

async fn sales_manager_id(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let id: Option<String> = sqlx::query_scalar(
        r#"
        SELECT s.id::text
        FROM staff_assignments a
        JOIN staff_users s ON s.id = a.staff_id
        JOIN roles r ON r.id = a.role_id AND r.code = 'sales_manager'
        WHERE a.branch_id = $1::uuid
        ORDER BY a.is_primary DESC, s.email
        LIMIT 1
        "#,
    )
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal approver lookup failed");
        unexpected()
    })?;
    id.ok_or_else(|| invalid("No sales manager is assigned to this branch.".into()))
}

async fn approved_count(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<i64, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM proposal_approvals WHERE proposal_id = $1::uuid AND status = 'approved'",
    )
    .bind(proposal_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal approved count failed");
        unexpected()
    })
}

async fn set_status(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
    status: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query("UPDATE proposals SET status = $2 WHERE id = $1::uuid")
        .bind(proposal_id)
        .bind(status)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal status update failed");
            unexpected()
        })?;
    Ok(())
}

async fn lock_version(
    tx: &mut Transaction<'_, Postgres>,
    version_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query(
        "UPDATE proposal_versions SET is_locked = TRUE WHERE id = $1::uuid AND is_locked = FALSE",
    )
    .bind(version_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal version lock failed");
        unexpected()
    })?;
    Ok(())
}

async fn insert_event(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
    version_id: &str,
    event_type: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query(
        r#"
        INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id)
        VALUES ($1::uuid, $2::uuid, $3, 'staff', $4::uuid)
        "#,
    )
    .bind(proposal_id)
    .bind(version_id)
    .bind(event_type)
    .bind(&caller.staff_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal event insert failed");
        unexpected()
    })?;
    Ok(())
}

async fn reject_open_approvals(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query(
        r#"
        UPDATE proposal_approvals
        SET status = 'rejected', decided_at = COALESCE(decided_at, now())
        WHERE proposal_id = $1::uuid AND status = 'pending'
        "#,
    )
    .bind(proposal_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal rejection update failed");
        unexpected()
    })?;
    Ok(())
}

async fn insert_items(
    tx: &mut Transaction<'_, Postgres>,
    version_id: &str,
    items: &[(String, i64)],
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    for (index, (name, amount)) in items.iter().enumerate() {
        sqlx::query(
            r#"
            INSERT INTO proposal_items (
              version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
            )
            VALUES ($1::uuid, 'fee', $2, 1, $3, 0, $4)
            "#,
        )
        .bind(version_id)
        .bind(name)
        .bind(amount)
        .bind(index as i32)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal line insert failed");
            unexpected()
        })?;
    }
    Ok(())
}

async fn lock_proposal(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<Stored>, (StatusCode, Json<ErrorBody>)> {
    let row: Option<(
        String,
        String,
        i64,
        i32,
        String,
        String,
        String,
        Option<String>,
        bool,
    )> = sqlx::query_as(
        r#"
        SELECT p.status,
               trim(p.currency),
               p.total_minor,
               COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0),
               COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no),
               COALESCE(NULLIF(v.content->>'template', ''), t.name, ''),
               COALESCE(v.content->>'signature', ''),
               v.id::text,
               COALESCE(v.is_locked, FALSE)
        FROM proposals p
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        LEFT JOIN proposal_templates t ON t.id = p.template_id
        WHERE p.id = $1::uuid AND p.branch_id = $2::uuid
        FOR UPDATE OF p
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal lock failed");
        unexpected()
    })?;
    let Some((
        status,
        currency,
        price,
        discount_pct,
        title,
        template,
        signature,
        version_id,
        is_locked,
    )) = row
    else {
        return Ok(None);
    };
    let Some(version_id) = version_id else {
        return Err(invalid("This proposal has no version.".into()));
    };
    Ok(Some(Stored {
        status,
        currency,
        price,
        discount_pct,
        title,
        template,
        signature,
        version_id,
        is_locked,
    }))
}

async fn load_heads(
    db: &PgPool,
    branch_id: &str,
    id: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<Head>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.proposal_no,
               COALESCE(p.client_id::text, '') AS client_id,
               COALESCE(NULLIF(trim(c.first_name || ' ' || c.last_name), ''),
                        trim(ld.first_name || ' ' || ld.last_name), '') AS client_name,
               COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) AS title,
               COALESCE(NULLIF(v.content->>'template', ''), t.name, '') AS template,
               p.status,
               trim(p.currency) AS currency,
               p.total_minor AS price,
               COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0) AS discount_pct,
               COALESCE(v.content->>'signature', '') AS signature,
               v.id::text AS version_id,
               (
                 SELECT COUNT(*)
                 FROM proposal_approvals a
                 WHERE a.proposal_id = p.id AND a.status = 'approved'
               ) AS approvals_done
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        LEFT JOIN leads ld ON ld.id = p.lead_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        LEFT JOIN proposal_templates t ON t.id = p.template_id
        WHERE p.branch_id = $1::uuid
          AND ($2::text IS NULL OR p.id::text = $2)
          AND (
            $3::text IS NULL
            OR p.proposal_no ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(trim(c.first_name || ' ' || c.last_name), ''),
                        trim(ld.first_name || ' ' || ld.last_name), '') ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(v.content->>'template', ''), t.name, '') ILIKE $3 ESCAPE '\'
            OR (CASE p.status
                  WHEN 'pending_approval' THEN 'pending'
                  WHEN 'accepted' THEN 'confirmed'
                  WHEN 'negotiation' THEN 'revision'
                  ELSE p.status
                END) ILIKE $3 ESCAPE '\'
          )
        ORDER BY p.created_at DESC, p.id DESC
        "#,
    )
    .bind(branch_id)
    .bind(id)
    .bind(search)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal list failed");
        unexpected()
    })
}

async fn assemble(
    db: &PgPool,
    heads: Vec<Head>,
) -> Result<Vec<ProposalBody>, (StatusCode, Json<ErrorBody>)> {
    if heads.is_empty() {
        return Ok(Vec::new());
    }
    let proposal_ids: Vec<String> = heads.iter().map(|head| head.id.clone()).collect();
    let version_ids: Vec<String> = heads
        .iter()
        .filter_map(|head| head.version_id.clone())
        .collect();
    let items: Vec<ItemRow> = sqlx::query_as(
        r#"
        SELECT version_id::text AS version_id,
               description AS name,
               (unit_price_minor * quantity - discount_minor) AS amount
        FROM proposal_items
        WHERE version_id::text = ANY($1::text[])
        ORDER BY sort_order, id
        "#,
    )
    .bind(&version_ids)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal items failed");
        unexpected()
    })?;
    let versions: Vec<VersionRow> = sqlx::query_as(
        r#"
        SELECT proposal_id::text AS proposal_id,
               version_no AS version,
               COALESCE(NULLIF(content->>'note', ''), NULLIF(content->>'title', ''), '') AS note,
               to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at
        FROM proposal_versions
        WHERE proposal_id::text = ANY($1::text[])
        ORDER BY version_no
        "#,
    )
    .bind(&proposal_ids)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal versions failed");
        unexpected()
    })?;
    let comments: Vec<CommentRow> = sqlx::query_as(
        r#"
        SELECT c.proposal_id::text AS proposal_id,
               c.id::text AS id,
               CASE
                 WHEN c.author_type = 'staff' THEN COALESCE(trim(u.first_name || ' ' || u.last_name), 'Staff')
                 ELSE 'Portal'
               END AS author,
               c.body,
               to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at,
               c.is_revision_request,
               c.section
        FROM proposal_comments c
        LEFT JOIN staff_users u ON c.author_type = 'staff' AND u.id = c.author_id
        WHERE c.proposal_id::text = ANY($1::text[])
        ORDER BY c.created_at, c.id
        "#,
    )
    .bind(&proposal_ids)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal comments failed");
        unexpected()
    })?;

    let mut leads_by_proposal = load_proposal_leads(db, &proposal_ids).await?;

    let mut items_by_version: HashMap<String, Vec<ItemBody>> = HashMap::new();
    for row in items {
        items_by_version
            .entry(row.version_id)
            .or_default()
            .push(ItemBody {
                name: row.name,
                amount: row.amount,
            });
    }
    let mut versions_by_proposal: HashMap<String, Vec<VersionBody>> = HashMap::new();
    for row in versions {
        versions_by_proposal
            .entry(row.proposal_id)
            .or_default()
            .push(VersionBody {
                version: row.version.max(0) as u32,
                note: row.note,
                at: row.at,
            });
    }
    let signature_rows: Vec<(String, ProposalSignatureBody)> = sqlx::query_as(
        r#"
        SELECT proposal_id::text AS proposal_id,
               id::text AS id,
               signer_type,
               signer_name,
               signature_data,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               evidence_hash
        FROM proposal_signatures
        WHERE proposal_id::text = ANY($1::text[])
        ORDER BY signed_at ASC
        "#,
    )
    .bind(&proposal_ids)
    .fetch_all(db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|row: SignatureJoinRow| (row.proposal_id, row.signature))
    .collect();
    let mut signatures_by_proposal: HashMap<String, Vec<ProposalSignatureBody>> = HashMap::new();
    for (proposal_id, signature) in signature_rows {
        signatures_by_proposal.entry(proposal_id).or_default().push(signature);
    }

    let mut comments_by_proposal: HashMap<String, Vec<CommentBody>> = HashMap::new();
    for row in comments {
        comments_by_proposal
            .entry(row.proposal_id)
            .or_default()
            .push(CommentBody {
                id: row.id,
                author: row.author,
                body: row.body,
                at: row.at,
                is_revision_request: row.is_revision_request,
                section: row.section,
            });
    }

    Ok(heads
        .into_iter()
        .map(|head| {
            let discount = head.discount_pct.clamp(0, 100) as u32;
            let needed = approvals_needed(discount as i32, head.price);
            let done = head.approvals_done.clamp(0, 255) as u8;
            let confirmed = head.status == "accepted";
            ProposalBody {
                items: head
                    .version_id
                    .as_ref()
                    .and_then(|id| items_by_version.get(id).cloned())
                    .unwrap_or_default(),
                versions: versions_by_proposal
                    .get(&head.id)
                    .cloned()
                    .unwrap_or_default(),
                comments: comments_by_proposal
                    .get(&head.id)
                    .cloned()
                    .unwrap_or_default(),
                id: head.id.clone(),
                proposal_no: head.proposal_no,
                client_id: head.client_id,
                client_name: head.client_name,
                title: head.title,
                template: head.template,
                status: ui_status(&head.status),
                currency: head.currency,
                price: head.price,
                discount_pct: discount,
                signature: head.signature,
                approvals_needed: needed,
                approvals_done: done,
                confirmed,
                approval_email_status: None,
                lead: leads_by_proposal.remove(&head.id),
                signatures: signatures_by_proposal.remove(&head.id).unwrap_or_default(),
            }
        })
        .collect())
}

/// Loads the lead each proposal belongs to: proposals.lead_id first, otherwise
/// the lead behind the proposal's client (clients.lead_id or leads.converted_client_id).
async fn load_proposal_leads(
    db: &PgPool,
    proposal_ids: &[String],
) -> Result<HashMap<String, ProposalLeadBody>, (StatusCode, Json<ErrorBody>)> {
    let rows: Vec<LeadLinkRow> = sqlx::query_as(
        r#"
        SELECT p.id::text AS proposal_id,
               l.id::text AS id,
               l.lead_no,
               l.first_name,
               COALESCE(l.middle_name, '') AS middle_name,
               l.last_name,
               COALESCE(l.email::text, '') AS email,
               COALESCE(l.phone, '') AS phone,
               COALESCE(to_char(l.date_of_birth, 'YYYY-MM-DD'), '') AS date_of_birth,
               COALESCE(nat.name, '') AS nationality,
               COALESCE(res.name, '') AS residence,
               COALESCE(l.home_address, '') AS home_address,
               COALESCE(l.preferred_language, '') AS preferred_language,
               COALESCE(l.timezone, '') AS timezone,
               COALESCE(l.social_media->>'facebook', '') AS facebook,
               COALESCE(l.social_media->>'instagram', '') AS instagram,
               COALESCE(l.social_media->>'tiktok', '') AS tiktok,
               COALESCE(l.social_media->>'linkedin', '') AS linkedin,
               COALESCE(src.name, '') AS source,
               COALESCE(l.interest, '') AS interest,
               COALESCE(l.inquiry_type, '') AS inquiry_type,
               COALESCE(l.inquiry_other, '') AS inquiry_other,
               COALESCE(dst.name, '') AS destination,
               COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
               l.status,
               l.is_fsw,
               l.rank_score AS score,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
               COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
               COALESCE(c.client_no, '') AS client_no,
               COALESCE(partner.name, '') AS partner_name,
               COALESCE(partner.kind, '') AS partner_kind,
               to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS created_at,
               to_char(l.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS updated_at
        FROM proposals p
        JOIN leads l ON l.branch_id = p.branch_id
          AND l.id = COALESCE(
                p.lead_id,
                (SELECT cl.lead_id FROM clients cl WHERE cl.id = p.client_id),
                (SELECT l2.id FROM leads l2
                  WHERE l2.converted_client_id = p.client_id
                  ORDER BY l2.created_at DESC LIMIT 1)
              )
        LEFT JOIN lead_sources src ON src.id = l.source_id
        LEFT JOIN partner_institutions partner ON partner.id = l.partner_institution_id
        LEFT JOIN stages st ON st.id = l.stage_id
        LEFT JOIN staff_users u ON u.id = l.assigned_to
        LEFT JOIN staff_users creator ON creator.id = l.created_by
        LEFT JOIN countries nat ON nat.id = l.nationality_country_id
        LEFT JOIN countries res ON res.id = l.residence_country_id
        LEFT JOIN countries dst ON dst.id = l.destination_country_id
        LEFT JOIN clients c ON c.id = l.converted_client_id
        WHERE p.id::text = ANY($1::text[])
        "#,
    )
    .bind(proposal_ids)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal lead read failed");
        unexpected()
    })?;
    if rows.is_empty() {
        return Ok(HashMap::new());
    }
    let lead_ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    let notes: Vec<LeadNoteRow> = sqlx::query_as(
        r#"
        SELECT c.lead_id::text AS lead_id,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS author,
               '' AS kind,
               c.body,
               to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at
        FROM lead_comments c
        LEFT JOIN staff_users u ON u.id = c.author_id
        WHERE c.lead_id::text = ANY($1::text[])
        ORDER BY c.created_at DESC, c.id DESC
        "#,
    )
    .bind(&lead_ids)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal lead notes read failed");
        unexpected()
    })?;
    let engagements: Vec<LeadNoteRow> = sqlx::query_as(
        r#"
        SELECT e.lead_id::text AS lead_id,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS author,
               e.kind,
               e.summary AS body,
               to_char(e.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at
        FROM lead_engagements e
        LEFT JOIN staff_users u ON u.id = e.staff_id
        WHERE e.lead_id::text = ANY($1::text[])
        ORDER BY e.occurred_at DESC, e.id DESC
        "#,
    )
    .bind(&lead_ids)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal lead engagements read failed");
        unexpected()
    })?;
    let mut notes_by_lead: HashMap<String, Vec<ProposalLeadNote>> = HashMap::new();
    for row in notes {
        notes_by_lead
            .entry(row.lead_id)
            .or_default()
            .push(ProposalLeadNote {
                author: row.author,
                kind: row.kind,
                body: row.body,
                at: row.at,
            });
    }
    let mut engagements_by_lead: HashMap<String, Vec<ProposalLeadNote>> = HashMap::new();
    for row in engagements {
        engagements_by_lead
            .entry(row.lead_id)
            .or_default()
            .push(ProposalLeadNote {
                author: row.author,
                kind: row.kind,
                body: row.body,
                at: row.at,
            });
    }
    Ok(rows
        .into_iter()
        .map(|row| {
            let lead = ProposalLeadBody {
                notes: notes_by_lead.get(&row.id).cloned().unwrap_or_default(),
                engagements: engagements_by_lead.get(&row.id).cloned().unwrap_or_default(),
                id: row.id,
                lead_no: row.lead_no,
                first_name: row.first_name,
                middle_name: row.middle_name,
                last_name: row.last_name,
                email: row.email,
                phone: row.phone,
                date_of_birth: row.date_of_birth,
                nationality: row.nationality,
                residence: row.residence,
                home_address: row.home_address,
                preferred_language: row.preferred_language,
                timezone: row.timezone,
                facebook: row.facebook,
                instagram: row.instagram,
                tiktok: row.tiktok,
                linkedin: row.linkedin,
                source: row.source,
                interest: row.interest,
                inquiry_type: row.inquiry_type,
                inquiry_other: row.inquiry_other,
                destination: row.destination,
                stage: row.stage,
                status: row.status,
                is_fsw: row.is_fsw,
                score: row.score,
                assignee_name: row.assignee_name,
                created_by_name: row.created_by_name,
                client_no: row.client_no,
                partner_name: row.partner_name,
                partner_kind: row.partner_kind,
                created_at: row.created_at,
                updated_at: row.updated_at,
            };
            (row.proposal_id, lead)
        })
        .collect())
}

async fn client_in_branch(
    db: &PgPool,
    raw: &str,
    branch_id: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let Some(id) = uuid_id(raw) else {
        return Err(invalid("Choose a client.".into()));
    };
    let found: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM clients WHERE id = $1::uuid AND branch_id = $2::uuid",
    )
    .bind(&id)
    .bind(branch_id)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal client lookup failed");
        unexpected()
    })?;
    found.ok_or_else(|| invalid("Unknown client.".into()))
}

async fn authorize(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<Caller, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff_id = identity.staff_id.to_string();
    let row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT a.branch_id::text, r.code::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
          AND r.code IN (
            'admin', 'sales_manager', 'case_officer', 'accountant', 'accounting_manager',
            'marketing_manager', 'marketing_officer'
          )
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'sales_manager' THEN 1
                   WHEN 'accounting_manager' THEN 2
                   WHEN 'marketing_manager' THEN 3
                   WHEN 'case_officer' THEN 4
                   WHEN 'marketing_officer' THEN 5
                   ELSE 6
                 END,
                 a.is_primary DESC
        LIMIT 1
        "#,
    )
    .bind(&staff_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal role lookup failed");
        unexpected()
    })?;
    let Some((branch_id, role)) = row else {
        return Err(cannot_view());
    };
    Ok(Caller {
        staff_id,
        branch_id,
        role,
    })
}

fn can_write(role: &str) -> bool {
    matches!(
        role,
        "admin" | "sales_manager" | "case_officer" | "marketing_manager" | "marketing_officer"
    )
}

fn can_approve(role: &str) -> bool {
    matches!(role, "admin" | "sales_manager")
}

fn approvals_needed(discount_pct: i32, price: i64) -> u8 {
    if discount_pct >= APPROVAL_DISCOUNT || price >= APPROVAL_PRICE {
        2
    } else {
        1
    }
}

fn content_json(
    title: &str,
    template: &str,
    discount_pct: i32,
    signature: &str,
    note: &str,
) -> serde_json::Value {
    serde_json::json!({
        "title": title,
        "template": template,
        "discount_pct": discount_pct,
        "signature": signature,
        "note": note,
    })
}

/// Wraps a search term for a case-insensitive partial ILIKE match, escaping
/// the LIKE wildcards so percent, underscore, and backslash match literally.
fn like_pattern(term: &str) -> String {
    let mut out = String::with_capacity(term.len() + 2);
    out.push('%');
    for ch in term.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

fn ui_status(status: &str) -> String {
    match status {
        "pending_approval" => "pending".to_owned(),
        "accepted" => "confirmed".to_owned(),
        "negotiation" => "revision".to_owned(),
        other => other.to_owned(),
    }
}

fn db_status(status: &str) -> Result<&'static str, (StatusCode, Json<ErrorBody>)> {
    match status.trim() {
        "draft" => Ok("draft"),
        "pending" => Ok("pending_approval"),
        "approved" => Ok("approved"),
        "sent" => Ok("sent"),
        "viewed" => Ok("viewed"),
        "confirmed" => Ok("accepted"),
        "rejected" => Ok("rejected"),
        "revision" => Ok("negotiation"),
        "expired" => Ok("expired"),
        _ => Err(invalid("Unknown proposal status.".into())),
    }
}

fn required_title(value: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = value.trim();
    if value.is_empty() {
        return Err(invalid("Enter a title.".into()));
    }
    if value.chars().count() > 200 {
        return Err(invalid("Title must be 200 characters or fewer.".into()));
    }
    Ok(value.to_owned())
}

fn label(value: &str, field: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = value.trim();
    if value.chars().count() > 200 {
        return Err(invalid(format!("{field} must be 200 characters or fewer.")));
    }
    Ok(value.to_owned())
}

fn currency_code(value: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = value.trim().to_ascii_uppercase();
    if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(invalid("Choose a currency.".into()));
    }
    Ok(value)
}

fn discount_pct(value: u32) -> Result<i32, (StatusCode, Json<ErrorBody>)> {
    if value > 100 {
        return Err(invalid("Discount must be between 0 and 100.".into()));
    }
    Ok(value as i32)
}

fn line_items(rows: &[ItemIn]) -> Result<Vec<(String, i64)>, (StatusCode, Json<ErrorBody>)> {
    if rows.is_empty() {
        return Err(invalid("Add at least one line.".into()));
    }
    let mut items = Vec::with_capacity(rows.len());
    let mut total: i64 = 0;
    for row in rows {
        let name = required_title(&row.name).map_err(|_| invalid("Enter a line name.".into()))?;
        if row.amount <= 0 {
            return Err(invalid("Enter a line amount.".into()));
        }
        total = total
            .checked_add(row.amount)
            .ok_or_else(|| invalid("The proposal total is too large.".into()))?;
        items.push((name, row.amount));
    }
    if total <= 0 {
        return Err(invalid("Enter a valid amount.".into()));
    }
    Ok(items)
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

fn uuid_id(raw: &str) -> Option<String> {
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

fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

fn is_locked_edit(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|db| db.message().contains("locked proposal versions"))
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

fn cannot_view() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot view proposals.".into(),
        }),
    )
}

fn cannot_change() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change proposals.".into(),
        }),
    )
}

fn cannot_approve() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot approve proposals.".into(),
        }),
    )
}

fn not_found() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Proposal not found.".into(),
        }),
    )
}

impl Stored {
    fn clone(&self) -> Self {
        Self {
            status: self.status.clone(),
            currency: self.currency.clone(),
            price: self.price,
            discount_pct: self.discount_pct,
            title: self.title.clone(),
            template: self.template.clone(),
            signature: self.signature.clone(),
            version_id: self.version_id.clone(),
            is_locked: self.is_locked,
        }
    }
}

// ---------------------------------------------------------------------------
// Lead profile proposal: GET/PUT /api/leads/{id}/proposal
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub(super) struct LeadProposalIn {
    #[serde(default)]
    title: String,
    #[serde(default)]
    template: String,
    #[serde(default)]
    currency: String,
    /// Amount in minor units (for example centavos).
    #[serde(default)]
    price: i64,
    #[serde(default)]
    discount_pct: u32,
    #[serde(default)]
    summary: String,
    /// True saves the proposal and submits it for internal approval.
    #[serde(default)]
    submit: bool,
    /// True saves only the summary / notes and keeps the proposal's status.
    #[serde(default)]
    notes_only: bool,
}

#[derive(serde::Serialize)]
pub(super) struct LeadProposalBody {
    id: String,
    proposal_no: String,
    lead_id: String,
    client_id: String,
    title: String,
    template: String,
    /// UI status: draft, pending, approved, sent, viewed, revision, confirmed, rejected, expired.
    status: String,
    currency: String,
    price: i64,
    discount_pct: i32,
    summary: String,
    approvals_needed: u8,
    approvals_done: i64,
    updated_at: String,
}

#[derive(sqlx::FromRow)]
struct LeadProposalRow {
    id: String,
    proposal_no: String,
    lead_id: String,
    client_id: String,
    title: String,
    template: String,
    status: String,
    currency: String,
    price: i64,
    discount_pct: i32,
    summary: String,
    approvals_done: i64,
    updated_at: String,
}

const LEAD_PROPOSAL_SQL: &str = r#"
SELECT p.id::text AS id,
       p.proposal_no,
       COALESCE(p.lead_id::text, '') AS lead_id,
       COALESCE(p.client_id::text, '') AS client_id,
       COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) AS title,
       COALESCE(NULLIF(v.content->>'template', ''), t.name, '') AS template,
       p.status,
       trim(p.currency) AS currency,
       p.total_minor AS price,
       COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0) AS discount_pct,
       COALESCE(v.content->>'summary', '') AS summary,
       (
         SELECT COUNT(*)
         FROM proposal_approvals a
         WHERE a.proposal_id = p.id AND a.status = 'approved'
       ) AS approvals_done,
       to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
FROM proposals p
LEFT JOIN proposal_versions v ON v.id = p.current_version_id
LEFT JOIN proposal_templates t ON t.id = p.template_id
WHERE p.branch_id = $1::uuid
  AND (
    p.lead_id = $2::uuid
    OR p.client_id IN (
      SELECT c.id FROM clients c WHERE c.lead_id = $2::uuid
      UNION
      SELECT l.converted_client_id FROM leads l
      WHERE l.id = $2::uuid AND l.converted_client_id IS NOT NULL
    )
  )
ORDER BY (p.lead_id = $2::uuid) DESC NULLS LAST, p.created_at DESC, p.id DESC
LIMIT 1
"#;

async fn load_lead_proposal(
    db: &PgPool,
    branch_id: &str,
    lead_id: &str,
) -> Result<Option<LeadProposalBody>, (StatusCode, Json<ErrorBody>)> {
    let row: Option<LeadProposalRow> = sqlx::query_as(LEAD_PROPOSAL_SQL)
        .bind(branch_id)
        .bind(lead_id)
        .fetch_optional(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead proposal read failed");
            unexpected()
        })?;
    Ok(row.map(|row| LeadProposalBody {
        approvals_needed: approvals_needed(row.discount_pct, row.price),
        id: row.id,
        proposal_no: row.proposal_no,
        lead_id: row.lead_id,
        client_id: row.client_id,
        title: row.title,
        template: row.template,
        status: ui_status(&row.status),
        currency: row.currency,
        price: row.price,
        discount_pct: row.discount_pct,
        summary: row.summary,
        approvals_done: row.approvals_done,
        updated_at: row.updated_at,
    }))
}

/// True when the lead is in the caller's branch.
async fn lead_branch(
    db: &PgPool,
    lead_id: &str,
    branch_id: &str,
) -> Result<bool, (StatusCode, Json<ErrorBody>)> {
    let found: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid")
            .bind(lead_id)
            .bind(branch_id)
            .fetch_optional(db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead proposal lead lookup failed");
                unexpected()
            })?;
    Ok(found.is_some())
}

fn lead_not_found() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Lead not found.".into(),
        }),
    )
}

/// Proposal linked to a lead, or null when the lead has none yet.
pub(super) async fn lead_proposal(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Option<LeadProposalBody>>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(lead_not_found());
    };
    if !lead_branch(&state.db, &id, &caller.branch_id).await? {
        return Err(lead_not_found());
    }
    Ok(Json(
        load_lead_proposal(&state.db, &caller.branch_id, &id).await?,
    ))
}

fn summary_text(raw: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.chars().count() > 4000 {
        return Err(invalid("Summary must be 4000 characters or fewer.".into()));
    }
    Ok(value.to_owned())
}

/// Creates or updates the lead's proposal. With submit, moves it to pending approval.
pub(super) async fn save_lead_proposal(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<LeadProposalIn>,
) -> Result<Json<LeadProposalBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(lead_not_found());
    };
    if !lead_branch(&state.db, &id, &caller.branch_id).await? {
        return Err(lead_not_found());
    }
    if body.notes_only {
        if body.submit {
            return Err(invalid(
                "Save the notes or submit the proposal, not both at once.".into(),
            ));
        }
        let summary = summary_text(&body.summary)?;
        let Some(current) = load_lead_proposal(&state.db, &caller.branch_id, &id).await? else {
            return Err(not_found());
        };
        save_lead_proposal_notes(&state.db, &caller, &current.id, &summary).await?;
        return load_lead_proposal(&state.db, &caller.branch_id, &id)
            .await?
            .map(Json)
            .ok_or_else(unexpected);
    }

    let title = required_title(&body.title)?;
    let template = label(&body.template, "Service")?;
    let currency = currency_code(if body.currency.trim().is_empty() {
        "PHP"
    } else {
        &body.currency
    })?;
    let discount = discount_pct(body.discount_pct)?;
    let summary = summary_text(&body.summary)?;
    if body.price < 0 {
        return Err(invalid("Enter a valid amount.".into()));
    }
    if body.submit && body.price <= 0 {
        return Err(invalid(
            "Enter the proposal amount before submitting for approval.".into(),
        ));
    }

    let existing = load_lead_proposal(&state.db, &caller.branch_id, &id).await?;
    let proposal_id = match existing {
        Some(current) => {
            if matches!(
                current.status.as_str(),
                "approved" | "sent" | "viewed" | "confirmed"
            ) {
                return Err(invalid(
                    "This proposal is already approved and can no longer be edited here.".into(),
                ));
            }
            let pending_notes_only = current.status == "pending"
                && !body.submit
                && current.title.trim() == title
                && current.template == template
                && current.currency == currency
                && current.price == body.price
                && current.discount_pct == discount;
            if pending_notes_only {
                save_lead_proposal_notes(&state.db, &caller, &current.id, &summary).await?;
            } else {
                update_lead_proposal(
                    &state.db,
                    &caller,
                    &current.id,
                    &title,
                    &template,
                    &currency,
                    body.price,
                    discount,
                    &summary,
                )
                .await?;
            }
            current.id
        }
        None => {
            insert_lead_proposal(
                &state.db, &caller, &id, &title, &template, &currency, body.price, discount,
                &summary,
            )
            .await?
        }
    };

    if body.submit {
        let mut tx = state.db.begin().await.map_err(|error| {
            tracing::error!(%error, "lead proposal submit transaction failed");
            unexpected()
        })?;
        let Some(mut stored) = lock_proposal(&mut tx, &proposal_id, &caller.branch_id).await?
        else {
            return Err(not_found());
        };
        apply_status(&mut tx, &caller, &proposal_id, &mut stored, "pending").await?;
        // Submitting the proposal for internal approval moves a New or Contacted
        // lead to "Under Internal Review" (stage code stays 'qualified') and logs
        // the stage change to audit_logs so it appears in the lead Activity timeline.
        let prev_stage: Option<String> = sqlx::query_scalar(
            "SELECT COALESCE(st.name, initcap(l.status))
             FROM leads l
             LEFT JOIN stages st ON st.id = l.stage_id
             WHERE l.id = $1::uuid
               AND l.branch_id = $2::uuid
               AND l.status IN ('new', 'contacted')
             FOR UPDATE OF l",
        )
        .bind(&id)
        .bind(&caller.branch_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead stage read before proposal submit failed");
            unexpected()
        })?;
        if let Some(from_stage) = prev_stage {
            sqlx::query(
                "UPDATE leads
                 SET status = 'qualified',
                     stage_id = (SELECT id FROM stages WHERE scope = 'lead' AND code = 'qualified')
                 WHERE id = $1::uuid
                   AND branch_id = $2::uuid",
            )
            .bind(&id)
            .bind(&caller.branch_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead stage update after proposal submit failed");
                unexpected()
            })?;
            let meta = serde_json::to_string(&serde_json::json!({
                "reason": "Proposal submitted for internal approval",
                "changes": { "stage": { "from": from_stage, "to": "Under Internal Review" } },
            }))
            .unwrap_or_else(|_| "{}".to_owned());
            sqlx::query(
                "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
                 VALUES ('staff', $1::uuid, 'updated', 'lead', $2::uuid, $3::uuid, $4::jsonb)",
            )
            .bind(&caller.staff_id)
            .bind(&id)
            .bind(&caller.branch_id)
            .bind(meta)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead stage audit after proposal submit failed");
                unexpected()
            })?;
        }
        tx.commit().await.map_err(|error| {
            tracing::error!(%error, "lead proposal submit commit failed");
            unexpected()
        })?;
    }

    load_lead_proposal(&state.db, &caller.branch_id, &id)
        .await?
        .map(Json)
        .ok_or_else(unexpected)
}

#[allow(clippy::too_many_arguments)]
async fn insert_lead_proposal(
    db: &PgPool,
    caller: &Caller,
    lead_id: &str,
    title: &str,
    template: &str,
    currency: &str,
    price: i64,
    discount_pct: i32,
    summary: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let failed = |error: sqlx::Error, what: &str| {
        tracing::error!(%error, "lead proposal {what} failed");
        unexpected()
    };
    let mut tx = db
        .begin()
        .await
        .map_err(|error| failed(error, "transaction"))?;
    let client_id: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM clients WHERE lead_id = $1::uuid
         UNION
         SELECT converted_client_id::text FROM leads
         WHERE id = $1::uuid AND converted_client_id IS NOT NULL
         LIMIT 1",
    )
    .bind(lead_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| failed(error, "client lookup"))?;
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(proposal_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM proposals
          WHERE proposal_no LIKE 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-%'
        )
        INSERT INTO proposals (
          proposal_no, client_id, lead_id, branch_id, template_id, owner_id, status, currency, total_minor
        )
        SELECT 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               $3::uuid,
               (SELECT id FROM proposal_templates WHERE name = $4 AND is_active LIMIT 1),
               $5::uuid,
               'draft',
               $6,
               $7
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(&client_id)
    .bind(lead_id)
    .bind(&caller.branch_id)
    .bind(template)
    .bind(&caller.staff_id)
    .bind(currency)
    .bind(price)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        if is_unique(&error) {
            invalid("Could not save the proposal. Try again.".into())
        } else {
            failed(error, "insert")
        }
    })?;
    let mut content = content_json(
        title,
        template,
        discount_pct,
        "",
        "Created from lead profile.",
    );
    content["summary"] = serde_json::Value::String(summary.to_owned());
    let version_id: String = sqlx::query_scalar(
        r#"
        INSERT INTO proposal_versions (
          proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
          total_minor, currency, is_locked, created_by
        )
        VALUES ($1::uuid, 1, $2, $3, 0, 0, $3, $4, FALSE, $5::uuid)
        RETURNING id::text
        "#,
    )
    .bind(&id)
    .bind(&content)
    .bind(price)
    .bind(currency)
    .bind(&caller.staff_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| failed(error, "version insert"))?;
    sqlx::query(
        r#"
        INSERT INTO proposal_items (
          version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
        )
        VALUES ($1::uuid, 'fee', $2, 1, $3, 0, 0)
        "#,
    )
    .bind(&version_id)
    .bind(if template.is_empty() { title } else { template })
    .bind(price)
    .execute(&mut *tx)
    .await
    .map_err(|error| failed(error, "line insert"))?;
    sqlx::query("UPDATE proposals SET current_version_id = $2::uuid WHERE id = $1::uuid")
        .bind(&id)
        .bind(&version_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| failed(error, "version link"))?;
    tx.commit().await.map_err(|error| failed(error, "commit"))?;
    Ok(id)
}

/// Saves only the Summary / notes of the current version. Price, approvals,
/// version and status stay as they are, so a pending proposal remains in review.
async fn save_lead_proposal_notes(
    db: &PgPool,
    caller: &Caller,
    proposal_id: &str,
    summary: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let failed = |error: sqlx::Error, what: &str| {
        if is_locked_edit(&error) {
            return invalid("This proposal version is locked.".into());
        }
        tracing::error!(%error, "lead proposal notes {what} failed");
        unexpected()
    };
    let mut tx = db
        .begin()
        .await
        .map_err(|error: sqlx::Error| failed(error, "transaction"))?;
    let Some(stored) = lock_proposal(&mut tx, proposal_id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    if matches!(stored.status.as_str(), "approved" | "sent" | "viewed" | "accepted") {
        return Err(invalid(
            "This proposal is already approved and can no longer be edited here.".into(),
        ));
    }
    if stored.is_locked {
        return Err(invalid("This proposal version is locked.".into()));
    }
    let previous: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(content->>'summary', '') FROM proposal_versions
         WHERE id = $1::uuid AND proposal_id = $2::uuid
         FOR UPDATE",
    )
    .bind(&stored.version_id)
    .bind(proposal_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error: sqlx::Error| failed(error, "read"))?;
    let Some(previous) = previous else {
        return Err(not_found());
    };
    if previous != summary {
        let updated = sqlx::query(
            r#"
            UPDATE proposal_versions
            SET content = content || jsonb_build_object('summary', $3::text)
            WHERE id = $1::uuid AND proposal_id = $2::uuid AND is_locked = FALSE
            "#,
        )
        .bind(&stored.version_id)
        .bind(proposal_id)
        .bind(summary)
        .execute(&mut *tx)
        .await
        .map_err(|error: sqlx::Error| failed(error, "update"))?;
        if updated.rows_affected() != 1 {
            return Err(invalid("This proposal version is locked.".into()));
        }
        sqlx::query("UPDATE proposals SET updated_at = now() WHERE id = $1::uuid")
            .bind(proposal_id)
            .execute(&mut *tx)
            .await
            .map_err(|error: sqlx::Error| failed(error, "timestamp"))?;
        let meta = serde_json::json!({
            "reason": "Proposal summary / notes updated",
            "version_id": stored.version_id,
            "status": stored.status,
        });
        sqlx::query(
            "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
             VALUES ('staff', $1::uuid, 'updated', 'proposal', $2::uuid, $3::uuid, $4)",
        )
        .bind(&caller.staff_id)
        .bind(proposal_id)
        .bind(&caller.branch_id)
        .bind(meta)
        .execute(&mut *tx)
        .await
        .map_err(|error: sqlx::Error| failed(error, "audit"))?;
    }
    tx.commit()
        .await
        .map_err(|error: sqlx::Error| failed(error, "commit"))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn update_lead_proposal(
    db: &PgPool,
    caller: &Caller,
    proposal_id: &str,
    title: &str,
    template: &str,
    currency: &str,
    price: i64,
    discount_pct: i32,
    summary: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let failed = |error: sqlx::Error, what: &str| {
        if is_locked_edit(&error) {
            return invalid("This proposal version is locked.".into());
        }
        tracing::error!(%error, "lead proposal {what} failed");
        unexpected()
    };
    let mut tx = db
        .begin()
        .await
        .map_err(|error| failed(error, "transaction"))?;
    let Some(stored) = lock_proposal(&mut tx, proposal_id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    // Another user may have approved or sent it since it was read.
    if matches!(stored.status.as_str(), "approved" | "sent" | "viewed" | "accepted") {
        return Err(invalid(
            "This proposal is already approved and can no longer be edited here.".into(),
        ));
    }
    let line = if template.is_empty() { title } else { template };
    let content = serde_json::json!({
        "title": title,
        "template": template,
        "discount_pct": discount_pct,
        "summary": summary,
    });
    if stored.is_locked || matches!(stored.status.as_str(), "rejected" | "negotiation") {
        let version_no: i32 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(version_no), 0) + 1 FROM proposal_versions WHERE proposal_id = $1::uuid",
        )
        .bind(proposal_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| failed(error, "version number"))?;
        let new_id: String = sqlx::query_scalar(
            r#"
            INSERT INTO proposal_versions (
              proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
              total_minor, currency, is_locked, created_by
            )
            SELECT $1::uuid, $2, v.content || $3, $4, 0, 0, $4, $5, FALSE, $6::uuid
            FROM proposal_versions v WHERE v.id = $7::uuid
            RETURNING id::text
            "#,
        )
        .bind(proposal_id)
        .bind(version_no)
        .bind(&content)
        .bind(price)
        .bind(currency)
        .bind(&caller.staff_id)
        .bind(&stored.version_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| failed(error, "version insert"))?;
        sqlx::query(
            r#"
            INSERT INTO proposal_items (
              version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
            )
            VALUES ($1::uuid, 'fee', $2, 1, $3, 0, 0)
            "#,
        )
        .bind(&new_id)
        .bind(line)
        .bind(price)
        .execute(&mut *tx)
        .await
        .map_err(|error| failed(error, "line insert"))?;
        sqlx::query(
            "UPDATE proposals SET current_version_id = $2::uuid, status = 'draft' WHERE id = $1::uuid",
        )
        .bind(proposal_id)
        .bind(&new_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| failed(error, "version link"))?;
    } else {
        let updated = sqlx::query(
            r#"
            UPDATE proposal_versions
            SET content = content || $2,
                subtotal_minor = $3,
                total_minor = $3,
                currency = $4
            WHERE id = $1::uuid AND is_locked = FALSE
            "#,
        )
        .bind(&stored.version_id)
        .bind(&content)
        .bind(price)
        .bind(currency)
        .execute(&mut *tx)
        .await
        .map_err(|error: sqlx::Error| failed(error, "version update"))?;
        if updated.rows_affected() == 0 {
            return Err(invalid("This proposal version is locked.".into()));
        }
        sqlx::query(
            "UPDATE proposal_items SET unit_price_minor = $2, description = $3 WHERE version_id = $1::uuid",
        )
        .bind(&stored.version_id)
        .bind(price)
        .bind(line)
        .execute(&mut *tx)
        .await
        .map_err(|error| failed(error, "line update"))?;
    }
    sqlx::query(
        r#"
        UPDATE proposals
        SET currency = $2,
            total_minor = $3,
            template_id = (SELECT id FROM proposal_templates WHERE name = $4 AND is_active LIMIT 1)
        WHERE id = $1::uuid
        "#,
    )
    .bind(proposal_id)
    .bind(currency)
    .bind(price)
    .bind(template)
    .execute(&mut *tx)
    .await
    .map_err(|error| failed(error, "total update"))?;
    tx.commit().await.map_err(|error| failed(error, "commit"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Admin e-signature (countersignature) on a proposal
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct StaffSignRequest {
    #[serde(default)]
    signer_name: String,
    #[serde(default)]
    signature_data: Option<String>,
    #[serde(default)]
    consent_accepted: bool,
}

/// POST /api/proposals/{id}/sign — the admin signs the proposal electronically.
/// Stored in proposal_signatures with signer_type 'staff', next to the client's
/// signature. It does not change the proposal status.
async fn admin_sign(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<StaffSignRequest>,
) -> Result<Json<ProposalBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if caller.role != "admin" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorBody {
                error: "forbidden".to_owned(),
                message: "Only an administrator can sign for the agency.".to_owned(),
            }),
        ));
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    if !body.consent_accepted {
        return Err(invalid(
            "Please confirm that you agree to sign this proposal electronically.".to_owned(),
        ));
    }
    let signer_name = body.signer_name.trim().to_owned();
    if signer_name.chars().count() < 2 || signer_name.chars().count() > 160 {
        return Err(invalid("Please type your full legal name to sign.".to_owned()));
    }

    let row: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT status, proposal_no, current_version_id::text FROM proposals WHERE id::text = $1 AND branch_id = $2::uuid",
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal sign lookup failed");
        unexpected()
    })?;
    let Some((status, proposal_no, version_id)) = row else {
        return Err(not_found());
    };
    if matches!(status.as_str(), "draft" | "pending_approval") {
        return Err(invalid(
            "Approve and send the proposal before signing it for the agency.".to_owned(),
        ));
    }
    if matches!(status.as_str(), "rejected" | "expired") {
        return Err(invalid("A rejected or expired proposal cannot be signed.".to_owned()));
    }
    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM proposal_signatures WHERE proposal_id::text = $1 AND signer_type = 'staff')",
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(false);
    if already {
        return Err((
            StatusCode::CONFLICT,
            Json(ErrorBody {
                error: "already_signed".to_owned(),
                message: "An administrator has already signed this proposal.".to_owned(),
            }),
        ));
    }

    let version_content: Option<serde_json::Value> = match &version_id {
        Some(version_id) => sqlx::query_scalar("SELECT content FROM proposal_versions WHERE id::text = $1")
            .bind(version_id)
            .fetch_optional(&state.db)
            .await
            .unwrap_or(None),
        None => None,
    };
    let signature_data = body
        .signature_data
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(signer_name.as_str())
        .to_owned();
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string());
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(300)
        .collect::<String>();

    let mut hasher = Sha256::new();
    hasher.update(id.as_bytes());
    hasher.update(b"|");
    hasher.update(proposal_no.as_bytes());
    hasher.update(b"|");
    hasher.update(version_id.clone().unwrap_or_default().as_bytes());
    hasher.update(b"|");
    hasher.update(
        version_content
            .map(|value| value.to_string())
            .unwrap_or_default()
            .as_bytes(),
    );
    hasher.update(b"|");
    hasher.update(signer_name.as_bytes());
    hasher.update(b"|");
    hasher.update(caller.staff_id.as_bytes());
    hasher.update(b"|staff");
    let evidence_hash = hex::encode(hasher.finalize());

    sqlx::query(
        r#"
        INSERT INTO proposal_signatures (
            proposal_id, signer_type, signer_id, ip_address, user_agent,
            evidence_hash, signer_name, signature_data, consent_accepted
        )
        VALUES ($1::uuid, 'staff', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7, TRUE)
        ON CONFLICT (proposal_id, signer_type, signer_id) DO NOTHING
        "#,
    )
    .bind(&id)
    .bind(&caller.staff_id)
    .bind(&ip)
    .bind(&ua)
    .bind(&evidence_hash)
    .bind(&signer_name)
    .bind(&signature_data)
    .execute(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "admin proposal signature failed");
        unexpected()
    })?;

    let _ = sqlx::query(
        r#"
        INSERT INTO proposal_events (proposal_id, event_type, actor_type, actor_id, meta)
        VALUES ($1::uuid, 'admin_signed', 'staff', $2::uuid, jsonb_build_object('signer_name', $3::text))
        "#,
    )
    .bind(&id)
    .bind(&caller.staff_id)
    .bind(&signer_name)
    .execute(&state.db)
    .await;

    let heads = load_heads(&state.db, &caller.branch_id, Some(&id), None).await?;
    assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .map(Json)
        .ok_or_else(not_found)
}
