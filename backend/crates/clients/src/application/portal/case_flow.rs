pub use crate::domain::portal_case_flow_rules::*;
use http::{HeaderMap, HeaderValue};
use platform::Failure;
use runtime::ApiState;

// Client Portal case-flow endpoints:
//   * C.1 Journey dashboard (`/api/portal/dashboard`)
//   * C.2 Notifications, updates & reminders (`/api/portal/updates`, `/api/portal/reminders`)
//   * C.3 Documents list, upload/re-upload & download (`/api/portal/documents*`)
//   * C.4 Live study/program applications (`/api/portal/applications`)
//   * C.5 Live visa files (`/api/portal/visa`)

use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

use super::{api_err, is_uuid_like, require_portal_caller, ApiResult};

const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024; // 10 MB

// ---------------------------------------------------------------------------
// C.1 Journey Dashboard
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct DashboardBody {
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
pub struct StageStep {
    code: String,
    name: String,
    sort_order: i32,
    state: String, // "completed" | "current" | "upcoming"
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ActivityItem {
    id: String,
    kind: String,
    title: String,
    detail: String,
    occurred_at: String,
}

#[derive(sqlx::FromRow)]
pub struct DashboardClientRow {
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
pub struct RawStageRow {
    code: String,
    name: String,
    sort_order: i32,
}

#[derive(sqlx::FromRow)]
pub struct RejectedDocHint {
    id: String,
    doc_type: String,
    rejection_reason: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct OpenProposalHint {
    id: String,
    proposal_no: String,
    status: String,
}

#[derive(sqlx::FromRow)]
pub struct UnsignedContractHint {
    id: String,
    contract_no: String,
    kind: String,
}

#[derive(sqlx::FromRow)]
pub struct UnpaidInvoiceHint {
    id: String,
    invoice_no: String,
    currency: String,
    balance_minor: i64,
    due_on: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct UpcomingReminderHint {
    id: String,
    title: String,
    starts_at: String,
}

pub async fn dashboard(state: &ApiState, headers: HeaderMap) -> ApiResult<DashboardBody> {
    let caller = require_portal_caller(state, &headers)?;

    let client: DashboardClientRow = crate::infrastructure::portal_case_flow_queries::case_flow_1(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load dashboard."))?
    .ok_or_else(|| api_err(404, "not_found", "Client folio not found."))?;

    let raw_stages: Vec<RawStageRow> = crate::infrastructure::portal_case_flow_queries::case_flow_2(&state.db).await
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

    let unread_updates: i64 = crate::infrastructure::portal_case_flow_queries::case_flow_3(&state.db, caller.portal_user_id.to_string()).await
    .unwrap_or(0);

    let rejected_docs: Vec<RejectedDocHint> = crate::infrastructure::portal_case_flow_queries::case_flow_4(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let pending_documents: i64 = crate::infrastructure::portal_case_flow_queries::case_flow_5(&state.db, caller.client_id.to_string()).await
    .unwrap_or(0);

    let rejected_documents: i64 = crate::infrastructure::portal_case_flow_queries::case_flow_6(&state.db, caller.client_id.to_string()).await
    .unwrap_or(0);

    let open_proposals_list: Vec<OpenProposalHint> = crate::infrastructure::portal_case_flow_queries::case_flow_7(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let unsigned_contracts_list: Vec<UnsignedContractHint> = crate::infrastructure::portal_case_flow_queries::case_flow_8(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let unpaid_invoices_list: Vec<UnpaidInvoiceHint> = crate::infrastructure::portal_case_flow_queries::case_flow_9(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let active_applications: i64 = crate::infrastructure::portal_case_flow_queries::case_flow_10(&state.db, caller.client_id.to_string()).await
    .unwrap_or(0);

    let active_visa_files: i64 = crate::infrastructure::portal_case_flow_queries::case_flow_11(&state.db, caller.client_id.to_string()).await
    .unwrap_or(0);

    let upcoming_reminders_list: Vec<UpcomingReminderHint> = crate::infrastructure::portal_case_flow_queries::case_flow_12(&state.db, caller.client_id.to_string()).await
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
                .unwrap_or_else(|| {
                    "Your document was returned for correction. Tap to upload a clearer copy."
                        .to_owned()
                }),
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
            detail: format!(
                "Contract ({}) is ready for your electronic signature.",
                contract.kind.replace('_', " ")
            ),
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
            detail: format!(
                "Status: {}. Confirm it or leave a comment for your consultant.",
                prop.status.replace('_', " ")
            ),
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

    let recent_activity: Vec<ActivityItem> = crate::infrastructure::portal_case_flow_queries::case_flow_13(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    Ok(DashboardBody {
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
    })
}

// ---------------------------------------------------------------------------
// C.2 Notifications, Updates & Reminders
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct UpdatesBody {
    unread_count: i64,
    notifications: Vec<NotificationItem>,
    stage_history: Vec<StageHistoryItem>,
    engagements: Vec<EngagementItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct NotificationItem {
    id: String,
    kind: String,
    title: String,
    body: Option<String>,
    link: Option<String>,
    read_at: Option<String>,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct StageHistoryItem {
    id: String,
    stage_name: String,
    notes: Option<String>,
    changed_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct EngagementItem {
    id: String,
    kind: String,
    summary: String,
    staff_name: String,
    occurred_at: String,
}

pub async fn updates(state: &ApiState, headers: HeaderMap) -> ApiResult<UpdatesBody> {
    let caller = require_portal_caller(state, &headers)?;

    let notifications: Vec<NotificationItem> = crate::infrastructure::portal_case_flow_queries::case_flow_14(&state.db, caller.portal_user_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load notifications."))?;

    let unread_count = notifications.iter().filter(|n| n.read_at.is_none()).count() as i64;

    let stage_history: Vec<StageHistoryItem> = crate::infrastructure::portal_case_flow_queries::case_flow_15(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let engagements: Vec<EngagementItem> = crate::infrastructure::portal_case_flow_queries::case_flow_16(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    Ok(UpdatesBody {
        unread_count,
        notifications,
        stage_history,
        engagements,
    })
}

pub async fn mark_update_read(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> ApiResult<ReadReceipt> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid notification id."));
    }
    let res = crate::infrastructure::portal_case_flow_queries::case_flow_17(&state.db, &id, caller.portal_user_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to update notification."))?;

    Ok(ReadReceipt {
        updated: res.rows_affected(),
    })
}

pub async fn mark_all_updates_read(state: &ApiState, headers: HeaderMap) -> ApiResult<ReadReceipt> {
    let caller = require_portal_caller(state, &headers)?;
    let res = crate::infrastructure::portal_case_flow_queries::case_flow_18(&state.db, caller.portal_user_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to mark notifications read."))?;

    Ok(ReadReceipt {
        updated: res.rows_affected(),
    })
}

#[derive(Serialize)]
pub struct RemindersBody {
    expiring_documents: Vec<ExpiringDocumentItem>,
    appointments: Vec<AppointmentItem>,
    payment_deadlines: Vec<PaymentDeadlineItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ExpiringDocumentItem {
    id: String,
    file_name: String,
    document_type: String,
    expires_on: String,
    review_status: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AppointmentItem {
    id: String,
    kind: String,
    title: String,
    starts_at: String,
    ends_at: Option<String>,
    officer_name: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PaymentDeadlineItem {
    id: String,
    invoice_no: String,
    currency: String,
    balance_minor: i64,
    due_on: String,
}

pub async fn reminders(state: &ApiState, headers: HeaderMap) -> ApiResult<RemindersBody> {
    let caller = require_portal_caller(state, &headers)?;

    let expiring_documents: Vec<ExpiringDocumentItem> = crate::infrastructure::portal_case_flow_queries::case_flow_19(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let appointments: Vec<AppointmentItem> = crate::infrastructure::portal_case_flow_queries::case_flow_20(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let payment_deadlines: Vec<PaymentDeadlineItem> = crate::infrastructure::portal_case_flow_queries::case_flow_21(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    Ok(RemindersBody {
        expiring_documents,
        appointments,
        payment_deadlines,
    })
}

// ---------------------------------------------------------------------------
// C.3 Documents: List, Upload / Re-upload, Download
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct DocumentsBody {
    document_types: Vec<DocumentTypeOption>,
    documents: Vec<PortalDocumentItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct DocumentTypeOption {
    id: String,
    code: String,
    name: String,
    requires_expiry: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalDocumentItem {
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

pub async fn list_documents(state: &ApiState, headers: HeaderMap) -> ApiResult<DocumentsBody> {
    let caller = require_portal_caller(state, &headers)?;

    let document_types: Vec<DocumentTypeOption> = crate::infrastructure::portal_case_flow_queries::case_flow_22(&state.db).await
    .unwrap_or_default();

    let documents: Vec<PortalDocumentItem> = crate::infrastructure::portal_case_flow_queries::case_flow_23(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load documents."))?;

    Ok(DocumentsBody {
        document_types,
        documents,
    })
}

pub async fn upload_document(
    state: &ApiState,
    headers: HeaderMap,
    body: UploadDocumentRequest,
) -> ApiResult<PortalDocumentItem> {
    let caller = require_portal_caller(state, &headers)?;

    if !is_uuid_like(&body.document_type_id) {
        return Err(api_err(
            400,
            "invalid_document_type",
            "Please select a valid document type.",
        ));
    }

    let safe_name = sanitize_file_name(&body.file_name);
    if !is_allowed_extension(&safe_name) {
        return Err(api_err(
            400,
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
        .map_err(|_| api_err(400, "invalid_file_data", "Could not decode uploaded file."))?;

    if bytes.is_empty() {
        return Err(api_err(400, "empty_file", "Uploaded file is empty."));
    }
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(api_err(
            413,
            "file_too_large",
            "File exceeds the 10 MB upload limit.",
        ));
    }

    // Verify document_type exists
    let dt_name: Option<String> = crate::infrastructure::portal_case_flow_queries::case_flow_24(&state.db, &body.document_type_id).await
    .map_err(|_| api_err(500, "db_error", "Database error."))?;
    let Some(doc_type_name) = dt_name else {
        return Err(api_err(
            400,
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
            return Err(api_err(
                400,
                "invalid_id",
                "Invalid document id to replace.",
            ));
        }
        let owned: Option<String> = crate::infrastructure::portal_case_flow_queries::case_flow_25(&state.db, old_id, caller.client_id.to_string()).await
        .map_err(|_| api_err(500, "db_error", "Database error."))?;
        if owned.is_none() {
            return Err(api_err(
                404,
                "not_found",
                "Document to replace was not found.",
            ));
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
    let dir = PathBuf::from(&state.upload_dir)
        .join("portal")
        .join(caller.client_id.to_string());
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| api_err(500, "storage_error", "Could not prepare upload storage."))?;

    let disk_name = format!("{}-{}", &checksum[..16], safe_name.replace(' ', "_"));
    let disk_path = dir.join(&disk_name);
    tokio::fs::write(&disk_path, &bytes)
        .await
        .map_err(|_| api_err(500, "storage_error", "Could not save uploaded file."))?;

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
    let storage_key = format!(
        "{}-{}",
        unique_key,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );

    let inserted: PortalDocumentItem = crate::infrastructure::portal_case_flow_queries::case_flow_26(&state.db, caller.client_id.to_string(), &body.document_type_id, &safe_name, &storage_key, mime, bytes.len() as i64, &checksum, expires_clean.unwrap_or(""), caller.portal_user_id.to_string(), replaces_id.as_deref().unwrap_or(""), &doc_type_name).await
    .map_err(|_| api_err(500, "db_error", "Failed to record uploaded document."))?;

    // If re-uploading a rejected document, also store a copy under the exact storage_key filename
    // (or rename disk_path) so download finds it cleanly.
    let final_disk_name = storage_key.rsplit('/').next().unwrap_or(&disk_name);
    let final_disk_path = dir.join(final_disk_name);
    let _ = tokio::fs::rename(&disk_path, &final_disk_path).await;

    Ok(inserted)
}

#[derive(sqlx::FromRow)]
pub struct DownloadDocRow {
    file_name: String,
    storage_key: String,
    mime_type: Option<String>,
}

pub async fn download_document(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> Result<platform::FileDownload, Failure> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid document id."));
    }

    let doc: Option<DownloadDocRow> = crate::infrastructure::portal_case_flow_queries::case_flow_27(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load document."))?;

    let Some(doc) = doc else {
        return Err(api_err(404, "not_found", "Document not found."));
    };

    let disk_name = doc.storage_key.rsplit('/').next().unwrap_or(&doc.file_name);
    let path = PathBuf::from(&state.upload_dir)
        .join("portal")
        .join(caller.client_id.to_string())
        .join(disk_name);

    let bytes = tokio::fs::read(&path).await.map_err(|_| {
        api_err(
            404,
            "file_missing",
            "Document file is not stored on this server yet.",
        )
    })?;

    let content_type = doc
        .mime_type
        .as_deref()
        .filter(|m| HeaderValue::from_str(m).is_ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let safe_disp = sanitize_file_name(&doc.file_name).replace('"', "");
    let disp = format!("attachment; filename=\"{safe_disp}\"");
    let content_disposition = if HeaderValue::from_str(&disp).is_ok() {
        disp
    } else {
        "attachment".to_owned()
    };

    Ok(platform::FileDownload {
        bytes,
        content_type,
        content_disposition,
    })
}

// ---------------------------------------------------------------------------
// C.4 Live Study / Program Applications
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalApplicationItem {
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
pub struct ApplicationsBody {
    applications: Vec<PortalApplicationItem>,
}

pub async fn list_applications(
    state: &ApiState,
    headers: HeaderMap,
) -> ApiResult<ApplicationsBody> {
    let caller = require_portal_caller(state, &headers)?;

    let applications: Vec<PortalApplicationItem> = crate::infrastructure::portal_case_flow_queries::case_flow_28(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load applications."))?;

    Ok(ApplicationsBody { applications })
}

// ---------------------------------------------------------------------------
// C.5 Live Visa Progress Tracking
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalVisaFileItem {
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
pub struct VisaFilesBody {
    visa_files: Vec<PortalVisaFileItem>,
}

pub async fn list_visa_files(state: &ApiState, headers: HeaderMap) -> ApiResult<VisaFilesBody> {
    let caller = require_portal_caller(state, &headers)?;

    let visa_files: Vec<PortalVisaFileItem> = crate::infrastructure::portal_case_flow_queries::case_flow_29(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load visa files."))?;

    Ok(VisaFilesBody { visa_files })
}
