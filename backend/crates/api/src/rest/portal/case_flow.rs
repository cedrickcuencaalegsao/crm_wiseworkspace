//! Client Portal case-flow endpoints:
//!   * C.1 Journey dashboard (`/api/portal/dashboard`)
//!   * C.2 Notifications, updates & reminders (`/api/portal/updates`, `/api/portal/reminders`)
//!   * C.3 Documents list, upload/re-upload & download (`/api/portal/documents*`)
//!   * C.4 Live study/program applications (`/api/portal/applications`)
//!   * C.5 Live visa files (`/api/portal/visa`)

use std::{path::PathBuf, sync::Arc};

use axum::{
    body::Body,
    extract::{Path, State},
    http::{
        header::{CONTENT_DISPOSITION, CONTENT_TYPE},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::Response,
    Json,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ApiState;

use super::{api_err, is_uuid_like, require_portal_caller, ApiResult, ErrorBody};

const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024; // 10 MB

// ---------------------------------------------------------------------------
// C.1 Journey Dashboard
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct DashboardBody {
    client_no: String,
    full_name: String,
    status: String,
    current_stage_code: Option<String>,
    current_stage_name: Option<String>,
    destination_country: Option<String>,
    case_officer: Option<String>,
    stages: Vec<StageStep>,
    next_actions: Vec<NextAction>,
    counts: DashboardCounts,
    recent_activity: Vec<ActivityItem>,
}

#[derive(Serialize, sqlx::FromRow)]
struct StageStep {
    code: String,
    name: String,
    sort_order: i32,
    state: String, // "completed" | "current" | "upcoming"
}

#[derive(Serialize)]
struct NextAction {
    id: String,
    kind: String, // "document" | "proposal" | "contract" | "payment" | "message" | "reminder"
    priority: String, // "urgent" | "high" | "normal"
    title: String,
    detail: String,
    route: String,
    cta: String,
}

#[derive(Serialize)]
struct DashboardCounts {
    unread_updates: i64,
    pending_documents: i64,
    rejected_documents: i64,
    open_proposals: i64,
    unsigned_contracts: i64,
    unpaid_invoices: i64,
    active_applications: i64,
    active_visa_files: i64,
    upcoming_reminders: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct ActivityItem {
    id: String,
    kind: String,
    title: String,
    detail: String,
    occurred_at: String,
}

#[derive(sqlx::FromRow)]
struct DashboardClientRow {
    client_no: String,
    full_name: String,
    status: String,
    stage_code: Option<String>,
    stage_name: Option<String>,
    stage_sort_order: Option<i32>,
    destination_country: Option<String>,
    case_officer: Option<String>,
}

#[derive(sqlx::FromRow)]
struct RawStageRow {
    code: String,
    name: String,
    sort_order: i32,
}

#[derive(sqlx::FromRow)]
struct RejectedDocHint {
    id: String,
    doc_type: String,
    rejection_reason: Option<String>,
}

#[derive(sqlx::FromRow)]
struct OpenProposalHint {
    id: String,
    proposal_no: String,
    status: String,
}

#[derive(sqlx::FromRow)]
struct UnsignedContractHint {
    id: String,
    contract_no: String,
    kind: String,
}

#[derive(sqlx::FromRow)]
struct UnpaidInvoiceHint {
    id: String,
    invoice_no: String,
    currency: String,
    balance_minor: i64,
    due_on: Option<String>,
}

#[derive(sqlx::FromRow)]
struct UpcomingReminderHint {
    id: String,
    title: String,
    starts_at: String,
}

pub(super) async fn dashboard(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<DashboardBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let client: DashboardClientRow = sqlx::query_as(
        r#"
        SELECT c.client_no,
               TRIM(CONCAT_WS(' ', c.first_name, c.last_name)) AS full_name,
               c.status,
               st.code::text AS stage_code,
               st.name AS stage_name,
               st.sort_order AS stage_sort_order,
               dest.name AS destination_country,
               TRIM(CONCAT_WS(' ', co.first_name, co.last_name)) AS case_officer
        FROM clients c
        LEFT JOIN stages st ON st.id = c.stage_id
        LEFT JOIN countries dest ON dest.id = c.destination_country_id
        LEFT JOIN staff_users co ON co.id = c.case_officer_id
        WHERE c.id::text = $1
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load dashboard."))?
    .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "not_found", "Client folio not found."))?;

    let raw_stages: Vec<RawStageRow> = sqlx::query_as(
        r#"
        SELECT code::text AS code, name, sort_order
        FROM stages
        WHERE scope = 'client' AND is_active = TRUE
        ORDER BY sort_order ASC, name ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let current_order = client.stage_sort_order;
    let stages: Vec<StageStep> = raw_stages
        .into_iter()
        .map(|st| {
            let state_str = match (client.stage_code.as_deref(), current_order) {
                (Some(cur), _) if cur.eq_ignore_ascii_case(&st.code) => "current",
                (_, Some(cur_ord)) if st.sort_order < cur_ord => "completed",
                _ => "upcoming",
            };
            StageStep {
                code: st.code,
                name: st.name,
                sort_order: st.sort_order,
                state: state_str.to_owned(),
            }
        })
        .collect();

    let unread_updates: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE recipient_type = 'portal' AND recipient_id::text = $1 AND read_at IS NULL",
    )
    .bind(caller.portal_user_id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let rejected_docs: Vec<RejectedDocHint> = sqlx::query_as(
        r#"
        SELECT d.id::text AS id, dt.name AS doc_type, d.rejection_reason
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1 AND d.review_status = 'rejected'
        ORDER BY d.updated_at DESC
        LIMIT 5
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let pending_documents: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_documents WHERE client_id::text = $1 AND review_status = 'pending'",
    )
    .bind(caller.client_id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let rejected_documents: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_documents WHERE client_id::text = $1 AND review_status = 'rejected'",
    )
    .bind(caller.client_id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let open_proposals_list: Vec<OpenProposalHint> = sqlx::query_as(
        r#"
        SELECT id::text AS id, proposal_no, status
        FROM proposals
        WHERE client_id::text = $1 AND status IN ('sent', 'viewed', 'negotiation')
        ORDER BY created_at DESC
        LIMIT 5
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let unsigned_contracts_list: Vec<UnsignedContractHint> = sqlx::query_as(
        r#"
        SELECT id::text AS id, contract_no, kind
        FROM contracts
        WHERE client_id::text = $1 AND status = 'sent' AND signed_at IS NULL
        ORDER BY created_at DESC
        LIMIT 5
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let unpaid_invoices_list: Vec<UnpaidInvoiceHint> = sqlx::query_as(
        r#"
        SELECT i.id::text AS id,
               i.invoice_no,
               i.currency::text AS currency,
               GREATEST(i.total_minor - COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0), 0)::bigint AS balance_minor,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on
        FROM invoices i
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.client_id::text = $1 AND i.status IN ('issued', 'partially_paid')
        GROUP BY i.id
        HAVING i.total_minor > COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)
        ORDER BY i.due_on ASC NULLS LAST, i.created_at DESC
        LIMIT 5
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let active_applications: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_applications WHERE client_id::text = $1 AND status NOT IN ('declined')",
    )
    .bind(caller.client_id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let active_visa_files: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_visa_files WHERE client_id::text = $1 AND status NOT IN ('refused')",
    )
    .bind(caller.client_id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let upcoming_reminders_list: Vec<UpcomingReminderHint> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               title,
               to_char(starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS starts_at
        FROM calendar_events
        WHERE related_type = 'client' AND related_id::text = $1 AND starts_at >= now()
        ORDER BY starts_at ASC
        LIMIT 5
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    // Compute clear, prioritized "what to do next" actions
    let mut next_actions: Vec<NextAction> = Vec::new();
    for doc in &rejected_docs {
        next_actions.push(NextAction {
            id: format!("doc-{}", doc.id),
            kind: "document".to_owned(),
            priority: "urgent".to_owned(),
            title: format!("Re-upload {}", doc.doc_type),
            detail: doc
                .rejection_reason
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Your document was returned for correction. Tap to upload a clearer copy.".to_owned()),
            route: "/portal/documents".to_owned(),
            cta: "Re-upload document".to_owned(),
        });
    }
    for contract in &unsigned_contracts_list {
        next_actions.push(NextAction {
            id: format!("contract-{}", contract.id),
            kind: "contract".to_owned(),
            priority: "high".to_owned(),
            title: format!("Sign contract {}", contract.contract_no),
            detail: format!("Contract ({}) is ready for your electronic signature.", contract.kind.replace('_', " ")),
            route: format!("/portal/contracts/{}", contract.id),
            cta: "Review & sign".to_owned(),
        });
    }
    for prop in &open_proposals_list {
        next_actions.push(NextAction {
            id: format!("proposal-{}", prop.id),
            kind: "proposal".to_owned(),
            priority: "high".to_owned(),
            title: format!("Review proposal {}", prop.proposal_no),
            detail: format!("Status: {}. Confirm it or leave a comment for your consultant.", prop.status.replace('_', " ")),
            route: format!("/portal/proposals/{}", prop.id),
            cta: "Open proposal".to_owned(),
        });
    }
    for inv in &unpaid_invoices_list {
        let due_note = inv
            .due_on
            .as_deref()
            .map(|d| format!(" · Due {d}"))
            .unwrap_or_default();
        next_actions.push(NextAction {
            id: format!("invoice-{}", inv.id),
            kind: "payment".to_owned(),
            priority: "high".to_owned(),
            title: format!("Pay invoice {}", inv.invoice_no),
            detail: format!(
                "Balance due: {} {:.2}{}",
                inv.currency,
                (inv.balance_minor as f64) / 100.0,
                due_note
            ),
            route: "/portal/payments".to_owned(),
            cta: "View & pay".to_owned(),
        });
    }
    if let Some(rem) = upcoming_reminders_list.first() {
        next_actions.push(NextAction {
            id: format!("reminder-{}", rem.id),
            kind: "reminder".to_owned(),
            priority: "normal".to_owned(),
            title: rem.title.clone(),
            detail: format!("Scheduled for {}", rem.starts_at),
            route: "/portal/reminders".to_owned(),
            cta: "View reminders".to_owned(),
        });
    }

    let recent_activity: Vec<ActivityItem> = sqlx::query_as(
        r#"
        SELECT id, kind, title, detail, occurred_at
        FROM (
            SELECT e.id::text AS id,
                   e.kind,
                   INITCAP(e.kind) AS title,
                   e.summary AS detail,
                   to_char(e.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at,
                   e.occurred_at AS sort_at
            FROM client_engagements e
            WHERE e.client_id::text = $1
            UNION ALL
            SELECT h.id::text AS id,
                   'stage' AS kind,
                   'Stage moved to ' || s.name AS title,
                   COALESCE(h.notes, 'Your case progressed to ' || s.name || '.') AS detail,
                   to_char(h.changed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at,
                   h.changed_at AS sort_at
            FROM client_stage_history h
            JOIN stages s ON s.id = h.stage_id
            WHERE h.client_id::text = $1
        ) combined
        ORDER BY sort_at DESC
        LIMIT 8
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    Ok(Json(DashboardBody {
        client_no: client.client_no,
        full_name: client.full_name,
        status: client.status,
        current_stage_code: client.stage_code,
        current_stage_name: client.stage_name,
        destination_country: client.destination_country,
        case_officer: client.case_officer.filter(|s| !s.is_empty()),
        stages,
        next_actions,
        counts: DashboardCounts {
            unread_updates,
            pending_documents,
            rejected_documents,
            open_proposals: open_proposals_list.len() as i64,
            unsigned_contracts: unsigned_contracts_list.len() as i64,
            unpaid_invoices: unpaid_invoices_list.len() as i64,
            active_applications,
            active_visa_files,
            upcoming_reminders: upcoming_reminders_list.len() as i64,
        },
        recent_activity,
    }))
}

// ---------------------------------------------------------------------------
// C.2 Notifications, Updates & Reminders
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct UpdatesBody {
    unread_count: i64,
    notifications: Vec<NotificationItem>,
    stage_history: Vec<StageHistoryItem>,
    engagements: Vec<EngagementItem>,
}

#[derive(Serialize, sqlx::FromRow)]
struct NotificationItem {
    id: String,
    kind: String,
    title: String,
    body: Option<String>,
    link: Option<String>,
    read_at: Option<String>,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct StageHistoryItem {
    id: String,
    stage_name: String,
    notes: Option<String>,
    changed_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct EngagementItem {
    id: String,
    kind: String,
    summary: String,
    staff_name: String,
    occurred_at: String,
}

pub(super) async fn updates(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<UpdatesBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let notifications: Vec<NotificationItem> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               kind,
               title,
               body,
               link,
               to_char(read_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS read_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM notifications
        WHERE recipient_type = 'portal' AND recipient_id::text = $1
        ORDER BY created_at DESC, id DESC
        LIMIT 60
        "#,
    )
    .bind(caller.portal_user_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load notifications."))?;

    let unread_count = notifications.iter().filter(|n| n.read_at.is_none()).count() as i64;

    let stage_history: Vec<StageHistoryItem> = sqlx::query_as(
        r#"
        SELECT h.id::text AS id,
               s.name AS stage_name,
               h.notes,
               to_char(h.changed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS changed_at
        FROM client_stage_history h
        JOIN stages s ON s.id = h.stage_id
        WHERE h.client_id::text = $1
        ORDER BY h.changed_at DESC
        LIMIT 30
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let engagements: Vec<EngagementItem> = sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.kind,
               e.summary,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS staff_name,
               to_char(e.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at
        FROM client_engagements e
        JOIN staff_users su ON su.id = e.staff_id
        WHERE e.client_id::text = $1
        ORDER BY e.occurred_at DESC
        LIMIT 30
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    Ok(Json(UpdatesBody {
        unread_count,
        notifications,
        stage_history,
        engagements,
    }))
}

#[derive(Serialize)]
pub(super) struct ReadReceipt {
    updated: u64,
}

pub(super) async fn mark_update_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ReadReceipt> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid notification id."));
    }
    let res = sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = COALESCE(read_at, now())
        WHERE id::text = $1 AND recipient_type = 'portal' AND recipient_id::text = $2
        "#,
    )
    .bind(&id)
    .bind(caller.portal_user_id.to_string())
    .execute(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to update notification."))?;

    Ok(Json(ReadReceipt {
        updated: res.rows_affected(),
    }))
}

pub(super) async fn mark_all_updates_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ReadReceipt> {
    let caller = require_portal_caller(&state, &headers)?;
    let res = sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = now()
        WHERE recipient_type = 'portal' AND recipient_id::text = $1 AND read_at IS NULL
        "#,
    )
    .bind(caller.portal_user_id.to_string())
    .execute(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to mark notifications read."))?;

    Ok(Json(ReadReceipt {
        updated: res.rows_affected(),
    }))
}

#[derive(Serialize)]
pub(super) struct RemindersBody {
    expiring_documents: Vec<ExpiringDocumentItem>,
    appointments: Vec<AppointmentItem>,
    payment_deadlines: Vec<PaymentDeadlineItem>,
}

#[derive(Serialize, sqlx::FromRow)]
struct ExpiringDocumentItem {
    id: String,
    file_name: String,
    document_type: String,
    expires_on: String,
    review_status: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct AppointmentItem {
    id: String,
    kind: String,
    title: String,
    starts_at: String,
    ends_at: Option<String>,
    officer_name: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct PaymentDeadlineItem {
    id: String,
    invoice_no: String,
    currency: String,
    balance_minor: i64,
    due_on: String,
}

pub(super) async fn reminders(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<RemindersBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let expiring_documents: Vec<ExpiringDocumentItem> = sqlx::query_as(
        r#"
        SELECT d.id::text AS id,
               d.file_name,
               dt.name AS document_type,
               to_char(d.expires_on, 'YYYY-MM-DD') AS expires_on,
               d.review_status
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1 AND d.expires_on IS NOT NULL
        ORDER BY d.expires_on ASC
        LIMIT 30
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let appointments: Vec<AppointmentItem> = sqlx::query_as(
        r#"
        SELECT ce.id::text AS id,
               ce.kind,
               ce.title,
               to_char(ce.starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS starts_at,
               to_char(ce.ends_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS ends_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS officer_name
        FROM calendar_events ce
        JOIN staff_users su ON su.id = ce.owner_id
        WHERE ce.related_type = 'client' AND ce.related_id::text = $1
        ORDER BY ce.starts_at ASC
        LIMIT 30
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let payment_deadlines: Vec<PaymentDeadlineItem> = sqlx::query_as(
        r#"
        SELECT i.id::text AS id,
               i.invoice_no,
               i.currency::text AS currency,
               GREATEST(i.total_minor - COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0), 0)::bigint AS balance_minor,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on
        FROM invoices i
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.client_id::text = $1 AND i.due_on IS NOT NULL AND i.status IN ('issued', 'partially_paid')
        GROUP BY i.id
        HAVING i.total_minor > COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)
        ORDER BY i.due_on ASC
        LIMIT 20
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    Ok(Json(RemindersBody {
        expiring_documents,
        appointments,
        payment_deadlines,
    }))
}

// ---------------------------------------------------------------------------
// C.3 Documents: List, Upload / Re-upload, Download
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct DocumentsBody {
    document_types: Vec<DocumentTypeOption>,
    documents: Vec<PortalDocumentItem>,
}

#[derive(Serialize, sqlx::FromRow)]
struct DocumentTypeOption {
    id: String,
    code: String,
    name: String,
    requires_expiry: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct PortalDocumentItem {
    id: String,
    document_type_id: String,
    document_type_name: String,
    file_name: String,
    mime_type: Option<String>,
    size_bytes: Option<i64>,
    storage_status: String,
    review_status: String,
    rejection_reason: Option<String>,
    expires_on: Option<String>,
    replaces_document_id: Option<String>,
    created_at: String,
}

pub(super) async fn list_documents(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<DocumentsBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let document_types: Vec<DocumentTypeOption> = sqlx::query_as(
        r#"
        SELECT id::text AS id, code::text AS code, name, requires_expiry
        FROM document_types
        WHERE is_active = TRUE
        ORDER BY name ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let documents: Vec<PortalDocumentItem> = sqlx::query_as(
        r#"
        SELECT d.id::text AS id,
               d.document_type_id::text AS document_type_id,
               dt.name AS document_type_name,
               d.file_name,
               d.mime_type,
               d.size_bytes,
               d.status AS storage_status,
               d.review_status,
               d.rejection_reason,
               to_char(d.expires_on, 'YYYY-MM-DD') AS expires_on,
               d.replaces_document_id::text AS replaces_document_id,
               to_char(d.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1
        ORDER BY
            CASE d.review_status WHEN 'rejected' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END,
            d.created_at DESC,
            d.id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load documents."))?;

    Ok(Json(DocumentsBody {
        document_types,
        documents,
    }))
}

#[derive(Deserialize)]
pub(super) struct UploadDocumentRequest {
    document_type_id: String,
    file_name: String,
    #[serde(default)]
    mime_type: Option<String>,
    content_base64: String,
    #[serde(default)]
    expires_on: Option<String>,
    #[serde(default)]
    replaces_document_id: Option<String>,
}

fn sanitize_file_name(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("document")
        .trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        "document.bin".to_owned()
    } else if trimmed.len() > 140 {
        trimmed[..140].to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn is_allowed_extension(file_name: &str) -> bool {
    let ext = file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "pdf" | "png" | "jpg" | "jpeg" | "webp" | "doc" | "docx" | "xls" | "xlsx" | "txt"
    )
}

pub(super) async fn upload_document(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<UploadDocumentRequest>,
) -> ApiResult<PortalDocumentItem> {
    let caller = require_portal_caller(&state, &headers)?;

    if !is_uuid_like(&body.document_type_id) {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "invalid_document_type",
            "Please select a valid document type.",
        ));
    }

    let safe_name = sanitize_file_name(&body.file_name);
    if !is_allowed_extension(&safe_name) {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "unsupported_file",
            "Supported file types: PDF, PNG, JPG, WEBP, DOC, DOCX, XLS, XLSX, TXT.",
        ));
    }

    let raw_b64 = body
        .content_base64
        .trim()
        .split_once(",")
        .map(|(_, data)| data)
        .unwrap_or(body.content_base64.trim());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw_b64)
        .map_err(|_| api_err(StatusCode::BAD_REQUEST, "invalid_file_data", "Could not decode uploaded file."))?;

    if bytes.is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "empty_file", "Uploaded file is empty."));
    }
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(api_err(
            StatusCode::PAYLOAD_TOO_LARGE,
            "file_too_large",
            "File exceeds the 10 MB upload limit.",
        ));
    }

    // Verify document_type exists
    let dt_name: Option<String> = sqlx::query_scalar(
        "SELECT name FROM document_types WHERE id::text = $1 AND is_active = TRUE",
    )
    .bind(&body.document_type_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error."))?;
    let Some(doc_type_name) = dt_name else {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "unknown_document_type",
            "Selected document type does not exist.",
        ));
    };

    // If re-uploading, ensure the replaced document belongs to this client
    let replaces_id = body
        .replaces_document_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(ref old_id) = replaces_id {
        if !is_uuid_like(old_id) {
            return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid document id to replace."));
        }
        let owned: Option<String> = sqlx::query_scalar(
            "SELECT id::text FROM client_documents WHERE id::text = $1 AND client_id::text = $2",
        )
        .bind(old_id)
        .bind(caller.client_id.to_string())
        .fetch_optional(&state.db)
        .await
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error."))?;
        if owned.is_none() {
            return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Document to replace was not found."));
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let checksum = hex::encode(hasher.finalize());

    let unique_key = format!(
        "portal/{}/{}-{}",
        caller.client_id,
        &checksum[..16],
        safe_name.replace(' ', "_")
    );
    let dir = PathBuf::from(&state.upload_dir).join("portal").join(caller.client_id.to_string());
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "storage_error", "Could not prepare upload storage."))?;

    let disk_name = format!("{}-{}", &checksum[..16], safe_name.replace(' ', "_"));
    let disk_path = dir.join(&disk_name);
    tokio::fs::write(&disk_path, &bytes)
        .await
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "storage_error", "Could not save uploaded file."))?;

    let expires_clean = body
        .expires_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mime = body
        .mime_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("application/octet-stream");

    // Append a unique suffix if checksum+filename collided with an existing storage_key
    let storage_key = format!("{}-{}", unique_key, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));

    let inserted: PortalDocumentItem = sqlx::query_as(
        r#"
        INSERT INTO client_documents (
            client_id, document_type_id, file_name, storage_key, mime_type,
            size_bytes, checksum_sha256, status, review_status, rejection_reason,
            expires_on, uploader_type, uploader_id, replaces_document_id
        )
        VALUES (
            $1::uuid, $2::uuid, $3, $4, $5,
            $6, $7, 'stored', 'pending', NULL,
            NULLIF($8, '')::date, 'portal', $9::uuid, NULLIF($10, '')::uuid
        )
        RETURNING
            id::text AS id,
            document_type_id::text AS document_type_id,
            $11::text AS document_type_name,
            file_name,
            mime_type,
            size_bytes,
            status AS storage_status,
            review_status,
            rejection_reason,
            to_char(expires_on, 'YYYY-MM-DD') AS expires_on,
            replaces_document_id::text AS replaces_document_id,
            to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        "#,
    )
    .bind(caller.client_id.to_string())
    .bind(&body.document_type_id)
    .bind(&safe_name)
    .bind(&storage_key)
    .bind(mime)
    .bind(bytes.len() as i64)
    .bind(&checksum)
    .bind(expires_clean.unwrap_or(""))
    .bind(caller.portal_user_id.to_string())
    .bind(replaces_id.as_deref().unwrap_or(""))
    .bind(&doc_type_name)
    .fetch_one(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to record uploaded document."))?;

    // If re-uploading a rejected document, also store a copy under the exact storage_key filename
    // (or rename disk_path) so download finds it cleanly.
    let final_disk_name = storage_key.rsplit('/').next().unwrap_or(&disk_name);
    let final_disk_path = dir.join(final_disk_name);
    let _ = tokio::fs::rename(&disk_path, &final_disk_path).await;

    Ok(Json(inserted))
}

#[derive(sqlx::FromRow)]
struct DownloadDocRow {
    file_name: String,
    storage_key: String,
    mime_type: Option<String>,
}

pub(super) async fn download_document(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, (StatusCode, Json<ErrorBody>)> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid document id."));
    }

    let doc: Option<DownloadDocRow> = sqlx::query_as(
        r#"
        SELECT file_name, storage_key, mime_type
        FROM client_documents
        WHERE id::text = $1 AND client_id::text = $2
        "#,
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load document."))?;

    let Some(doc) = doc else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Document not found."));
    };

    let disk_name = doc.storage_key.rsplit('/').next().unwrap_or(&doc.file_name);
    let path = PathBuf::from(&state.upload_dir)
        .join("portal")
        .join(caller.client_id.to_string())
        .join(disk_name);

    let bytes = tokio::fs::read(&path).await.map_err(|_| {
        api_err(
            StatusCode::NOT_FOUND,
            "file_missing",
            "Document file is not stored on this server yet.",
        )
    })?;

    let content_type = doc
        .mime_type
        .as_deref()
        .and_then(|m| HeaderValue::from_str(m).ok())
        .unwrap_or_else(|| HeaderValue::from_static("application/octet-stream"));
    let safe_disp = sanitize_file_name(&doc.file_name).replace('"', "");
    let disp = HeaderValue::from_str(&format!("attachment; filename=\"{safe_disp}\""))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    let mut resp = Response::new(Body::from(bytes));
    resp.headers_mut().insert(CONTENT_TYPE, content_type);
    resp.headers_mut().insert(CONTENT_DISPOSITION, disp);
    Ok(resp)
}

// ---------------------------------------------------------------------------
// C.4 Live Study / Program Applications
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct PortalApplicationItem {
    id: String,
    application_no: String,
    school_name: String,
    program_name: String,
    destination_country: Option<String>,
    intake_term: Option<String>,
    status: String,
    submitted_at: Option<String>,
    offer_received_at: Option<String>,
    enrolled_at: Option<String>,
    notes: Option<String>,
    milestones: serde_json::Value,
    officer_name: Option<String>,
    updated_at: String,
}

#[derive(Serialize)]
pub(super) struct ApplicationsBody {
    applications: Vec<PortalApplicationItem>,
}

pub(super) async fn list_applications(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ApplicationsBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let applications: Vec<PortalApplicationItem> = sqlx::query_as(
        r#"
        SELECT a.id::text AS id,
               a.application_no,
               a.school_name,
               a.program_name,
               a.destination_country,
               a.intake_term,
               a.status,
               to_char(a.submitted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS submitted_at,
               to_char(a.offer_received_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS offer_received_at,
               to_char(a.enrolled_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS enrolled_at,
               a.notes,
               a.milestones,
               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '') AS officer_name,
               to_char(a.updated_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS updated_at
        FROM client_applications a
        LEFT JOIN staff_users su ON su.id = a.assigned_officer_id
        WHERE a.client_id::text = $1
        ORDER BY a.updated_at DESC, a.id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load applications."))?;

    Ok(Json(ApplicationsBody { applications }))
}

// ---------------------------------------------------------------------------
// C.5 Live Visa Progress Tracking
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct PortalVisaFileItem {
    id: String,
    visa_no: String,
    visa_type: String,
    destination_country: String,
    embassy_or_center: Option<String>,
    status: String,
    lodged_at: Option<String>,
    biometrics_at: Option<String>,
    decision_at: Option<String>,
    visa_expires_on: Option<String>,
    notes: Option<String>,
    milestones: serde_json::Value,
    officer_name: Option<String>,
    updated_at: String,
}

#[derive(Serialize)]
pub(super) struct VisaFilesBody {
    visa_files: Vec<PortalVisaFileItem>,
}

pub(super) async fn list_visa_files(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<VisaFilesBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let visa_files: Vec<PortalVisaFileItem> = sqlx::query_as(
        r#"
        SELECT v.id::text AS id,
               v.visa_no,
               v.visa_type,
               v.destination_country,
               v.embassy_or_center,
               v.status,
               to_char(v.lodged_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS lodged_at,
               to_char(v.biometrics_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS biometrics_at,
               to_char(v.decision_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS decision_at,
               to_char(v.visa_expires_on, 'YYYY-MM-DD') AS visa_expires_on,
               v.notes,
               v.milestones,
               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '') AS officer_name,
               to_char(v.updated_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS updated_at
        FROM client_visa_files v
        LEFT JOIN staff_users su ON su.id = v.assigned_officer_id
        WHERE v.client_id::text = $1
        ORDER BY v.updated_at DESC, v.id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load visa files."))?;

    Ok(Json(VisaFilesBody { visa_files }))
}
