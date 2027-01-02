pub use crate::domain::proposals_rules::*;
use crate::infrastructure::proposals_queries::LEAD_PROPOSAL_SQL;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;

use leads::application::leads::{invalid, unexpected, ErrorBody};

#[derive(sqlx::FromRow)]
pub struct SignatureJoinRow {
    proposal_id: String,
    #[sqlx(flatten)]
    signature: ProposalSignatureBody,
}

#[derive(Clone, serde::Serialize, sqlx::FromRow)]
pub struct ProposalSignatureBody {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
}

#[derive(Clone, serde::Serialize)]
pub struct ProposalBody {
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

#[derive(sqlx::FromRow)]
pub struct LeadLinkRow {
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
pub struct LeadNoteRow {
    lead_id: String,
    author: String,
    kind: String,
    body: String,
    at: String,
}

#[derive(sqlx::FromRow)]
pub struct Head {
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
pub struct ItemRow {
    version_id: String,
    name: String,
    amount: i64,
}

#[derive(sqlx::FromRow)]
pub struct VersionRow {
    proposal_id: String,
    version: i32,
    note: String,
    at: String,
}

#[derive(sqlx::FromRow)]
pub struct CommentRow {
    proposal_id: String,
    id: String,
    author: String,
    body: String,
    at: String,
    is_revision_request: bool,
    section: Option<String>,
}

pub async fn list(
    state: &ApiState,
    headers: HeaderMap,
    query: ListQuery,
) -> Result<Vec<ProposalBody>, Failure> {
    let caller = authorize(state, &headers).await?;
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(like_pattern);
    let heads = load_heads_for(&state.db, &caller, None, search.as_deref()).await?;
    assemble(&state.db, heads).await
}

pub async fn one(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> Result<ProposalBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let heads = load_heads_for(&state.db, &caller, Some(&id), None).await?;
    assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)
}

pub async fn create(
    state: &ApiState,
    headers: HeaderMap,
    body: CreateProposal,
) -> Result<(u16, ProposalBody), Failure> {
    let caller = authorize(state, &headers).await?;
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
    let heads = load_heads_for(&state.db, &caller, Some(&id), None).await?;
    let body = assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(unexpected)?;
    Ok((201, body))
}

pub async fn update(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: PatchProposal,
) -> Result<ProposalBody, Failure> {
    let caller = authorize(state, &headers).await?;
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
    let scope_branch = proposal_scope_branch(&mut tx, &caller, &id).await?;
    let Some(mut stored) = lock_proposal(&mut tx, &id, &scope_branch).await? else {
        return Err(not_found());
    };
    stored = apply_fields(&mut tx, &id, &stored, &body).await?;
    let mut approval_email_status = None;
    let mut notices: Vec<String> = Vec::new();
    if let Some(status) = body.status.as_deref() {
        approval_email_status = apply_status(&mut tx, &caller, &id, &mut stored, status, &mut notices).await?;
    }
    let mut approval_email_status_decision = None;
    if let Some(decision) = body.decision.as_deref() {
        approval_email_status_decision =
            apply_decision(&mut tx, &caller, &id, &mut stored, decision, &mut notices).await?;
    }
    if approval_email_status_decision.is_some() {
        approval_email_status = approval_email_status_decision;
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "proposal update commit failed");
        unexpected()
    })?;
    platform::live::publish_stored_notifications(&state.db, &state.redis, &notices).await;
    let heads = load_heads_for(&state.db, &caller, Some(&id), None).await?;
    let mut proposal = assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(unexpected)?;
    proposal.approval_email_status = approval_email_status;
    Ok(proposal)
}

pub async fn remove(state: &ApiState, headers: HeaderMap, id: String) -> Result<u16, Failure> {
    let caller = authorize(state, &headers).await?;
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
    let found: Option<(i32,)> = crate::infrastructure::proposals_queries::proposals_1(&mut *tx, &id, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal delete lookup failed");
        unexpected()
    })?;
    if found.is_none() {
        return Err(not_found());
    }
    let linked: bool = crate::infrastructure::proposals_queries::proposals_2(&mut *tx, &id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal link check failed");
        unexpected()
    })?;
    if linked {
        return Err(invalid(
            "This proposal is linked to a contract, invoice, or payment.".into(),
        ));
    }
    crate::infrastructure::proposals_queries::proposals_3(&mut *tx, &caller.staff_id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal delete user context failed");
            unexpected()
        })?;
    crate::infrastructure::proposals_queries::proposals_4(&mut *tx, &id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal version unlink failed");
            unexpected()
        })?;
    crate::infrastructure::proposals_queries::proposals_5(&mut *tx, &id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal approval delete failed");
            unexpected()
        })?;
    crate::infrastructure::proposals_queries::proposals_6(&mut *tx, &id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal event delete failed");
            unexpected()
        })?;
    crate::infrastructure::proposals_queries::proposals_7(&mut *tx, &id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal comment delete failed");
            unexpected()
        })?;
    crate::infrastructure::proposals_queries::proposals_8(&mut *tx, &id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal version delete failed");
            unexpected()
        })?;
    crate::infrastructure::proposals_queries::proposals_9(&mut *tx, &id, &caller.branch_id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal delete failed");
            unexpected()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "proposal delete commit failed");
        unexpected()
    })?;
    Ok(204)
}

pub async fn insert_proposal(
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
    let id: String = crate::infrastructure::proposals_queries::proposals_10(&mut *tx, client_id, &caller.branch_id, template, &caller.staff_id, currency, price).await?;
    let content = content_json(title, template, discount_pct, "", "Created from template.");
    let version_id: String = crate::infrastructure::proposals_queries::proposals_11(&mut *tx, &id, &content, price, currency, &caller.staff_id).await?;
    crate::infrastructure::proposals_queries::proposals_12(&mut *tx, &version_id, price).await?;
    crate::infrastructure::proposals_queries::proposals_13(&mut *tx, &id, &version_id).await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn apply_fields(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
    stored: &Stored,
    body: &PatchProposal,
) -> Result<Stored, Failure> {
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
        let version_no: i32 = crate::infrastructure::proposals_queries::proposals_14(&mut **tx, proposal_id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal version number failed");
            unexpected()
        })?;
        let content = content_json(&title, &template, discount, &signature, &note);
        let new_id: String = crate::infrastructure::proposals_queries::proposals_15(&mut **tx, proposal_id, version_no, &content, price, &currency, &stored.version_id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal version insert failed");
            unexpected()
        })?;
        if let Some(rows) = &items {
            insert_items(tx, &new_id, rows).await?;
        } else {
            crate::infrastructure::proposals_queries::proposals_16(&mut **tx, &new_id, &stored.version_id).await
            .map_err(|error| {
                tracing::error!(%error, "proposal line copy failed");
                unexpected()
            })?;
        }
        crate::infrastructure::proposals_queries::proposals_17(&mut **tx, proposal_id, &new_id).await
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
        let updated = crate::infrastructure::proposals_queries::proposals_18(&mut **tx, &stored.version_id, &content, price, &currency).await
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
            crate::infrastructure::proposals_queries::proposals_19(&mut **tx, &stored.version_id).await
                .map_err(|error| {
                    tracing::error!(%error, "proposal line replace failed");
                    unexpected()
                })?;
            insert_items(tx, &stored.version_id, rows).await?;
        }
        stored.version_id.clone()
    };
    crate::infrastructure::proposals_queries::proposals_20(&mut **tx, proposal_id, &currency, price).await
        .map_err(|error| {
            tracing::error!(%error, "proposal total update failed");
            unexpected()
        })?;
    if body.template.is_some() {
        crate::infrastructure::proposals_queries::proposals_21(&mut **tx, proposal_id, &template).await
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

pub async fn apply_status(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
    stored: &mut Stored,
    status: &str,
    notices: &mut Vec<String>,
) -> Result<Option<String>, Failure> {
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
                notices,
            )
            .await?;
            set_status(tx, proposal_id, "pending_approval").await?;
        }
        "sent" => {
            crate::infrastructure::proposals_queries::proposals_22(&mut **tx, proposal_id).await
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
            crate::infrastructure::proposals_queries::proposals_23(&mut **tx, proposal_id).await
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

pub async fn apply_decision(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
    stored: &mut Stored,
    decision: &str,
    notices: &mut Vec<String>,
) -> Result<Option<String>, Failure> {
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
                notices,
            )
            .await?;
            crate::infrastructure::proposals_queries::proposals_24(&mut **tx, proposal_id, &caller.staff_id).await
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
pub async fn ensure_portal_login(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<(), Failure> {
    crate::infrastructure::proposals_queries::proposals_25(&mut **tx, proposal_id).await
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
pub async fn queue_sent_email(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<String, Failure> {
    let row: Option<(String, String)> = crate::infrastructure::proposals_queries::proposals_26(&mut **tx, proposal_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal sent email client lookup failed");
        unexpected()
    })?;
    let (client_id, email) = row.unwrap_or_default();
    if client_id.is_empty() || email.is_empty() {
        tracing::info!(
            proposal_id,
            "sent email skipped: proposal has no client email yet"
        );
        return Ok("skipped_no_email".to_owned());
    }
    ensure_portal_login(tx, proposal_id).await?;

    let existing: bool = crate::infrastructure::proposals_queries::proposals_27(&mut **tx, proposal_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal sent email job lookup failed");
        unexpected()
    })?;
    if !existing {
        crate::infrastructure::proposals_queries::proposals_28(&mut **tx, proposal_id, &client_id).await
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
pub async fn queue_approval_email(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<String, Failure> {
    let row: Option<(String, String)> = crate::infrastructure::proposals_queries::proposals_29(&mut **tx, proposal_id).await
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

    let existing: bool = crate::infrastructure::proposals_queries::proposals_30(&mut **tx, proposal_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal approval email job lookup failed");
        unexpected()
    })?;
    if !existing {
        crate::infrastructure::proposals_queries::proposals_31(&mut **tx, proposal_id, &client_id).await
        .map_err(|error| {
            tracing::error!(%error, "proposal approval email job insert failed");
            unexpected()
        })?;
    }
    Ok("queued".to_owned())
}

pub async fn ensure_approvals(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
    proposal_id: &str,
    version_id: &str,
    stored: &Stored,
    notices: &mut Vec<String>,
) -> Result<(), Failure> {
    let needed = approvals_needed(stored.discount_pct, stored.price);
    let proposal_branch: Option<String> = crate::infrastructure::proposals_queries::proposal_review_scope(&mut **tx, proposal_id, branch_id)
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal branch lookup failed");
            unexpected()
        })?
        .map(|(branch, _)| branch);
    let lookup_branch = proposal_branch.as_deref().unwrap_or(branch_id);
    let approvers = internal_approvers(tx, lookup_branch).await?;
    // One row per approval level, and at least one row per assigned manager so
    // both the sales manager and the marketing manager are recorded as reviewers.
    let levels = needed.max(approvers.len() as u8);
    for level in 1..=levels {
        let approver = &approvers[(usize::from(level) - 1) % approvers.len()];
        crate::infrastructure::proposals_queries::proposals_33(&mut **tx, proposal_id, version_id, i32::from(level), approver).await
        .map_err(|error| {
            tracing::error!(%error, "proposal approval insert failed");
            unexpected()
        })?;
    }
    let link = format!("/sales/proposals/{proposal_id}");
    for approver in &approvers {
        let inserted: Option<String> =
            crate::infrastructure::proposals_queries::notify_proposal_reviewer(&mut **tx, approver, &link).await
        .map_err(|error| {
            tracing::error!(%error, "proposal reviewer notification failed");
            unexpected()
        })?;
        // Only newly stored rows are pushed, after the transaction commits.
        if let Some(id) = inserted {
            notices.push(id);
        }
    }
    Ok(())
}

/// Sales manager and marketing manager who should review this branch's proposal.
/// Each role prefers an active manager assigned to the branch, then any other
/// active manager with that role. At least one of the two must exist.
async fn internal_approvers(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
) -> Result<Vec<String>, Failure> {
    let mut approvers = Vec::new();
    for role in ["sales_manager", "marketing_manager"] {
        let id: Option<String> =
            crate::infrastructure::proposals_queries::manager_for_role(&mut **tx, branch_id, role)
                .await
                .map_err(|error| {
                    tracing::error!(%error, "proposal approver lookup failed");
                    unexpected()
                })?;
        if let Some(id) = id {
            if !approvers.contains(&id) {
                approvers.push(id);
            }
        }
    }
    if approvers.is_empty() {
        return Err(invalid(
            "No sales manager or marketing manager is available to review this proposal.".into(),
        ));
    }
    Ok(approvers)
}

/// Branch used to load or change one proposal. Sales and marketing managers can
/// open a proposal assigned to them even when it belongs to another branch.
async fn proposal_scope_branch(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
) -> Result<String, Failure> {
    if !reviews_proposals(&caller.role) {
        return Ok(caller.branch_id.clone());
    }
    let row: Option<(String, bool)> =
        crate::infrastructure::proposals_queries::proposal_review_scope(&mut **tx, proposal_id, &caller.staff_id)
            .await
            .map_err(|error| {
                tracing::error!(%error, "proposal reviewer scope failed");
                unexpected()
            })?;
    Ok(match row {
        Some((branch, assigned)) if assigned || branch == caller.branch_id => branch,
        _ => caller.branch_id.clone(),
    })
}

async fn lead_scope_branch(
    db: &PgPool,
    caller: &Caller,
    lead_id: &str,
) -> Result<String, Failure> {
    if !reviews_proposals(&caller.role) {
        return Ok(caller.branch_id.clone());
    }
    let row: Option<(String, bool)> =
        crate::infrastructure::proposals_queries::lead_review_scope(db, lead_id, &caller.staff_id)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead proposal reviewer scope failed");
                unexpected()
            })?;
    Ok(match row {
        Some((branch, assigned)) if assigned || branch == caller.branch_id => branch,
        _ => caller.branch_id.clone(),
    })
}

pub async fn approved_count(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<i64, Failure> {
    crate::infrastructure::proposals_queries::proposals_35(&mut **tx, proposal_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal approved count failed");
        unexpected()
    })
}

pub async fn set_status(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
    status: &str,
) -> Result<(), Failure> {
    crate::infrastructure::proposals_queries::proposals_36(&mut **tx, proposal_id, status).await
        .map_err(|error| {
            tracing::error!(%error, "proposal status update failed");
            unexpected()
        })?;
    Ok(())
}

pub async fn lock_version(
    tx: &mut Transaction<'_, Postgres>,
    version_id: &str,
) -> Result<(), Failure> {
    crate::infrastructure::proposals_queries::proposals_37(&mut **tx, version_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal version lock failed");
        unexpected()
    })?;
    Ok(())
}

pub async fn insert_event(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    proposal_id: &str,
    version_id: &str,
    event_type: &str,
) -> Result<(), Failure> {
    crate::infrastructure::proposals_queries::proposals_38(&mut **tx, proposal_id, version_id, event_type, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal event insert failed");
        unexpected()
    })?;
    Ok(())
}

pub async fn reject_open_approvals(
    tx: &mut Transaction<'_, Postgres>,
    proposal_id: &str,
) -> Result<(), Failure> {
    crate::infrastructure::proposals_queries::proposals_39(&mut **tx, proposal_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal rejection update failed");
        unexpected()
    })?;
    Ok(())
}

pub async fn insert_items(
    tx: &mut Transaction<'_, Postgres>,
    version_id: &str,
    items: &[(String, i64)],
) -> Result<(), Failure> {
    for (index, (name, amount)) in items.iter().enumerate() {
        crate::infrastructure::proposals_queries::proposals_40(&mut **tx, version_id, name, amount, index as i32).await
        .map_err(|error| {
            tracing::error!(%error, "proposal line insert failed");
            unexpected()
        })?;
    }
    Ok(())
}

pub async fn lock_proposal(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<Stored>, Failure> {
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
    )> = crate::infrastructure::proposals_queries::proposals_41(&mut **tx, id, branch_id).await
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

async fn load_heads_for(
    db: &PgPool,
    caller: &Caller,
    id: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<Head>, Failure> {
    if reviews_proposals(&caller.role) {
        return crate::infrastructure::proposals_queries::proposals_for_reviewer(
            db,
            &caller.branch_id,
            id,
            search,
            &caller.staff_id,
        )
        .await
        .map_err(|error| {
            tracing::error!(%error, "proposal list failed");
            unexpected()
        });
    }
    load_heads(db, &caller.branch_id, id, search).await
}

pub async fn load_heads(
    db: &PgPool,
    branch_id: &str,
    id: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<Head>, Failure> {
    crate::infrastructure::proposals_queries::proposals_42(db, branch_id, id, search).await
    .map_err(|error| {
        tracing::error!(%error, "proposal list failed");
        unexpected()
    })
}

pub async fn assemble(db: &PgPool, heads: Vec<Head>) -> Result<Vec<ProposalBody>, Failure> {
    if heads.is_empty() {
        return Ok(Vec::new());
    }
    let proposal_ids: Vec<String> = heads.iter().map(|head| head.id.clone()).collect();
    let version_ids: Vec<String> = heads
        .iter()
        .filter_map(|head| head.version_id.clone())
        .collect();
    let items: Vec<ItemRow> = crate::infrastructure::proposals_queries::proposals_43(db, &version_ids).await
    .map_err(|error| {
        tracing::error!(%error, "proposal items failed");
        unexpected()
    })?;
    let versions: Vec<VersionRow> = crate::infrastructure::proposals_queries::proposals_44(db, &proposal_ids).await
    .map_err(|error| {
        tracing::error!(%error, "proposal versions failed");
        unexpected()
    })?;
    let comments: Vec<CommentRow> = crate::infrastructure::proposals_queries::proposals_45(db, &proposal_ids).await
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
    let signature_rows: Vec<(String, ProposalSignatureBody)> = crate::infrastructure::proposals_queries::proposals_46(db, &proposal_ids).await
    .unwrap_or_default()
    .into_iter()
    .map(|row: SignatureJoinRow| (row.proposal_id, row.signature))
    .collect();
    let mut signatures_by_proposal: HashMap<String, Vec<ProposalSignatureBody>> = HashMap::new();
    for (proposal_id, signature) in signature_rows {
        signatures_by_proposal
            .entry(proposal_id)
            .or_default()
            .push(signature);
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
pub async fn load_proposal_leads(
    db: &PgPool,
    proposal_ids: &[String],
) -> Result<HashMap<String, ProposalLeadBody>, Failure> {
    let rows: Vec<LeadLinkRow> = crate::infrastructure::proposals_queries::proposals_47(db, proposal_ids).await
    .map_err(|error| {
        tracing::error!(%error, "proposal lead read failed");
        unexpected()
    })?;
    if rows.is_empty() {
        return Ok(HashMap::new());
    }
    let lead_ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    let notes: Vec<LeadNoteRow> = crate::infrastructure::proposals_queries::proposals_48(db, &lead_ids).await
    .map_err(|error| {
        tracing::error!(%error, "proposal lead notes read failed");
        unexpected()
    })?;
    let engagements: Vec<LeadNoteRow> = crate::infrastructure::proposals_queries::proposals_49(db, &lead_ids).await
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
                engagements: engagements_by_lead
                    .get(&row.id)
                    .cloned()
                    .unwrap_or_default(),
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

pub async fn client_in_branch(db: &PgPool, raw: &str, branch_id: &str) -> Result<String, Failure> {
    let Some(id) = uuid_id(raw) else {
        return Err(invalid("Choose a client.".into()));
    };
    let found: Option<String> = crate::infrastructure::proposals_queries::proposals_50(db, &id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "proposal client lookup failed");
        unexpected()
    })?;
    found.ok_or_else(|| invalid("Unknown client.".into()))
}

pub async fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<Caller, Failure> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff_id = identity.staff_id.to_string();
    let row: Option<(String, String)> = crate::infrastructure::proposals_queries::proposals_51(&state.db, &staff_id).await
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

pub fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

pub fn is_locked_edit(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|db| db.message().contains("locked proposal versions"))
}

#[derive(sqlx::FromRow)]
pub struct LeadProposalRow {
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


pub async fn load_lead_proposal(
    db: &PgPool,
    branch_id: &str,
    lead_id: &str,
) -> Result<Option<LeadProposalBody>, Failure> {
    let row: Option<LeadProposalRow> = crate::infrastructure::proposals_queries::proposals_52(db, LEAD_PROPOSAL_SQL, branch_id, lead_id).await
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
pub async fn lead_branch(db: &PgPool, lead_id: &str, branch_id: &str) -> Result<bool, Failure> {
    let found: Option<(i32,)> =
        crate::infrastructure::proposals_queries::proposals_53(db, lead_id, branch_id).await
            .map_err(|error| {
                tracing::error!(%error, "lead proposal lead lookup failed");
                unexpected()
            })?;
    Ok(found.is_some())
}

/// Proposal linked to a lead, or null when the lead has none yet.
pub async fn lead_proposal(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> Result<Option<LeadProposalBody>, Failure> {
    let caller = authorize(state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(lead_not_found());
    };
    let scope_branch = lead_scope_branch(&state.db, &caller, &id).await?;
    if !lead_branch(&state.db, &id, &scope_branch).await? {
        return Err(lead_not_found());
    }
    load_lead_proposal(&state.db, &scope_branch, &id).await
}

/// Creates or updates the lead's proposal. With submit, moves it to pending approval.
pub async fn save_lead_proposal(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: LeadProposalIn,
) -> Result<LeadProposalBody, Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(lead_not_found());
    };
    let scope_branch = lead_scope_branch(&state.db, &caller, &id).await?;
    if !lead_branch(&state.db, &id, &scope_branch).await? {
        return Err(lead_not_found());
    }
    if body.notes_only {
        if body.submit {
            return Err(invalid(
                "Save the notes or submit the proposal, not both at once.".into(),
            ));
        }
        let summary = summary_text(&body.summary)?;
        let Some(current) = load_lead_proposal(&state.db, &scope_branch, &id).await? else {
            return Err(not_found());
        };
        save_lead_proposal_notes(&state.db, &caller, &current.id, &summary).await?;
        return load_lead_proposal(&state.db, &scope_branch, &id)
            .await?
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

    let existing = load_lead_proposal(&state.db, &scope_branch, &id).await?;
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
        let Some(mut stored) = lock_proposal(&mut tx, &proposal_id, &scope_branch).await?
        else {
            return Err(not_found());
        };
        let mut notices: Vec<String> = Vec::new();
        apply_status(&mut tx, &caller, &proposal_id, &mut stored, "pending", &mut notices).await?;
        // Submitting the proposal for internal approval moves a New or Contacted
        // lead to "Under Internal Review" (stage code stays 'qualified') and logs
        // the stage change to audit_logs so it appears in the lead Activity timeline.
        let prev_stage: Option<String> = crate::infrastructure::proposals_queries::proposals_54(&mut *tx, &id, &scope_branch).await
        .map_err(|error| {
            tracing::error!(%error, "lead stage read before proposal submit failed");
            unexpected()
        })?;
        if let Some(from_stage) = prev_stage {
            crate::infrastructure::proposals_queries::proposals_55(&mut *tx, &id, &scope_branch).await
            .map_err(|error| {
                tracing::error!(%error, "lead stage update after proposal submit failed");
                unexpected()
            })?;
            let meta = serde_json::to_string(&serde_json::json!({
                "reason": "Proposal submitted for internal approval",
                "changes": { "stage": { "from": from_stage, "to": "Under Internal Review" } },
            }))
            .unwrap_or_else(|_| "{}".to_owned());
            crate::infrastructure::proposals_queries::proposals_56(&mut *tx, &caller.staff_id, &id, &scope_branch, meta).await
            .map_err(|error| {
                tracing::error!(%error, "lead stage audit after proposal submit failed");
                unexpected()
            })?;
        }
        tx.commit().await.map_err(|error| {
            tracing::error!(%error, "lead proposal submit commit failed");
            unexpected()
        })?;
        platform::live::publish_stored_notifications(&state.db, &state.redis, &notices).await;
    }

    load_lead_proposal(&state.db, &scope_branch, &id)
        .await?
        .ok_or_else(unexpected)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_lead_proposal(
    db: &PgPool,
    caller: &Caller,
    lead_id: &str,
    title: &str,
    template: &str,
    currency: &str,
    price: i64,
    discount_pct: i32,
    summary: &str,
) -> Result<String, Failure> {
    let failed = |error: sqlx::Error, what: &str| {
        tracing::error!(%error, "lead proposal {what} failed");
        unexpected()
    };
    let mut tx = db
        .begin()
        .await
        .map_err(|error| failed(error, "transaction"))?;
    let client_id: Option<String> = crate::infrastructure::proposals_queries::proposals_57(&mut *tx, lead_id).await
    .map_err(|error| failed(error, "client lookup"))?;
    let id: String = crate::infrastructure::proposals_queries::proposals_58(&mut *tx, &client_id, lead_id, &caller.branch_id, template, &caller.staff_id, currency, price).await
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
    let version_id: String = crate::infrastructure::proposals_queries::proposals_59(&mut *tx, &id, &content, price, currency, &caller.staff_id).await
    .map_err(|error| failed(error, "version insert"))?;
    crate::infrastructure::proposals_queries::proposals_60(&mut *tx, &version_id, if template.is_empty() { title } else { template }, price).await
    .map_err(|error| failed(error, "line insert"))?;
    crate::infrastructure::proposals_queries::proposals_61(&mut *tx, &id, &version_id).await
        .map_err(|error| failed(error, "version link"))?;
    tx.commit().await.map_err(|error| failed(error, "commit"))?;
    Ok(id)
}

/// Saves only the Summary / notes of the current version. Price, approvals,
/// version and status stay as they are, so a pending proposal remains in review.
pub async fn save_lead_proposal_notes(
    db: &PgPool,
    caller: &Caller,
    proposal_id: &str,
    summary: &str,
) -> Result<(), Failure> {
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
    let scope_branch = proposal_scope_branch(&mut tx, caller, proposal_id).await?;
    let Some(stored) = lock_proposal(&mut tx, proposal_id, &scope_branch).await? else {
        return Err(not_found());
    };
    if matches!(
        stored.status.as_str(),
        "approved" | "sent" | "viewed" | "accepted"
    ) {
        return Err(invalid(
            "This proposal is already approved and can no longer be edited here.".into(),
        ));
    }
    if stored.is_locked {
        return Err(invalid("This proposal version is locked.".into()));
    }
    let previous: Option<String> = crate::infrastructure::proposals_queries::proposals_62(&mut *tx, &stored.version_id, proposal_id).await
    .map_err(|error: sqlx::Error| failed(error, "read"))?;
    let Some(previous) = previous else {
        return Err(not_found());
    };
    if previous != summary {
        let updated = crate::infrastructure::proposals_queries::proposals_63(&mut *tx, &stored.version_id, proposal_id, summary).await
        .map_err(|error: sqlx::Error| failed(error, "update"))?;
        if updated.rows_affected() != 1 {
            return Err(invalid("This proposal version is locked.".into()));
        }
        crate::infrastructure::proposals_queries::proposals_64(&mut *tx, proposal_id).await
            .map_err(|error: sqlx::Error| failed(error, "timestamp"))?;
        let meta = serde_json::json!({
            "reason": "Proposal summary / notes updated",
            "version_id": stored.version_id,
            "status": stored.status,
        });
        crate::infrastructure::proposals_queries::proposals_65(&mut *tx, &caller.staff_id, proposal_id, &caller.branch_id, meta).await
        .map_err(|error: sqlx::Error| failed(error, "audit"))?;
    }
    tx.commit()
        .await
        .map_err(|error: sqlx::Error| failed(error, "commit"))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_lead_proposal(
    db: &PgPool,
    caller: &Caller,
    proposal_id: &str,
    title: &str,
    template: &str,
    currency: &str,
    price: i64,
    discount_pct: i32,
    summary: &str,
) -> Result<(), Failure> {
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
    let scope_branch = proposal_scope_branch(&mut tx, caller, proposal_id).await?;
    let Some(stored) = lock_proposal(&mut tx, proposal_id, &scope_branch).await? else {
        return Err(not_found());
    };
    // Another user may have approved or sent it since it was read.
    if matches!(
        stored.status.as_str(),
        "approved" | "sent" | "viewed" | "accepted"
    ) {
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
        let version_no: i32 = crate::infrastructure::proposals_queries::proposals_66(&mut *tx, proposal_id).await
        .map_err(|error| failed(error, "version number"))?;
        let new_id: String = crate::infrastructure::proposals_queries::proposals_67(&mut *tx, proposal_id, version_no, &content, price, currency, &caller.staff_id, &stored.version_id).await
        .map_err(|error| failed(error, "version insert"))?;
        crate::infrastructure::proposals_queries::proposals_68(&mut *tx, &new_id, line, price).await
        .map_err(|error| failed(error, "line insert"))?;
        crate::infrastructure::proposals_queries::proposals_69(&mut *tx, proposal_id, &new_id).await
        .map_err(|error| failed(error, "version link"))?;
    } else {
        let updated = crate::infrastructure::proposals_queries::proposals_70(&mut *tx, &stored.version_id, &content, price, currency).await
        .map_err(|error: sqlx::Error| failed(error, "version update"))?;
        if updated.rows_affected() == 0 {
            return Err(invalid("This proposal version is locked.".into()));
        }
        crate::infrastructure::proposals_queries::proposals_71(&mut *tx, &stored.version_id, price, line).await
        .map_err(|error| failed(error, "line update"))?;
    }
    crate::infrastructure::proposals_queries::proposals_72(&mut *tx, proposal_id, currency, price, template).await
    .map_err(|error| failed(error, "total update"))?;
    tx.commit().await.map_err(|error| failed(error, "commit"))?;
    Ok(())
}

/// POST /api/proposals/{id}/sign — the admin signs the proposal electronically.
/// Stored in proposal_signatures with signer_type 'staff', next to the client's
/// signature. It does not change the proposal status.
pub async fn admin_sign(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: StaffSignRequest,
) -> Result<ProposalBody, Failure> {
    let caller = authorize(state, &headers).await?;
    if caller.role != "admin" {
        return Err(Failure::new(
            403,
            ErrorBody {
                error: "forbidden".to_owned(),
                message: "Only an administrator can sign for the agency.".to_owned(),
            },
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
        return Err(invalid(
            "Please type your full legal name to sign.".to_owned(),
        ));
    }

    let row: Option<(String, String, Option<String>)> = crate::infrastructure::proposals_queries::proposals_73(&state.db, &id, &caller.branch_id).await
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
        return Err(invalid(
            "A rejected or expired proposal cannot be signed.".to_owned(),
        ));
    }
    let already: bool = crate::infrastructure::proposals_queries::proposals_74(&state.db, &id).await
    .unwrap_or(false);
    if already {
        return Err(Failure::new(
            409,
            ErrorBody {
                error: "already_signed".to_owned(),
                message: "An administrator has already signed this proposal.".to_owned(),
            },
        ));
    }

    let version_content: Option<serde_json::Value> = match &version_id {
        Some(version_id) => {
            crate::infrastructure::proposals_queries::proposals_75(&state.db, version_id).await
                .unwrap_or(None)
        }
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
        .get(http::header::USER_AGENT)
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

    crate::infrastructure::proposals_queries::proposals_76(&state.db, &id, &caller.staff_id, &ip, &ua, &evidence_hash, &signer_name, &signature_data).await
    .map_err(|error| {
        tracing::error!(%error, "admin proposal signature failed");
        unexpected()
    })?;

    let _ = crate::infrastructure::proposals_queries::proposals_77(&state.db, &id, &caller.staff_id, &signer_name).await;

    let heads = load_heads_for(&state.db, &caller, Some(&id), None).await?;
    assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)
}
