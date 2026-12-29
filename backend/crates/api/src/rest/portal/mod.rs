//! Client portal REST endpoints (`/api/portal/*`) and Stripe webhook (`/api/webhooks/stripe`).
//!
//! Every `/api/portal/*` route requires a valid portal access token (`aud = "portal"`) and
//! scopes all queries strictly to `caller.client_id`.

mod billing;
mod case_flow;
mod profile;

use std::sync::Arc;

use axum::{
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::{get, patch, post},
    Json, Router,
};
use serde::Serialize;

use auth::PortalIdentity;

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        // C.1 Journey dashboard
        .route("/dashboard", get(case_flow::dashboard))
        // C.2 Notifications, updates & reminders
        .route("/updates", get(case_flow::updates))
        .route("/updates/{id}/read", post(case_flow::mark_update_read))
        .route("/updates/read-all", post(case_flow::mark_all_updates_read))
        .route("/reminders", get(case_flow::reminders))
        // C.3 Documents upload / re-upload / download
        .route("/documents", get(case_flow::list_documents))
        .route("/documents/upload", post(case_flow::upload_document))
        .route("/documents/{id}/download", get(case_flow::download_document))
        // C.4 & C.5 Live applications & visa tracking
        .route("/applications", get(case_flow::list_applications))
        .route("/visa", get(case_flow::list_visa_files))
        // C.6, C.10, C.11 Payments, invoices, receipts & Stripe Checkout
        .route("/payments", get(billing::list_payments))
        .route("/payments/{id}/receipt", get(billing::payment_receipt))
        .route("/payments/checkout", post(billing::create_stripe_checkout))
        // C.7 & C.10 Proposals lookup, confirmation, comments & revision requests
        .route("/proposals", get(billing::list_proposals))
        .route("/proposals/{id}", get(billing::get_proposal))
        .route("/proposals/{id}/confirm", post(billing::confirm_proposal))
        .route(
            "/proposals/{id}/comments",
            get(billing::list_proposal_comments).post(billing::add_proposal_comment),
        )
        // C.7 & C.12 Contracts lookup & e-signature
        .route("/contracts", get(billing::list_contracts))
        .route("/contracts/{id}", get(billing::get_contract))
        .route("/contracts/{id}/sign", post(billing::sign_contract))
        // C.8 Full client profile + history & C.13 preferences
        .route("/profile", get(profile::profile))
        .route("/preferences", patch(profile::update_preferences))
        // C.9 Direct chat with consultant
        .route(
            "/messages",
            get(profile::list_messages).post(profile::send_message),
        )
}

pub(super) fn webhook_routes() -> Router<Arc<ApiState>> {
    Router::new().route("/stripe", post(billing::stripe_webhook))
}

#[derive(Serialize)]
pub(super) struct ErrorBody {
    pub error: &'static str,
    pub message: String,
}

pub(super) type ApiResult<T> = Result<Json<T>, (StatusCode, Json<ErrorBody>)>;

pub(super) fn api_err(
    status: StatusCode,
    error: &'static str,
    message: impl Into<String>,
) -> (StatusCode, Json<ErrorBody>) {
    (
        status,
        Json(ErrorBody {
            error,
            message: message.into(),
        }),
    )
}

pub(super) fn require_portal_caller(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<PortalIdentity, (StatusCode, Json<ErrorBody>)> {
    let raw = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let token = raw
        .strip_prefix("Bearer ")
        .or_else(|| raw.strip_prefix("bearer "))
        .unwrap_or("")
        .trim();
    state.portal.verify_access(token).map_err(|failure| {
        (
            StatusCode::from_u16(failure.status_code()).unwrap_or(StatusCode::UNAUTHORIZED),
            Json(ErrorBody {
                error: failure.code(),
                message: failure.message().to_owned(),
            }),
        )
    })
}

pub(super) fn is_uuid_like(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() != 36 {
        return false;
    }
    for (idx, b) in s.bytes().enumerate() {
        let hyphen = matches!(idx, 8 | 13 | 18 | 23);
        if hyphen {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}
