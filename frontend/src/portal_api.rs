//! HTTP client for all Client Portal endpoints (`/api/portal/*` and `/api/auth/client/invite`).

use serde::{Deserialize, Serialize};

use crate::hooks::use_auth::ClientSession;

#[derive(Clone, Debug, PartialEq)]
pub enum PortalApiError {
    Unauthorized,
    Message(String),
}

impl PortalApiError {
    pub fn message(&self) -> &str {
        match self {
            Self::Unauthorized => "Your session has expired. Please sign in again.",
            Self::Message(m) => m.as_str(),
        }
    }
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    message: String,
}

async fn read_error(response: reqwest::Response, fallback: &str) -> PortalApiError {
    let status = response.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return PortalApiError::Unauthorized;
    }
    let message = response
        .json::<ErrorBody>()
        .await
        .ok()
        .map(|b| b.message)
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| format!("{fallback} ({status})."));
    PortalApiError::Message(message)
}

async fn get_json<T: for<'de> Deserialize<'de>>(
    path: &str,
    access_token: &str,
    fallback: &str,
) -> Result<T, PortalApiError> {
    let response = reqwest::Client::new()
        .get(crate::api_url(path))
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|_| {
            PortalApiError::Message("Can't reach the server. Please try again.".to_owned())
        })?;
    if response.status().is_success() {
        return response
            .json::<T>()
            .await
            .map_err(|_| PortalApiError::Message(format!("Could not read {fallback} response.")));
    }
    Err(read_error(response, fallback).await)
}

async fn post_json<B: Serialize, T: for<'de> Deserialize<'de>>(
    path: &str,
    access_token: &str,
    body: &B,
    fallback: &str,
) -> Result<T, PortalApiError> {
    let response = reqwest::Client::new()
        .post(crate::api_url(path))
        .bearer_auth(access_token)
        .json(body)
        .send()
        .await
        .map_err(|_| {
            PortalApiError::Message("Can't reach the server. Please try again.".to_owned())
        })?;
    if response.status().is_success() {
        return response
            .json::<T>()
            .await
            .map_err(|_| PortalApiError::Message(format!("Could not read {fallback} response.")));
    }
    Err(read_error(response, fallback).await)
}

async fn post_empty<T: for<'de> Deserialize<'de>>(
    path: &str,
    access_token: &str,
    fallback: &str,
) -> Result<T, PortalApiError> {
    let response = reqwest::Client::new()
        .post(crate::api_url(path))
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|_| {
            PortalApiError::Message("Can't reach the server. Please try again.".to_owned())
        })?;
    if response.status().is_success() {
        return response
            .json::<T>()
            .await
            .map_err(|_| PortalApiError::Message(format!("Could not read {fallback} response.")));
    }
    Err(read_error(response, fallback).await)
}

async fn patch_json<B: Serialize, T: for<'de> Deserialize<'de>>(
    path: &str,
    access_token: &str,
    body: &B,
    fallback: &str,
) -> Result<T, PortalApiError> {
    let response = reqwest::Client::new()
        .patch(crate::api_url(path))
        .bearer_auth(access_token)
        .json(body)
        .send()
        .await
        .map_err(|_| {
            PortalApiError::Message("Can't reach the server. Please try again.".to_owned())
        })?;
    if response.status().is_success() {
        return response
            .json::<T>()
            .await
            .map_err(|_| PortalApiError::Message(format!("Could not read {fallback} response.")));
    }
    Err(read_error(response, fallback).await)
}

// ---------------------------------------------------------------------------
// Invite / Password Setup
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalInvitePreview {
    pub email: String,
    pub first_name: String,
    pub client_no: String,
}

pub async fn preview_portal_invite(token: &str) -> Result<PortalInvitePreview, String> {
    let response = reqwest::Client::new()
        .get(crate::api_url("/api/auth/client/invite"))
        .query(&[("token", token.trim())])
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;

    if response.status().is_success() {
        return response
            .json::<PortalInvitePreview>()
            .await
            .map_err(|_| "Could not read invite details.".to_owned());
    }
    let message = response
        .json::<ErrorBody>()
        .await
        .ok()
        .map(|body| body.message)
        .filter(|msg| !msg.trim().is_empty())
        .unwrap_or_else(|| "This setup link is invalid or has expired.".to_owned());
    Err(message)
}

pub async fn set_portal_password(token: &str, password: &str) -> Result<ClientSession, String> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/auth/client/set-password"))
        .json(&serde_json::json!({ "token": token.trim(), "password": password }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;

    if response.status().is_success() {
        return response
            .json::<ClientSession>()
            .await
            .map_err(|_| "Could not read sign-in response.".to_owned());
    }
    let message = response
        .json::<ErrorBody>()
        .await
        .ok()
        .map(|body| body.message)
        .filter(|msg| !msg.trim().is_empty())
        .unwrap_or_else(|| "Could not set your password.".to_owned());
    Err(message)
}

// ---------------------------------------------------------------------------
// C.1 Dashboard
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalDashboard {
    pub client_no: String,
    pub full_name: String,
    pub status: String,
    pub current_stage_code: Option<String>,
    pub current_stage_name: Option<String>,
    pub destination_country: Option<String>,
    pub case_officer: Option<String>,
    #[serde(default)]
    pub stages: Vec<StageStep>,
    #[serde(default)]
    pub next_actions: Vec<NextAction>,
    pub counts: DashboardCounts,
    #[serde(default)]
    pub recent_activity: Vec<ActivityItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StageStep {
    pub code: String,
    pub name: String,
    pub sort_order: i32,
    pub state: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct NextAction {
    pub id: String,
    pub kind: String,
    pub priority: String,
    pub title: String,
    pub detail: String,
    pub route: String,
    pub cta: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct DashboardCounts {
    pub unread_updates: i64,
    pub pending_documents: i64,
    pub rejected_documents: i64,
    pub open_proposals: i64,
    pub unsigned_contracts: i64,
    pub unpaid_invoices: i64,
    pub active_applications: i64,
    pub active_visa_files: i64,
    pub upcoming_reminders: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ActivityItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub occurred_at: String,
}

pub async fn fetch_dashboard(access_token: &str) -> Result<PortalDashboard, PortalApiError> {
    get_json("/api/portal/dashboard", access_token, "dashboard").await
}

// ---------------------------------------------------------------------------
// C.2 Updates & Reminders
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalUpdates {
    pub unread_count: i64,
    #[serde(default)]
    pub notifications: Vec<PortalNotification>,
    #[serde(default)]
    pub stage_history: Vec<PortalStageHistory>,
    #[serde(default)]
    pub engagements: Vec<PortalEngagement>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalNotification {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: Option<String>,
    pub link: Option<String>,
    pub read_at: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalStageHistory {
    pub id: String,
    pub stage_name: String,
    pub notes: Option<String>,
    pub changed_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ReadReceipt {
    pub updated: u64,
}

pub async fn fetch_updates(access_token: &str) -> Result<PortalUpdates, PortalApiError> {
    get_json("/api/portal/updates", access_token, "updates").await
}

pub async fn mark_update_read(access_token: &str, id: &str) -> Result<ReadReceipt, PortalApiError> {
    post_empty(
        &format!("/api/portal/updates/{id}/read"),
        access_token,
        "mark notification read",
    )
    .await
}

pub async fn mark_all_updates_read(access_token: &str) -> Result<ReadReceipt, PortalApiError> {
    post_empty(
        "/api/portal/updates/read-all",
        access_token,
        "mark all read",
    )
    .await
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalReminders {
    #[serde(default)]
    pub expiring_documents: Vec<ExpiringDocumentItem>,
    #[serde(default)]
    pub appointments: Vec<AppointmentItem>,
    #[serde(default)]
    pub payment_deadlines: Vec<PaymentDeadlineItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ExpiringDocumentItem {
    pub id: String,
    pub file_name: String,
    pub document_type: String,
    pub expires_on: String,
    pub review_status: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct AppointmentItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub officer_name: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PaymentDeadlineItem {
    pub id: String,
    pub invoice_no: String,
    pub currency: String,
    pub balance_minor: i64,
    pub due_on: String,
}

pub async fn fetch_reminders(access_token: &str) -> Result<PortalReminders, PortalApiError> {
    get_json("/api/portal/reminders", access_token, "reminders").await
}

// ---------------------------------------------------------------------------
// C.3 Documents
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalDocumentsData {
    #[serde(default)]
    pub document_types: Vec<DocumentTypeOption>,
    #[serde(default)]
    pub documents: Vec<PortalDocument>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct DocumentTypeOption {
    pub id: String,
    pub code: String,
    pub name: String,
    pub requires_expiry: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalDocument {
    pub id: String,
    pub document_type_id: String,
    pub document_type_name: String,
    pub file_name: String,
    pub mime_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub storage_status: String,
    pub review_status: String,
    pub rejection_reason: Option<String>,
    pub expires_on: Option<String>,
    pub replaces_document_id: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct UploadDocumentPayload {
    pub document_type_id: String,
    pub file_name: String,
    pub mime_type: Option<String>,
    pub content_base64: String,
    pub expires_on: Option<String>,
    pub replaces_document_id: Option<String>,
}

pub async fn fetch_documents(access_token: &str) -> Result<PortalDocumentsData, PortalApiError> {
    get_json("/api/portal/documents", access_token, "documents").await
}

pub async fn upload_document(
    access_token: &str,
    payload: &UploadDocumentPayload,
) -> Result<PortalDocument, PortalApiError> {
    post_json(
        "/api/portal/documents/upload",
        access_token,
        payload,
        "upload document",
    )
    .await
}

pub async fn download_document_bytes(
    access_token: &str,
    id: &str,
) -> Result<(Vec<u8>, String), PortalApiError> {
    let response = reqwest::Client::new()
        .get(crate::api_url(&format!("/api/portal/documents/{id}/download")))
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|_| {
            PortalApiError::Message("Can't reach the server. Please try again.".to_owned())
        })?;
    if !response.status().is_success() {
        return Err(read_error(response, "download document").await);
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let bytes = response
        .bytes()
        .await
        .map_err(|_| PortalApiError::Message("Could not read file bytes.".to_owned()))?;
    Ok((bytes.to_vec(), content_type))
}

// ---------------------------------------------------------------------------
// C.4 & C.5 Applications & Visa
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ApplicationsData {
    #[serde(default)]
    pub applications: Vec<PortalApplication>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalApplication {
    pub id: String,
    pub application_no: String,
    pub school_name: String,
    pub program_name: String,
    pub destination_country: Option<String>,
    pub intake_term: Option<String>,
    pub status: String,
    pub submitted_at: Option<String>,
    pub offer_received_at: Option<String>,
    pub enrolled_at: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub milestones: serde_json::Value,
    pub officer_name: Option<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct VisaFilesData {
    #[serde(default)]
    pub visa_files: Vec<PortalVisaFile>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalVisaFile {
    pub id: String,
    pub visa_no: String,
    pub visa_type: String,
    pub destination_country: String,
    pub embassy_or_center: Option<String>,
    pub status: String,
    pub lodged_at: Option<String>,
    pub biometrics_at: Option<String>,
    pub decision_at: Option<String>,
    pub visa_expires_on: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub milestones: serde_json::Value,
    pub officer_name: Option<String>,
    pub updated_at: String,
}

pub async fn fetch_applications(access_token: &str) -> Result<ApplicationsData, PortalApiError> {
    get_json("/api/portal/applications", access_token, "applications").await
}

pub async fn fetch_visa_files(access_token: &str) -> Result<VisaFilesData, PortalApiError> {
    get_json("/api/portal/visa", access_token, "visa files").await
}

// ---------------------------------------------------------------------------
// C.6, C.10, C.11 Payments & Stripe Checkout
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PaymentsOverview {
    pub stripe_enabled: bool,
    #[serde(default)]
    pub proof_document_type_id: Option<String>,
    pub preferred_currency: Option<String>,
    #[serde(default)]
    pub exchange_rates: Vec<ExchangeRateItem>,
    #[serde(default)]
    pub invoices: Vec<PortalInvoice>,
    #[serde(default)]
    pub payments: Vec<PortalPayment>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ExchangeRateItem {
    pub base_currency: String,
    pub quote_currency: String,
    pub rate: f64,
    pub as_of: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct InvoiceLineItem {
    pub id: String,
    pub invoice_id: String,
    pub description: String,
    pub quantity: i32,
    pub unit_price_minor: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalInvoice {
    pub id: String,
    pub invoice_no: String,
    pub status: String,
    pub currency: String,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub issued_on: Option<String>,
    pub due_on: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub items: Vec<InvoiceLineItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalPayment {
    pub id: String,
    pub payment_no: String,
    pub invoice_id: Option<String>,
    pub invoice_no: Option<String>,
    pub method: String,
    pub status: String,
    pub currency: String,
    pub amount_minor: i64,
    pub reference_no: Option<String>,
    pub received_at: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PaymentReceipt {
    pub payment_id: String,
    pub payment_no: String,
    pub client_no: String,
    pub client_name: String,
    pub client_email: String,
    pub invoice_no: Option<String>,
    pub method: String,
    pub status: String,
    pub currency: String,
    pub amount_minor: i64,
    pub reference_no: Option<String>,
    pub received_at: Option<String>,
    pub branch_name: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StripeCheckoutResponse {
    pub checkout_url: String,
    pub session_id: String,
}

pub async fn fetch_payments(access_token: &str) -> Result<PaymentsOverview, PortalApiError> {
    get_json("/api/portal/payments", access_token, "payments").await
}

pub async fn fetch_payment_receipt(
    access_token: &str,
    payment_id: &str,
) -> Result<PaymentReceipt, PortalApiError> {
    get_json(
        &format!("/api/portal/payments/{payment_id}/receipt"),
        access_token,
        "receipt",
    )
    .await
}

pub async fn create_stripe_checkout(
    access_token: &str,
    invoice_id: &str,
) -> Result<StripeCheckoutResponse, PortalApiError> {
    post_json(
        "/api/portal/payments/checkout",
        access_token,
        &serde_json::json!({ "invoice_id": invoice_id }),
        "Stripe checkout",
    )
    .await
}

// ---------------------------------------------------------------------------
// C.7 & C.10 Proposals
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalSummary {
    pub id: String,
    pub proposal_no: String,
    pub status: String,
    pub currency: String,
    pub total_minor: i64,
    pub valid_until: Option<String>,
    pub sent_at: Option<String>,
    pub accepted_at: Option<String>,
    pub owner_name: String,
    pub created_at: String,
    /// Title written on the proposal (lead plan), if any.
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalsList {
    #[serde(default)]
    pub proposals: Vec<ProposalSummary>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalLineItem {
    pub id: String,
    pub kind: String,
    pub description: String,
    pub quantity: i32,
    pub unit_price_minor: i64,
    pub discount_minor: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalMilestone {
    pub id: String,
    pub label: String,
    pub amount_minor: i64,
    pub due_on: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalComment {
    pub id: String,
    pub author_type: String,
    pub author_name: String,
    pub body: String,
    pub is_revision_request: bool,
    pub created_at: String,
    /// Section the revision request is about, if any.
    #[serde(default)]
    pub section: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalDetail {
    pub proposal: ProposalSummary,
    pub version_no: Option<i32>,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub tax_minor: i64,
    pub notes: Option<String>,
    #[serde(default)]
    pub items: Vec<ProposalLineItem>,
    #[serde(default)]
    pub milestones: Vec<ProposalMilestone>,
    #[serde(default)]
    pub comments: Vec<ProposalComment>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub events: Vec<ProposalEvent>,
    /// Service / template from the lead proposal.
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub discount_pct: i32,
    #[serde(default)]
    pub amount_minor: i64,
    #[serde(default)]
    pub discount_amount_minor: i64,
    #[serde(default)]
    pub net_total_minor: i64,    /// Electronic signatures recorded when the client approved this proposal.
    #[serde(default)]
    pub signatures: Vec<ContractSignature>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProposalEvent {
    pub id: String,
    pub event_type: String,
    pub actor_type: String,
    #[serde(default)]
    pub version_no: Option<i32>,
    pub occurred_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ConfirmProposalResult {
    pub id: String,
    pub status: String,
    pub accepted_at: String,
}

pub async fn fetch_proposals(access_token: &str) -> Result<ProposalsList, PortalApiError> {
    get_json("/api/portal/proposals", access_token, "proposals").await
}

pub async fn fetch_proposal_detail(
    access_token: &str,
    id: &str,
) -> Result<ProposalDetail, PortalApiError> {
    get_json(
        &format!("/api/portal/proposals/{id}"),
        access_token,
        "proposal",
    )
    .await
}

/// Approves the proposal with the client's typed electronic signature.
pub async fn confirm_proposal(
    access_token: &str,
    id: &str,
    signer_name: &str,
    consent_accepted: bool,
) -> Result<ConfirmProposalResult, PortalApiError> {
    post_json(
        &format!("/api/portal/proposals/{id}/confirm"),
        access_token,
        &serde_json::json!({
            "signer_name": signer_name,
            "signature_data": signer_name,
            "consent_accepted": consent_accepted
        }),
        "sign proposal",
    )
    .await
}

pub async fn add_proposal_comment(
    access_token: &str,
    id: &str,
    body: &str,
    request_revision: bool,
    section: Option<&str>,
) -> Result<ProposalComment, PortalApiError> {
    let mut payload = serde_json::json!({ "body": body, "request_revision": request_revision });
    if let Some(section) = section {
        payload["section"] = serde_json::Value::String(section.to_owned());
    }
    post_json(
        &format!("/api/portal/proposals/{id}/comments"),
        access_token,
        &payload,
        "add comment",
    )
    .await
}

// ---------------------------------------------------------------------------
// C.7 & C.12 Contracts & E-Signature
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ContractSummary {
    pub id: String,
    pub contract_no: String,
    pub kind: String,
    pub status: String,
    pub version_no: i32,
    pub starts_on: Option<String>,
    pub expires_on: Option<String>,
    pub signed_at: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ContractsList {
    #[serde(default)]
    pub contracts: Vec<ContractSummary>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ContractSignature {
    pub id: String,
    pub signer_type: String,
    pub signer_name: Option<String>,
    pub signature_data: Option<String>,
    pub signed_at: String,
    pub evidence_hash: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ContractDetail {
    pub contract: ContractSummary,
    #[serde(default)]
    pub content: serde_json::Value,
    #[serde(default)]
    pub signatures: Vec<ContractSignature>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SignContractResult {
    pub contract_id: String,
    pub status: String,
    pub signed_at: String,
    pub signer_name: String,
    pub evidence_hash: String,
}

pub async fn fetch_contracts(access_token: &str) -> Result<ContractsList, PortalApiError> {
    get_json("/api/portal/contracts", access_token, "contracts").await
}

pub async fn fetch_contract_detail(
    access_token: &str,
    id: &str,
) -> Result<ContractDetail, PortalApiError> {
    get_json(
        &format!("/api/portal/contracts/{id}"),
        access_token,
        "contract",
    )
    .await
}

pub async fn sign_contract(
    access_token: &str,
    id: &str,
    signer_name: &str,
    consent_accepted: bool,
) -> Result<SignContractResult, PortalApiError> {
    post_json(
        &format!("/api/portal/contracts/{id}/sign"),
        access_token,
        &serde_json::json!({
            "signer_name": signer_name,
            "signature_data": signer_name,
            "consent_accepted": consent_accepted
        }),
        "sign contract",
    )
    .await
}

// ---------------------------------------------------------------------------
// C.8 Profile + History & C.13 Preferences
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalApplicant {
    pub id: String,
    pub relationship: String,
    pub full_name: String,
    pub date_of_birth: Option<String>,
    pub nationality: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalEngagement {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub occurred_at: String,
    pub staff_name: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProfilePaymentHistory {
    pub id: String,
    pub payment_no: String,
    pub invoice_no: Option<String>,
    pub method: String,
    pub status: String,
    pub currency: String,
    pub amount_minor: i64,
    pub received_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProfileDocumentHistory {
    pub id: String,
    pub document_type_name: String,
    pub file_name: String,
    pub review_status: String,
    pub rejection_reason: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProfileProposalHistory {
    pub id: String,
    pub proposal_no: String,
    pub status: String,
    pub currency: String,
    pub total_minor: i64,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ProfileContractHistory {
    pub id: String,
    pub contract_no: String,
    pub kind: String,
    pub status: String,
    pub signed_at: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalProfile {
    pub id: String,
    pub client_no: String,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: String,
    pub full_name: String,
    pub email: String,
    pub phone: Option<String>,
    pub date_of_birth: Option<String>,
    pub nationality: Option<String>,
    pub residence_country: Option<String>,
    pub destination_country: Option<String>,
    pub preferred_language: Option<String>,
    pub preferred_currency: Option<String>,
    #[serde(default = "default_date_fmt")]
    pub date_format: String,
    #[serde(default = "default_phone_region")]
    pub phone_region: String,
    pub timezone: Option<String>,
    pub status: String,
    pub stage: Option<String>,
    pub branch_name: Option<String>,
    pub case_officer: Option<String>,
    pub admission_officer: Option<String>,
    pub processing_officer: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub applicants: Vec<PortalApplicant>,
    #[serde(default)]
    pub engagements: Vec<PortalEngagement>,
    #[serde(default)]
    pub payments: Vec<ProfilePaymentHistory>,
    #[serde(default)]
    pub documents: Vec<ProfileDocumentHistory>,
    #[serde(default)]
    pub proposals: Vec<ProfileProposalHistory>,
    #[serde(default)]
    pub contracts: Vec<ProfileContractHistory>,
    /// Details carried over from the linked lead.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub interest: Option<String>,
    #[serde(default)]
    pub partner_name: Option<String>,
    #[serde(default)]
    pub partner_kind: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub home_address: Option<String>,
    #[serde(default)]
    pub lead_no: Option<String>,
    #[serde(default)]
    pub activity: Vec<PortalActivityItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalActivityItem {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    pub occurred_at: String,
}

fn default_date_fmt() -> String {
    "locale".to_owned()
}
fn default_phone_region() -> String {
    "PH".to_owned()
}

pub async fn fetch_portal_profile(access_token: &str) -> Result<PortalProfile, PortalApiError> {
    get_json("/api/portal/profile", access_token, "profile").await
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct UpdatePreferencesPayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone_region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalPreferences {
    pub preferred_language: Option<String>,
    pub preferred_currency: Option<String>,
    pub date_format: String,
    pub phone_region: String,
    pub timezone: Option<String>,
    pub phone: Option<String>,
}

pub async fn update_preferences(
    access_token: &str,
    payload: &UpdatePreferencesPayload,
) -> Result<PortalPreferences, PortalApiError> {
    patch_json(
        "/api/portal/preferences",
        access_token,
        payload,
        "preferences",
    )
    .await
}

// ---------------------------------------------------------------------------
// C.9 Messages / Consultant Chat
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct MessagesThread {
    pub conversation_id: Option<String>,
    pub consultant_name: String,
    pub consultant_role: String,
    /// True while the consultant is signed in with the live connection open.
    #[serde(default)]
    pub consultant_online: bool,
    #[serde(default)]
    pub messages: Vec<PortalMessage>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PortalMessage {
    pub id: String,
    pub direction: String,
    pub sender_name: String,
    pub body: String,
    pub status: String,
    pub created_at: String,
}

pub async fn fetch_messages(access_token: &str) -> Result<MessagesThread, PortalApiError> {
    get_json("/api/portal/messages", access_token, "messages").await
}

pub async fn send_message(
    access_token: &str,
    body: &str,
) -> Result<PortalMessage, PortalApiError> {
    post_json(
        "/api/portal/messages",
        access_token,
        &serde_json::json!({ "body": body }),
        "send message",
    )
    .await
}
