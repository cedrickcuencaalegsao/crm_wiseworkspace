pub use crate::domain::portal_billing_rules::*;
use http::{header::USER_AGENT, HeaderMap};
use runtime::ApiState;

// Client Portal billing, proposals, contracts & Stripe endpoints:
//   * C.6 View payments, invoices and receipts
//   * C.7 Proposal and contract lookup and confirmation
//   * C.10 Comment on proposals, request revisions; payment status in own currency
//   * C.11 Pay online from anywhere in the world through Stripe (Checkout + Webhook)
//   * C.12 E-signature for contracts


use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{api_err, is_uuid_like, require_portal_caller, ApiResult};

// ---------------------------------------------------------------------------
// C.6, C.10, C.11 Payments, Invoices, Receipts & Stripe Checkout
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PaymentsOverviewBody {
    stripe_enabled: bool,
    /// Document type used when a client uploads proof of a manual payment
    /// (PayPal, bank transfer, GCash, Maya). Empty when the type is missing.
    proof_document_type_id: Option<String>,
    preferred_currency: Option<String>,
    exchange_rates: Vec<ExchangeRateItem>,
    invoices: Vec<PortalInvoiceItem>,
    payments: Vec<PortalPaymentItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ExchangeRateItem {
    base_currency: String,
    quote_currency: String,
    rate: f64,
    as_of: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalInvoiceRow {
    id: String,
    invoice_no: String,
    status: String,
    currency: String,
    total_minor: i64,
    paid_minor: i64,
    issued_on: Option<String>,
    due_on: Option<String>,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct InvoiceLineItem {
    id: String,
    invoice_id: String,
    description: String,
    quantity: i32,
    unit_price_minor: i64,
}

#[derive(Serialize)]
pub struct PortalInvoiceItem {
    id: String,
    invoice_no: String,
    status: String,
    currency: String,
    total_minor: i64,
    paid_minor: i64,
    balance_minor: i64,
    issued_on: Option<String>,
    due_on: Option<String>,
    created_at: String,
    items: Vec<InvoiceLineItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalPaymentItem {
    id: String,
    payment_no: String,
    invoice_id: Option<String>,
    invoice_no: Option<String>,
    method: String,
    status: String,
    currency: String,
    amount_minor: i64,
    reference_no: Option<String>,
    received_at: Option<String>,
    created_at: String,
}

pub async fn list_payments(
    state: &ApiState,
    headers: HeaderMap,
) -> ApiResult<PaymentsOverviewBody> {
    let caller = require_portal_caller(state, &headers)?;

    let preferred_currency: Option<String> =
        crate::infrastructure::portal_billing_queries::billing_1(&state.db, caller.portal_user_id.to_string()).await
            .ok()
            .flatten();

    let raw_invoices: Vec<PortalInvoiceRow> = crate::infrastructure::portal_billing_queries::billing_2(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load invoices."))?;

    let all_items: Vec<InvoiceLineItem> = crate::infrastructure::portal_billing_queries::billing_3(&state.db, caller.client_id.to_string()).await
    .unwrap_or_default();

    let invoices: Vec<PortalInvoiceItem> = raw_invoices
        .into_iter()
        .map(|inv| {
            let balance_minor = (inv.total_minor - inv.paid_minor).max(0);
            let items = all_items
                .iter()
                .filter(|item| item.invoice_id == inv.id)
                .map(|item| InvoiceLineItem {
                    id: item.id.clone(),
                    invoice_id: item.invoice_id.clone(),
                    description: item.description.clone(),
                    quantity: item.quantity,
                    unit_price_minor: item.unit_price_minor,
                })
                .collect();
            PortalInvoiceItem {
                id: inv.id,
                invoice_no: inv.invoice_no,
                status: inv.status,
                currency: inv.currency,
                total_minor: inv.total_minor,
                paid_minor: inv.paid_minor,
                balance_minor,
                issued_on: inv.issued_on,
                due_on: inv.due_on,
                created_at: inv.created_at,
                items,
            }
        })
        .collect();

    let payments: Vec<PortalPaymentItem> = crate::infrastructure::portal_billing_queries::billing_4(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load payments."))?;

    let exchange_rates: Vec<ExchangeRateItem> = crate::infrastructure::portal_billing_queries::billing_5(&state.db).await
    .unwrap_or_default();

    // Prefer the dedicated payment proof type; fall back to bank statement if
    // migration 0081 has not been applied yet.
    let proof_document_type_id: Option<String> = crate::infrastructure::portal_billing_queries::billing_6(&state.db).await
    .ok()
    .flatten();

    Ok(PaymentsOverviewBody {
        stripe_enabled: state.stripe.is_configured(),
        proof_document_type_id,
        preferred_currency,
        exchange_rates,
        invoices,
        payments,
    })
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PaymentReceiptBody {
    payment_id: String,
    payment_no: String,
    client_no: String,
    client_name: String,
    client_email: String,
    invoice_no: Option<String>,
    method: String,
    status: String,
    currency: String,
    amount_minor: i64,
    reference_no: Option<String>,
    received_at: Option<String>,
    branch_name: Option<String>,
}

pub async fn payment_receipt(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> ApiResult<PaymentReceiptBody> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid payment id."));
    }

    let receipt: Option<PaymentReceiptBody> = crate::infrastructure::portal_billing_queries::billing_7(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load receipt."))?;

    let Some(receipt) = receipt else {
        return Err(api_err(404, "not_found", "Payment receipt not found."));
    };
    Ok(receipt)
}

#[derive(sqlx::FromRow)]
pub struct CheckoutInvoiceRow {
    id: String,
    invoice_no: String,
    currency: String,
    total_minor: i64,
    paid_minor: i64,
    client_email: String,
}

pub async fn create_stripe_checkout(
    state: &ApiState,
    headers: HeaderMap,
    body: CreateCheckoutRequest,
) -> ApiResult<CreateCheckoutResponse> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&body.invoice_id) {
        return Err(api_err(400, "invalid_id", "Invalid invoice id."));
    }

    let invoice: Option<CheckoutInvoiceRow> = crate::infrastructure::portal_billing_queries::billing_8(&state.db, &body.invoice_id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load invoice."))?;

    let Some(invoice) = invoice else {
        return Err(api_err(
            404,
            "not_found",
            "Open invoice not found for your account.",
        ));
    };

    let balance_minor = invoice.total_minor - invoice.paid_minor;
    if balance_minor <= 0 {
        return Err(api_err(
            400,
            "already_paid",
            "This invoice is already fully paid.",
        ));
    }

    let Some(secret_key) = state
        .stripe
        .secret_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty() && !k.starts_with("CHANGE_ME"))
    else {
        return Err(api_err(
            503,
            "stripe_not_configured",
            "Online Stripe payments are not configured yet. Please add [stripe] secret_key in config.toml or contact your consultant.",
        ));
    };

    let base = state.public_base_url.trim_end_matches('/');
    let success_url = state
        .stripe
        .success_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{base}/portal/payments?checkout=success&invoice={}",
                invoice.invoice_no
            )
        });
    let cancel_url = state
        .stripe
        .cancel_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{base}/portal/payments?checkout=cancelled&invoice={}",
                invoice.invoice_no
            )
        });

    let currency_lower = invoice.currency.to_ascii_lowercase();
    let amount_str = balance_minor.to_string();
    let product_name = format!("Wise Workspace Invoice {}", invoice.invoice_no);

    let mut form_fields: Vec<(&str, String)> = vec![
        ("mode", "payment".to_owned()),
        ("success_url", success_url),
        ("cancel_url", cancel_url),
        ("client_reference_id", invoice.id.clone()),
        ("line_items[0][quantity]", "1".to_owned()),
        ("line_items[0][price_data][currency]", currency_lower),
        ("line_items[0][price_data][unit_amount]", amount_str),
        (
            "line_items[0][price_data][product_data][name]",
            product_name,
        ),
        ("metadata[invoice_id]", invoice.id.clone()),
        ("metadata[invoice_no]", invoice.invoice_no.clone()),
        ("metadata[client_id]", caller.client_id.to_string()),
    ];
    if !invoice.client_email.trim().is_empty() {
        form_fields.push(("customer_email", invoice.client_email.trim().to_owned()));
    }

    let client = reqwest::Client::new();
    let resp = client
        .post("https://api.stripe.com/v1/checkout/sessions")
        .bearer_auth(secret_key)
        .form(&form_fields)
        .send()
        .await
        .map_err(|_| {
            api_err(
                502,
                "stripe_unreachable",
                "Could not reach Stripe Checkout. Please try again.",
            )
        })?;

    if !resp.status().is_success() {
        let status_code = resp.status().as_u16();
        let detail = resp.text().await.unwrap_or_default();
        tracing::warn!(status = status_code, detail = %detail, "Stripe checkout session failed");
        return Err(api_err(
            502,
            "stripe_error",
            "Stripe rejected the checkout request. Please contact your consultant.",
        ));
    }

    #[derive(Deserialize)]
    struct StripeSessionResp {
        id: String,
        url: Option<String>,
    }

    let session: StripeSessionResp = resp.json().await.map_err(|_| {
        api_err(
            502,
            "stripe_parse_error",
            "Could not read Stripe checkout session response.",
        )
    })?;

    let Some(checkout_url) = session.url else {
        return Err(api_err(
            502,
            "stripe_missing_url",
            "Stripe did not return a checkout URL.",
        ));
    };

    Ok(CreateCheckoutResponse {
        checkout_url,
        session_id: session.id,
    })
}

pub async fn stripe_webhook(
    state: &ApiState,
    headers: HeaderMap,
    body: Vec<u8>,
) -> ApiResult<WebhookAck> {
    let Some(webhook_secret) = state
        .stripe
        .webhook_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("CHANGE_ME"))
    else {
        return Err(api_err(
            503,
            "stripe_webhook_unconfigured",
            "Stripe webhook secret is not configured in config.toml.",
        ));
    };

    let sig = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !verify_stripe_signature(webhook_secret, sig, &body) {
        return Err(api_err(
            400,
            "invalid_signature",
            "Invalid Stripe-Signature header.",
        ));
    }

    let event: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| api_err(400, "invalid_json", "Invalid webhook payload."))?;
    let event_id = event
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let event_type = event
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if event_id.is_empty() || event_type.is_empty() {
        return Err(api_err(400, "invalid_event", "Missing event id or type."));
    }

    // Record event idempotently in stripe_webhook_events
    let inserted = crate::infrastructure::portal_billing_queries::billing_9(&state.db, event_id, event_type, &event).await
    .map_err(|_| api_err(500, "db_error", "Failed to store webhook event."))?;

    if inserted.rows_affected() == 0 {
        return Ok(WebhookAck { received: true });
    }

    if event_type == "checkout.session.completed" {
        if let Some(obj) = event.get("data").and_then(|d| d.get("object")) {
            let meta = obj.get("metadata");
            let invoice_id = meta
                .and_then(|m| m.get("invoice_id"))
                .and_then(|v| v.as_str())
                .or_else(|| obj.get("client_reference_id").and_then(|v| v.as_str()))
                .unwrap_or("");
            let client_id = meta
                .and_then(|m| m.get("client_id"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let amount_total = obj
                .get("amount_total")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let currency = obj
                .get("currency")
                .and_then(|v| v.as_str())
                .unwrap_or("USD")
                .to_ascii_uppercase();
            let payment_intent = obj
                .get("payment_intent")
                .and_then(|v| v.as_str())
                .map(str::to_owned);
            let session_id = obj.get("id").and_then(|v| v.as_str()).unwrap_or(event_id);

            if is_uuid_like(invoice_id) && is_uuid_like(client_id) && amount_total > 0 {
                let payment_no = format!(
                    "PAY-STR-{}",
                    session_id
                        .chars()
                        .rev()
                        .take(10)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>()
                );
                let _ = crate::infrastructure::portal_billing_queries::billing_10(&state.db, &payment_no, client_id, invoice_id, &currency, amount_total, &payment_intent, session_id).await;

                // Recompute invoice status
                let _ = crate::infrastructure::portal_billing_queries::billing_11(&state.db, invoice_id).await;
            }
        }
    }

    let _ = crate::infrastructure::portal_billing_queries::billing_12(&state.db, event_id).await;

    Ok(WebhookAck { received: true })
}

// ---------------------------------------------------------------------------
// C.7 & C.10 Proposals: List, Detail, Confirm, Comments & Revision Requests
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub struct ProposalSummaryItem {
    id: String,
    proposal_no: String,
    status: String,
    currency: String,
    total_minor: i64,
    valid_until: Option<String>,
    sent_at: Option<String>,
    accepted_at: Option<String>,
    owner_name: String,
    created_at: String,
    /// Title written on the proposal (lead plan), if any.
    title: Option<String>,
}

#[derive(Serialize)]
pub struct ProposalsListBody {
    proposals: Vec<ProposalSummaryItem>,
}

pub async fn list_proposals(state: &ApiState, headers: HeaderMap) -> ApiResult<ProposalsListBody> {
    let caller = require_portal_caller(state, &headers)?;

    let proposals: Vec<ProposalSummaryItem> = crate::infrastructure::portal_billing_queries::billing_13(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load proposals."))?;

    Ok(ProposalsListBody { proposals })
}

#[derive(Serialize)]
pub struct ProposalDetailBody {
    proposal: ProposalSummaryItem,
    version_no: Option<i32>,
    subtotal_minor: i64,
    discount_minor: i64,
    tax_minor: i64,
    notes: Option<String>,
    items: Vec<ProposalLineItem>,
    milestones: Vec<ProposalMilestoneItem>,
    comments: Vec<ProposalCommentItem>,
    title: Option<String>,
    summary: Option<String>,
    events: Vec<ProposalEventItem>,
    /// Service / template name from the lead proposal (e.g. "Student pathway").
    service: Option<String>,
    /// Discount percentage written on the lead proposal.
    discount_pct: i32,
    /// Amount before discount (minor units).
    amount_minor: i64,
    /// Discount in minor units, from the percentage or the stored discount.
    discount_amount_minor: i64,
    /// Net total after discount (minor units), as shown on the lead proposal.
    net_total_minor: i64,
    /// Electronic signatures recorded when the client approved this proposal.
    signatures: Vec<ProposalSignatureItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProposalEventItem {
    id: String,
    event_type: String,
    actor_type: String,
    version_no: Option<i32>,
    occurred_at: String,
}

#[derive(sqlx::FromRow)]
pub struct ProposalVersionRow {
    id: String,
    version_no: i32,
    content: serde_json::Value,
    subtotal_minor: i64,
    discount_minor: i64,
    tax_minor: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProposalLineItem {
    id: String,
    kind: String,
    description: String,
    quantity: i32,
    unit_price_minor: i64,
    discount_minor: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProposalMilestoneItem {
    id: String,
    label: String,
    amount_minor: i64,
    due_on: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProposalCommentItem {
    id: String,
    author_type: String,
    author_name: String,
    body: String,
    is_revision_request: bool,
    created_at: String,
    /// Section the revision request is about (title, service, pricing, summary, items, milestones).
    section: Option<String>,
}

pub async fn get_proposal(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> ApiResult<ProposalDetailBody> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid proposal id."));
    }

    let proposal: Option<ProposalSummaryItem> = crate::infrastructure::portal_billing_queries::billing_14(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|error| {
        tracing::error!(%error, proposal_id = %id, "portal get_proposal query failed");
        api_err(500, "db_error", "Failed to load proposal.")
    })?;

    let Some(mut proposal) = proposal else {
        return Err(api_err(404, "not_found", "Proposal not found."));
    };

    // Mark 'sent' proposal as 'viewed' on first client view
    if proposal.status == "sent" {
        let _ = crate::infrastructure::portal_billing_queries::billing_15(&state.db, &id).await;
        proposal.status = "viewed".to_owned();
    }

    let version: Option<ProposalVersionRow> = crate::infrastructure::portal_billing_queries::billing_16(&state.db, &id).await
    .unwrap_or(None);

    let mut version_title: Option<String> = None;
    let mut version_service: Option<String> = None;
    let mut version_discount_pct: i32 = 0;
    let (version_no, subtotal_minor, discount_minor, tax_minor, notes, items, milestones) =
        if let Some(v) = version {
            let items: Vec<ProposalLineItem> = crate::infrastructure::portal_billing_queries::billing_17(&state.db, &v.id).await
            .unwrap_or_default();

            let milestones: Vec<ProposalMilestoneItem> = crate::infrastructure::portal_billing_queries::billing_18(&state.db, &v.id).await
            .unwrap_or_default();

            let notes = content_text(&v.content, &["summary", "note", "notes"]);
            version_title = content_text(&v.content, &["title"]);
            version_service = content_text(&v.content, &["template", "service"]);
            version_discount_pct = v
                .content
                .get("discount_pct")
                .and_then(|val| {
                    val.as_i64()
                        .or_else(|| val.as_str().and_then(|t| t.trim().parse::<i64>().ok()))
                })
                .unwrap_or(0)
                .clamp(0, 100) as i32;

            (
                Some(v.version_no),
                v.subtotal_minor,
                v.discount_minor,
                v.tax_minor,
                notes,
                items,
                milestones,
            )
        } else {
            (
                None,
                proposal.total_minor,
                0,
                0,
                None,
                Vec::new(),
                Vec::new(),
            )
        };

    let comments = fetch_proposal_comments(&state.db, &id).await;

    let events: Vec<ProposalEventItem> = crate::infrastructure::portal_billing_queries::billing_19(&state.db, &id).await
    .unwrap_or_default();

    let summary = notes.clone();
    if version_service.is_none() {
        version_service = crate::infrastructure::portal_billing_queries::billing_20(&state.db, &id).await
        .ok()
        .flatten()
        .filter(|name| !name.trim().is_empty());
    }
    // The lead proposal stores the amount before discount and the discount as a
    // percentage; its net total is amount * (100 - discount %) / 100.
    let amount_minor = if subtotal_minor > 0 {
        subtotal_minor
    } else {
        proposal.total_minor
    };
    let (discount_amount_minor, net_total_minor) = if version_discount_pct > 0 {
        let net = amount_minor * (100 - i64::from(version_discount_pct)) / 100;
        (amount_minor - net, net + tax_minor)
    } else {
        (
            (discount_minor).max(0),
            amount_minor - discount_minor.max(0) + tax_minor,
        )
    };
    Ok(ProposalDetailBody {
        proposal,
        version_no,
        subtotal_minor,
        discount_minor,
        tax_minor,
        notes,
        items,
        milestones,
        comments,
        title: version_title,
        summary,
        events,
        service: version_service,
        discount_pct: version_discount_pct,
        amount_minor,
        discount_amount_minor,
        net_total_minor,
        signatures: proposal_signatures(&state.db, &id).await,
    })
}

pub async fn fetch_proposal_comments(
    db: &sqlx::PgPool,
    proposal_id: &str,
) -> Vec<ProposalCommentItem> {
    crate::infrastructure::portal_billing_queries::billing_21(db, proposal_id).await
    .unwrap_or_default()
}

#[derive(Serialize)]
pub struct ProposalCommentsListBody {
    comments: Vec<ProposalCommentItem>,
}

pub async fn list_proposal_comments(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> ApiResult<ProposalCommentsListBody> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid proposal id."));
    }
    let exists: Option<String> = crate::infrastructure::portal_billing_queries::billing_22(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Database error."))?;
    if exists.is_none() {
        return Err(api_err(404, "not_found", "Proposal not found."));
    }
    let comments = fetch_proposal_comments(&state.db, &id).await;
    Ok(ProposalCommentsListBody { comments })
}

/// Statuses in which the client may comment, ask for updates or request revisions.
/// `accepted` stays open: staff can mark a proposal confirmed, and the client
/// can still comment or ask for a revision afterwards. Rejected and expired are closed.
const CLIENT_OPEN_STATUSES: [&str; 5] = ["approved", "sent", "viewed", "negotiation", "accepted"];

pub async fn add_proposal_comment(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    req: AddProposalCommentRequest,
) -> ApiResult<ProposalCommentItem> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid proposal id."));
    }
    let trimmed = req.body.trim();
    if trimmed.is_empty() {
        return Err(api_err(400, "empty_comment", "Please enter a comment."));
    }
    if trimmed.len() > 2000 {
        return Err(api_err(
            400,
            "too_long",
            "Comment is too long (max 2000 characters).",
        ));
    }

    let is_revision = req.request_revision || req.is_revision_request;
    let section: Option<String> = req
        .section
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    if let Some(key) = section.as_deref() {
        if section_label(key).is_none() {
            return Err(api_err(400, "invalid_section", "Unknown proposal section."));
        }
    }

    let row: Option<(Option<String>, String, String, String)> = crate::infrastructure::portal_billing_queries::billing_23(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Database error."))?;

    let Some((version_id, status, owner_id, proposal_no)) = row else {
        return Err(api_err(404, "not_found", "Proposal not found."));
    };
    if !CLIENT_OPEN_STATUSES.contains(&status.as_str()) {
        return Err(api_err(
            400,
            "proposal_closed",
            "This proposal is closed, so comments and revision requests can no longer be added.",
        ));
    }

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| api_err(500, "db_error", "Database error."))?;

    let inserted_id: String = crate::infrastructure::portal_billing_queries::billing_24(&mut *tx, &id, version_id.as_deref().unwrap_or(""), caller.portal_user_id.to_string(), trimmed, is_revision, section.as_deref()).await
    .map_err(|_| api_err(500, "db_error", "Could not save comment."))?;

    if is_revision {
        crate::infrastructure::portal_billing_queries::billing_25(&mut *tx, &id).await
            .map_err(|_| api_err(500, "db_error", "Could not update proposal."))?;
    }

    let event_type = if is_revision {
        "revision_requested"
    } else {
        "commented"
    };
    crate::infrastructure::portal_billing_queries::billing_26(&mut *tx, &id, version_id.as_deref().unwrap_or(""), event_type, caller.portal_user_id.to_string(), serde_json::json!({ "comment_id": inserted_id, "request_revision": is_revision, "section": section })).await
    .map_err(|_| api_err(500, "db_error", "Could not save comment."))?;

    // Let the proposal owner know the client replied.
    let section_suffix = section
        .as_deref()
        .and_then(section_label)
        .map(|label| format!(" ({label} section)"))
        .unwrap_or_default();
    let (kind, title) = if is_revision {
        (
            "proposal_revision_requested",
            format!("Revision requested on proposal {proposal_no}{section_suffix}"),
        )
    } else {
        (
            "proposal_commented",
            format!("New client comment on proposal {proposal_no}{section_suffix}"),
        )
    };
    let notice_id: String = crate::infrastructure::portal_billing_queries::billing_27(&mut *tx, &owner_id, kind, &title, trimmed, format!("/sales/proposals/{id}")).await
    .map_err(|_| api_err(500, "db_error", "Could not notify consultant."))?;

    tx.commit()
        .await
        .map_err(|_| api_err(500, "db_error", "Could not save comment."))?;

    // Push the stored staff notification live on the notification WebSocket.
    platform::live::publish_stored_notifications(&state.db, &state.redis, &[notice_id]).await;

    let comments = fetch_proposal_comments(&state.db, &id).await;
    let item = comments
        .into_iter()
        .find(|c| c.id == inserted_id)
        .ok_or_else(|| api_err(500, "db_error", "Saved comment could not be loaded."))?;
    Ok(item)
}

/// E-signature recorded when a client signs a proposal or contract.
#[derive(Serialize, sqlx::FromRow)]
pub struct ProposalSignatureItem {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
}

pub async fn proposal_signatures(
    db: &sqlx::PgPool,
    proposal_id: &str,
) -> Vec<ProposalSignatureItem> {
    crate::infrastructure::portal_billing_queries::billing_28(db, proposal_id).await
    .unwrap_or_default()
}

/// C.7 & C.12 — the client approves a proposal by signing it electronically,
/// the same way they sign a contract: typed full legal name plus consent.
pub async fn confirm_proposal(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: Option<ConfirmProposalRequest>,
) -> ApiResult<ConfirmProposalResponse> {
    let mut signed_notice: Option<String> = None;
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid proposal id."));
    }
    let req = body.unwrap_or_default();
    if !req.consent_accepted {
        return Err(api_err(
            400,
            "consent_required",
            "Please confirm that you agree to sign this proposal electronically.",
        ));
    }
    let signer_name = req.signer_name.trim().to_owned();
    if signer_name.len() < 2 || signer_name.len() > 160 {
        return Err(api_err(
            400,
            "invalid_signer_name",
            "Please type your full legal name to sign.",
        ));
    }

    let before: Option<(String, String, Option<String>)> = crate::infrastructure::portal_billing_queries::billing_29(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to confirm proposal."))?;
    let Some((before_status, proposal_no, version_id)) = before else {
        return Err(api_err(404, "not_found", "Proposal not found."));
    };
    if matches!(before_status.as_str(), "draft" | "pending_approval") {
        return Err(api_err(404, "not_found", "Proposal not found."));
    }

    // Staff can mark a proposal accepted. That is not the client's own approval,
    // so record the client's confirmation unless the client already confirmed it.
    let client_already_confirmed: bool = crate::infrastructure::portal_billing_queries::billing_30(&state.db, &id).await
    .unwrap_or(false);

    let already_signed: bool = crate::infrastructure::portal_billing_queries::billing_31(&state.db, &id, caller.portal_user_id.to_string()).await
    .unwrap_or(false);
    if already_signed {
        return Err(api_err(
            409,
            "already_signed",
            "You have already signed this proposal.",
        ));
    }

    let version_content: Option<serde_json::Value> = match &version_id {
        Some(version_id) => {
            crate::infrastructure::portal_billing_queries::billing_32(&state.db, version_id).await
                .unwrap_or(None)
        }
        None => None,
    };

    let ip_str = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string());
    let ua = headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(300)
        .collect::<String>();
    let signature_data = req
        .signature_data
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(signer_name.as_str())
        .to_owned();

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
    hasher.update(caller.portal_user_id.to_string().as_bytes());
    let evidence_hash = hex::encode(hasher.finalize());

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| api_err(500, "db_error", "Could not start signing transaction."))?;

    let updated: Option<(String, String, String)> = crate::infrastructure::portal_billing_queries::billing_33(&mut *tx, &id).await
    .map_err(|_| api_err(500, "db_error", "Failed to confirm proposal."))?;

    let Some((status, accepted_at, owner_id)) = updated else {
        return Err(api_err(
            400,
            "cannot_confirm",
            "This proposal cannot be confirmed right now.",
        ));
    };

    crate::infrastructure::portal_billing_queries::billing_34(&mut *tx, &id, caller.portal_user_id.to_string(), &ip_str, &ua, &evidence_hash, &signer_name, &signature_data).await
    .map_err(|error| {
        tracing::error!(%error, "proposal signature insert failed");
        api_err(500, "db_error", "Could not record signature.")
    })?;

    if !client_already_confirmed {
        let _ = crate::infrastructure::portal_billing_queries::billing_35(&mut *tx, &id, caller.portal_user_id.to_string(), &signer_name).await;

        signed_notice = crate::infrastructure::portal_billing_queries::billing_36(&mut *tx, &owner_id, format!("Proposal {proposal_no} signed by client"), format!("/sales/proposals/{id}")).await.ok();
    }

    tx.commit()
        .await
        .map_err(|_| api_err(500, "db_error", "Could not commit signature."))?;

    if let Some(notice_id) = signed_notice {
        platform::live::publish_stored_notifications(&state.db, &state.redis, &[notice_id]).await;
    }

    Ok(ConfirmProposalResponse {
        id,
        status,
        accepted_at,
    })
}

// ---------------------------------------------------------------------------
// C.7 & C.12 Contracts: List, Detail & E-Signature
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub struct ContractSummaryItem {
    id: String,
    contract_no: String,
    kind: String,
    status: String,
    version_no: i32,
    starts_on: Option<String>,
    expires_on: Option<String>,
    signed_at: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
pub struct ContractsListBody {
    contracts: Vec<ContractSummaryItem>,
}

pub async fn list_contracts(state: &ApiState, headers: HeaderMap) -> ApiResult<ContractsListBody> {
    let caller = require_portal_caller(state, &headers)?;

    let contracts: Vec<ContractSummaryItem> = crate::infrastructure::portal_billing_queries::billing_37(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load contracts."))?;

    Ok(ContractsListBody { contracts })
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ContractSignatureItem {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
}

#[derive(Serialize)]
pub struct ContractDetailBody {
    contract: ContractSummaryItem,
    content: serde_json::Value,
    signatures: Vec<ContractSignatureItem>,
}

#[derive(sqlx::FromRow)]
pub struct ContractDetailRow {
    id: String,
    contract_no: String,
    kind: String,
    status: String,
    version_no: i32,
    content: serde_json::Value,
    starts_on: Option<String>,
    expires_on: Option<String>,
    signed_at: Option<String>,
    created_at: String,
}

pub async fn get_contract(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> ApiResult<ContractDetailBody> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid contract id."));
    }

    let row: Option<ContractDetailRow> = crate::infrastructure::portal_billing_queries::billing_38(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load contract."))?;

    let Some(row) = row else {
        return Err(api_err(404, "not_found", "Contract not found."));
    };

    let signatures: Vec<ContractSignatureItem> = crate::infrastructure::portal_billing_queries::billing_39(&state.db, &id).await
    .unwrap_or_default();

    Ok(ContractDetailBody {
        contract: ContractSummaryItem {
            id: row.id,
            contract_no: row.contract_no,
            kind: row.kind,
            status: row.status,
            version_no: row.version_no,
            starts_on: row.starts_on,
            expires_on: row.expires_on,
            signed_at: row.signed_at,
            created_at: row.created_at,
        },
        content: row.content,
        signatures,
    })
}

pub async fn sign_contract(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    req: SignContractRequest,
) -> ApiResult<SignContractResponse> {
    let caller = require_portal_caller(state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(400, "invalid_id", "Invalid contract id."));
    }
    if !req.consent_accepted {
        return Err(api_err(
            400,
            "consent_required",
            "Please confirm that you agree to sign this contract electronically.",
        ));
    }
    let signer_name = req.signer_name.trim();
    if signer_name.len() < 2 || signer_name.len() > 160 {
        return Err(api_err(
            400,
            "invalid_signer_name",
            "Please type your full legal name to sign.",
        ));
    }

    let row: Option<(String, String, serde_json::Value, Option<String>)> = crate::infrastructure::portal_billing_queries::billing_40(&state.db, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Failed to load contract."))?;

    let Some((contract_no, status, content, existing_signed_at)) = row else {
        return Err(api_err(404, "not_found", "Contract not found."));
    };
    if existing_signed_at.is_some() || status == "signed" || status == "active" {
        return Err(api_err(
            409,
            "already_signed",
            "This contract has already been signed.",
        ));
    }
    if status != "sent" {
        return Err(api_err(
            400,
            "not_signable",
            "This contract is not open for signing.",
        ));
    }

    let ip_str = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string());
    let ua = headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(300)
        .collect::<String>();

    let signature_data = req
        .signature_data
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(signer_name);

    let mut hasher = Sha256::new();
    hasher.update(id.as_bytes());
    hasher.update(b"|");
    hasher.update(contract_no.as_bytes());
    hasher.update(b"|");
    hasher.update(content.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(signer_name.as_bytes());
    hasher.update(b"|");
    hasher.update(caller.portal_user_id.to_string().as_bytes());
    let evidence_hash = hex::encode(hasher.finalize());

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| api_err(500, "db_error", "Could not start signing transaction."))?;

    crate::infrastructure::portal_billing_queries::billing_41(&mut *tx, &id, caller.portal_user_id.to_string(), &ip_str, &ua, &evidence_hash, signer_name, signature_data).await
    .map_err(|_| api_err(500, "db_error", "Could not record signature."))?;

    let signed_at: String = crate::infrastructure::portal_billing_queries::billing_42(&mut *tx, &id, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Could not finalize contract signature."))?;

    tx.commit()
        .await
        .map_err(|_| api_err(500, "db_error", "Could not commit signature."))?;

    Ok(SignContractResponse {
        contract_id: id,
        status: "signed".to_owned(),
        signed_at,
        signer_name: signer_name.to_owned(),
        evidence_hash,
    })
}
