//! Client Portal billing, proposals, contracts & Stripe endpoints:
//!   * C.6 View payments, invoices and receipts
//!   * C.7 Proposal and contract lookup and confirmation
//!   * C.10 Comment on proposals, request revisions; payment status in own currency
//!   * C.11 Pay online from anywhere in the world through Stripe (Checkout + Webhook)
//!   * C.12 E-signature for contracts

use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, Path, State},
    http::{header::USER_AGENT, HeaderMap, StatusCode},
    Json,
};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ApiState;

use super::{api_err, is_uuid_like, require_portal_caller, ApiResult};

type HmacSha256 = Hmac<Sha256>;

// ---------------------------------------------------------------------------
// C.6, C.10, C.11 Payments, Invoices, Receipts & Stripe Checkout
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct PaymentsOverviewBody {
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
struct ExchangeRateItem {
    base_currency: String,
    quote_currency: String,
    rate: f64,
    as_of: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct PortalInvoiceRow {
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
struct InvoiceLineItem {
    id: String,
    invoice_id: String,
    description: String,
    quantity: i32,
    unit_price_minor: i64,
}

#[derive(Serialize)]
struct PortalInvoiceItem {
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
struct PortalPaymentItem {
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

pub(super) async fn list_payments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<PaymentsOverviewBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let preferred_currency: Option<String> = sqlx::query_scalar(
        "SELECT preferred_currency::text FROM portal_users WHERE id::text = $1",
    )
    .bind(caller.portal_user_id.to_string())
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();

    let raw_invoices: Vec<PortalInvoiceRow> = sqlx::query_as(
        r#"
        SELECT i.id::text AS id,
               i.invoice_no,
               i.status,
               i.currency::text AS currency,
               i.total_minor,
               COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)::bigint AS paid_minor,
               to_char(i.issued_on, 'YYYY-MM-DD') AS issued_on,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on,
               to_char(i.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM invoices i
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.client_id::text = $1 AND i.status <> 'draft'
        GROUP BY i.id
        ORDER BY i.created_at DESC, i.id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load invoices."))?;

    let all_items: Vec<InvoiceLineItem> = sqlx::query_as(
        r#"
        SELECT ii.id::text AS id,
               ii.invoice_id::text AS invoice_id,
               ii.description,
               ii.quantity,
               ii.unit_price_minor
        FROM invoice_items ii
        JOIN invoices i ON i.id = ii.invoice_id
        WHERE i.client_id::text = $1
        ORDER BY ii.sort_order ASC, ii.id ASC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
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

    let payments: Vec<PortalPaymentItem> = sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.payment_no,
               p.invoice_id::text AS invoice_id,
               i.invoice_no,
               p.method,
               p.status,
               p.currency::text AS currency,
               p.amount_minor,
               p.reference_no,
               to_char(p.received_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS received_at,
               to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM payments p
        LEFT JOIN invoices i ON i.id = p.invoice_id
        WHERE p.client_id::text = $1
        ORDER BY COALESCE(p.received_at, p.created_at) DESC, p.id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load payments."))?;

    let exchange_rates: Vec<ExchangeRateItem> = sqlx::query_as(
        r#"
        SELECT DISTINCT ON (base_currency, quote_currency)
               base_currency::text AS base_currency,
               quote_currency::text AS quote_currency,
               rate::double precision AS rate,
               to_char(as_of AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS as_of
        FROM exchange_rates
        ORDER BY base_currency, quote_currency, as_of DESC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    // Prefer the dedicated payment proof type; fall back to bank statement if
    // migration 0081 has not been applied yet.
    let proof_document_type_id: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM document_types WHERE code IN ('payment_proof', 'bank_statement') AND is_active = TRUE ORDER BY (code = 'payment_proof') DESC LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();

    Ok(Json(PaymentsOverviewBody {
        stripe_enabled: state.stripe.is_configured(),
        proof_document_type_id,
        preferred_currency,
        exchange_rates,
        invoices,
        payments,
    }))
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct PaymentReceiptBody {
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

pub(super) async fn payment_receipt(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<PaymentReceiptBody> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid payment id."));
    }

    let receipt: Option<PaymentReceiptBody> = sqlx::query_as(
        r#"
        SELECT p.id::text AS payment_id,
               p.payment_no,
               c.client_no,
               TRIM(CONCAT_WS(' ', c.first_name, c.last_name)) AS client_name,
               COALESCE(c.email::text, pu.email::text, '') AS client_email,
               i.invoice_no,
               p.method,
               p.status,
               p.currency::text AS currency,
               p.amount_minor,
               p.reference_no,
               to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS received_at,
               b.name AS branch_name
        FROM payments p
        JOIN clients c ON c.id = p.client_id
        LEFT JOIN portal_users pu ON pu.client_id = c.id
        LEFT JOIN branches b ON b.id = c.branch_id
        LEFT JOIN invoices i ON i.id = p.invoice_id
        WHERE p.id::text = $1 AND p.client_id::text = $2
        "#,
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load receipt."))?;

    let Some(receipt) = receipt else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Payment receipt not found."));
    };
    Ok(Json(receipt))
}

#[derive(Deserialize)]
pub(super) struct CreateCheckoutRequest {
    invoice_id: String,
}

#[derive(Serialize)]
pub(super) struct CreateCheckoutResponse {
    checkout_url: String,
    session_id: String,
}

#[derive(sqlx::FromRow)]
struct CheckoutInvoiceRow {
    id: String,
    invoice_no: String,
    currency: String,
    total_minor: i64,
    paid_minor: i64,
    client_email: String,
}

pub(super) async fn create_stripe_checkout(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateCheckoutRequest>,
) -> ApiResult<CreateCheckoutResponse> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&body.invoice_id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid invoice id."));
    }

    let invoice: Option<CheckoutInvoiceRow> = sqlx::query_as(
        r#"
        SELECT i.id::text AS id,
               i.invoice_no,
               i.currency::text AS currency,
               i.total_minor,
               COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)::bigint AS paid_minor,
               COALESCE(c.email::text, pu.email::text, '') AS client_email
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        LEFT JOIN portal_users pu ON pu.client_id = c.id
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.id::text = $1 AND i.client_id::text = $2 AND i.status IN ('issued', 'partially_paid')
        GROUP BY i.id, c.email, pu.email
        "#,
    )
    .bind(&body.invoice_id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load invoice."))?;

    let Some(invoice) = invoice else {
        return Err(api_err(
            StatusCode::NOT_FOUND,
            "not_found",
            "Open invoice not found for your account.",
        ));
    };

    let balance_minor = invoice.total_minor - invoice.paid_minor;
    if balance_minor <= 0 {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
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
            StatusCode::SERVICE_UNAVAILABLE,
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
        .unwrap_or_else(|| format!("{base}/portal/payments?checkout=success&invoice={}", invoice.invoice_no));
    let cancel_url = state
        .stripe
        .cancel_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{base}/portal/payments?checkout=cancelled&invoice={}", invoice.invoice_no));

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
        ("line_items[0][price_data][product_data][name]", product_name),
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
                StatusCode::BAD_GATEWAY,
                "stripe_unreachable",
                "Could not reach Stripe Checkout. Please try again.",
            )
        })?;

    if !resp.status().is_success() {
        let status_code = resp.status().as_u16();
        let detail = resp.text().await.unwrap_or_default();
        tracing::warn!(status = status_code, detail = %detail, "Stripe checkout session failed");
        return Err(api_err(
            StatusCode::BAD_GATEWAY,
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
            StatusCode::BAD_GATEWAY,
            "stripe_parse_error",
            "Could not read Stripe checkout session response.",
        )
    })?;

    let Some(checkout_url) = session.url else {
        return Err(api_err(
            StatusCode::BAD_GATEWAY,
            "stripe_missing_url",
            "Stripe did not return a checkout URL.",
        ));
    };

    Ok(Json(CreateCheckoutResponse {
        checkout_url,
        session_id: session.id,
    }))
}

#[derive(Serialize)]
pub(super) struct WebhookAck {
    received: bool,
}

fn verify_stripe_signature(secret: &str, sig_header: &str, payload: &[u8]) -> bool {
    let mut timestamp: Option<&str> = None;
    let mut signatures: Vec<&str> = Vec::new();
    for part in sig_header.split(',') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        match k.trim() {
            "t" => timestamp = Some(v.trim()),
            "v1" => signatures.push(v.trim()),
            _ => {}
        }
    }
    let Some(ts) = timestamp else {
        return false;
    };
    if signatures.is_empty() {
        return false;
    }
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(ts.as_bytes());
    mac.update(b".");
    mac.update(payload);
    let expected = hex::encode(mac.finalize().into_bytes());
    signatures.iter().any(|sig| constant_time_eq(sig.as_bytes(), expected.as_bytes()))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub(super) async fn stripe_webhook(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<WebhookAck> {
    let Some(webhook_secret) = state
        .stripe
        .webhook_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("CHANGE_ME"))
    else {
        return Err(api_err(
            StatusCode::SERVICE_UNAVAILABLE,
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
            StatusCode::BAD_REQUEST,
            "invalid_signature",
            "Invalid Stripe-Signature header.",
        ));
    }

    let event: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| api_err(StatusCode::BAD_REQUEST, "invalid_json", "Invalid webhook payload."))?;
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
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_event", "Missing event id or type."));
    }

    // Record event idempotently in stripe_webhook_events
    let inserted = sqlx::query(
        r#"
        INSERT INTO stripe_webhook_events (id, event_type, payload)
        VALUES ($1, $2, $3)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(event_id)
    .bind(event_type)
    .bind(&event)
    .execute(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to store webhook event."))?;

    if inserted.rows_affected() == 0 {
        return Ok(Json(WebhookAck { received: true }));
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
            let session_id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or(event_id);

            if is_uuid_like(invoice_id) && is_uuid_like(client_id) && amount_total > 0 {
                let payment_no = format!(
                    "PAY-STR-{}",
                    &session_id.chars().rev().take(10).collect::<String>().chars().rev().collect::<String>()
                );
                let _ = sqlx::query(
                    r#"
                    INSERT INTO payments (
                        payment_no, client_id, invoice_id, method, status,
                        currency, amount_minor, stripe_payment_intent_id, reference_no, received_at
                    )
                    VALUES ($1, $2::uuid, $3::uuid, 'stripe', 'succeeded', $4, $5, $6, $7, now())
                    ON CONFLICT (stripe_payment_intent_id) DO NOTHING
                    "#,
                )
                .bind(&payment_no)
                .bind(client_id)
                .bind(invoice_id)
                .bind(&currency)
                .bind(amount_total)
                .bind(&payment_intent)
                .bind(session_id)
                .execute(&state.db)
                .await;

                // Recompute invoice status
                let _ = sqlx::query(
                    r#"
                    UPDATE invoices i
                    SET status = CASE
                        WHEN COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id = i.id AND p.status = 'succeeded'), 0) >= i.total_minor
                            THEN 'paid'
                        WHEN COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id = i.id AND p.status = 'succeeded'), 0) > 0
                            THEN 'partially_paid'
                        ELSE i.status
                    END
                    WHERE i.id::text = $1
                    "#,
                )
                .bind(invoice_id)
                .execute(&state.db)
                .await;
            }
        }
    }

    let _ = sqlx::query("UPDATE stripe_webhook_events SET processed_at = now() WHERE id = $1")
        .bind(event_id)
        .execute(&state.db)
        .await;

    Ok(Json(WebhookAck { received: true }))
}

// ---------------------------------------------------------------------------
// C.7 & C.10 Proposals: List, Detail, Confirm, Comments & Revision Requests
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ProposalSummaryItem {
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
pub(super) struct ProposalsListBody {
    proposals: Vec<ProposalSummaryItem>,
}

pub(super) async fn list_proposals(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ProposalsListBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let proposals: Vec<ProposalSummaryItem> = sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.proposal_no,
               p.status,
               p.currency::text AS currency,
               p.total_minor,
               to_char(p.valid_until, 'YYYY-MM-DD') AS valid_until,
               to_char(p.sent_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS sent_at,
               to_char(p.accepted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS accepted_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS owner_name,
               to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
               NULLIF(TRIM(v.content->>'title'), '') AS title
        FROM proposals p
        JOIN staff_users su ON su.id = p.owner_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        WHERE (
            p.client_id::text = $1
            OR (
              p.client_id IS NULL
              AND p.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $1
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $1)
              )
            )
          )
          AND p.status NOT IN ('draft', 'pending_approval')
        ORDER BY p.created_at DESC, p.id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load proposals."))?;

    Ok(Json(ProposalsListBody { proposals }))
}

#[derive(Serialize)]
pub(super) struct ProposalDetailBody {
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

/// Proposal sections a client can ask to revise.
const PROPOSAL_SECTIONS: [(&str, &str); 6] = [
    ("title", "Title"),
    ("service", "Service"),
    ("pricing", "Pricing"),
    ("summary", "Summary"),
    ("items", "Included Items"),
    ("milestones", "Payment Milestones"),
];

fn section_label(section: &str) -> Option<&'static str> {
    PROPOSAL_SECTIONS
        .iter()
        .find(|(key, _)| *key == section)
        .map(|(_, label)| *label)
}

#[derive(Serialize, sqlx::FromRow)]
struct ProposalEventItem {
    id: String,
    event_type: String,
    actor_type: String,
    version_no: Option<i32>,
    occurred_at: String,
}

#[derive(sqlx::FromRow)]
struct ProposalVersionRow {
    id: String,
    version_no: i32,
    content: serde_json::Value,
    subtotal_minor: i64,
    discount_minor: i64,
    tax_minor: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProposalLineItem {
    id: String,
    kind: String,
    description: String,
    quantity: i32,
    unit_price_minor: i64,
    discount_minor: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProposalMilestoneItem {
    id: String,
    label: String,
    amount_minor: i64,
    due_on: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ProposalCommentItem {
    id: String,
    author_type: String,
    author_name: String,
    body: String,
    is_revision_request: bool,
    created_at: String,
    /// Section the revision request is about (title, service, pricing, summary, items, milestones).
    section: Option<String>,
}

pub(super) async fn get_proposal(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ProposalDetailBody> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid proposal id."));
    }

    let proposal: Option<ProposalSummaryItem> = sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.proposal_no,
               p.status,
               p.currency::text AS currency,
               p.total_minor,
               to_char(p.valid_until, 'YYYY-MM-DD') AS valid_until,
               to_char(p.sent_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS sent_at,
               to_char(p.accepted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS accepted_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS owner_name,
               to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
               NULLIF(TRIM(v.content->>'title'), '') AS title
        FROM proposals p
        JOIN staff_users su ON su.id = p.owner_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        WHERE p.id::text = $1 AND (
            p.client_id::text = $2
            OR (
              p.client_id IS NULL
              AND p.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          )
          AND p.status NOT IN ('draft', 'pending_approval')
        "#,
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, proposal_id = %id, "portal get_proposal query failed");
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load proposal.")
    })?;

    let Some(mut proposal) = proposal else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Proposal not found."));
    };

    // Mark 'sent' proposal as 'viewed' on first client view
    if proposal.status == "sent" {
        let _ = sqlx::query("UPDATE proposals SET status = 'viewed' WHERE id::text = $1 AND status = 'sent'")
            .bind(&id)
            .execute(&state.db)
            .await;
        proposal.status = "viewed".to_owned();
    }

    let version: Option<ProposalVersionRow> = sqlx::query_as(
        r#"
        SELECT pv.id::text AS id,
               pv.version_no,
               pv.content,
               pv.subtotal_minor,
               pv.discount_minor,
               pv.tax_minor
        FROM proposal_versions pv
        JOIN proposals p ON p.id = pv.proposal_id
        WHERE p.id::text = $1
        ORDER BY (pv.id = p.current_version_id) DESC, pv.version_no DESC
        LIMIT 1
        "#,
    )
    .bind(&id)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    let mut version_title: Option<String> = None;
    let mut version_service: Option<String> = None;
    let mut version_discount_pct: i32 = 0;
    let (version_no, subtotal_minor, discount_minor, tax_minor, notes, items, milestones) =
        if let Some(v) = version {
            let items: Vec<ProposalLineItem> = sqlx::query_as(
                r#"
                SELECT id::text AS id, kind, description, quantity, unit_price_minor, discount_minor
                FROM proposal_items
                WHERE version_id::text = $1
                ORDER BY sort_order ASC, id ASC
                "#,
            )
            .bind(&v.id)
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();

            let milestones: Vec<ProposalMilestoneItem> = sqlx::query_as(
                r#"
                SELECT id::text AS id, label, amount_minor, to_char(due_on, 'YYYY-MM-DD') AS due_on
                FROM proposal_payment_milestones
                WHERE version_id::text = $1
                ORDER BY sort_order ASC, id ASC
                "#,
            )
            .bind(&v.id)
            .fetch_all(&state.db)
            .await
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
            (None, proposal.total_minor, 0, 0, None, Vec::new(), Vec::new())
        };

    let comments = fetch_proposal_comments(&state.db, &id).await;

    let events: Vec<ProposalEventItem> = sqlx::query_as(
        r#"
        SELECT pe.id::text AS id,
               pe.event_type,
               pe.actor_type,
               pv.version_no,
               to_char(pe.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at
        FROM proposal_events pe
        LEFT JOIN proposal_versions pv ON pv.id = pe.version_id
        WHERE pe.proposal_id::text = $1
        ORDER BY pe.occurred_at ASC, pe.id ASC
        "#,
    )
    .bind(&id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let summary = notes.clone();
    if version_service.is_none() {
        version_service = sqlx::query_scalar::<_, String>(
            "SELECT t.name FROM proposals p JOIN proposal_templates t ON t.id = p.template_id WHERE p.id::text = $1",
        )
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .filter(|name| !name.trim().is_empty());
    }
    // The lead proposal stores the amount before discount and the discount as a
    // percentage; its net total is amount * (100 - discount %) / 100.
    let amount_minor = if subtotal_minor > 0 { subtotal_minor } else { proposal.total_minor };
    let (discount_amount_minor, net_total_minor) = if version_discount_pct > 0 {
        let net = amount_minor * (100 - i64::from(version_discount_pct)) / 100;
        (amount_minor - net, net + tax_minor)
    } else {
        ((discount_minor).max(0), amount_minor - discount_minor.max(0) + tax_minor)
    };
    Ok(Json(ProposalDetailBody {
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
    }))
}

/// First non-empty string among the given keys of a proposal version's content.
fn content_text(content: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|key| content.get(*key).and_then(|val| val.as_str()))
        .map(str::trim)
        .find(|text| !text.is_empty())
        .map(str::to_owned)
}

async fn fetch_proposal_comments(db: &sqlx::PgPool, proposal_id: &str) -> Vec<ProposalCommentItem> {
    sqlx::query_as(
        r#"
        SELECT pc.id::text AS id,
               pc.author_type,
               CASE pc.author_type
                   WHEN 'staff' THEN COALESCE(
                       (SELECT TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) FROM staff_users su WHERE su.id = pc.author_id),
                       'Consultant'
                   )
                   ELSE COALESCE(
                       (SELECT TRIM(CONCAT_WS(' ', c.first_name, c.last_name))
                        FROM portal_users pu JOIN clients c ON c.id = pu.client_id
                        WHERE pu.id = pc.author_id),
                       'You'
                   )
               END AS author_name,
               pc.body,
               pc.is_revision_request,
               to_char(pc.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
               pc.section
        FROM proposal_comments pc
        WHERE pc.proposal_id::text = $1
        ORDER BY pc.created_at ASC, pc.id ASC
        "#,
    )
    .bind(proposal_id)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}

#[derive(Serialize)]
pub(super) struct ProposalCommentsListBody {
    comments: Vec<ProposalCommentItem>,
}

pub(super) async fn list_proposal_comments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ProposalCommentsListBody> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid proposal id."));
    }
    let exists: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM proposals WHERE id::text = $1 AND (
            proposals.client_id::text = $2
            OR (
              proposals.client_id IS NULL
              AND proposals.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          ) AND status NOT IN ('draft', 'pending_approval')",
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error."))?;
    if exists.is_none() {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Proposal not found."));
    }
    let comments = fetch_proposal_comments(&state.db, &id).await;
    Ok(Json(ProposalCommentsListBody { comments }))
}

#[derive(Deserialize)]
pub(super) struct AddProposalCommentRequest {
    body: String,
    #[serde(default)]
    request_revision: bool,
    /// Alias accepted from clients that send the column name instead.
    #[serde(default)]
    is_revision_request: bool,
    /// Optional proposal section the revision request is about.
    #[serde(default)]
    section: Option<String>,
}

/// Statuses in which the client may comment, ask for updates or request revisions.
/// `accepted` stays open: staff can mark a proposal confirmed, and the client
/// can still comment or ask for a revision afterwards. Rejected and expired are closed.
const CLIENT_OPEN_STATUSES: [&str; 5] = ["approved", "sent", "viewed", "negotiation", "accepted"];

pub(super) async fn add_proposal_comment(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<AddProposalCommentRequest>,
) -> ApiResult<ProposalCommentItem> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid proposal id."));
    }
    let trimmed = req.body.trim();
    if trimmed.is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "empty_comment", "Please enter a comment."));
    }
    if trimmed.len() > 2000 {
        return Err(api_err(StatusCode::BAD_REQUEST, "too_long", "Comment is too long (max 2000 characters)."));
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
            return Err(api_err(
                StatusCode::BAD_REQUEST,
                "invalid_section",
                "Unknown proposal section.",
            ));
        }
    }

    let row: Option<(Option<String>, String, String, String)> = sqlx::query_as(
        "SELECT current_version_id::text, status, owner_id::text, proposal_no FROM proposals WHERE id::text = $1 AND (
            proposals.client_id::text = $2
            OR (
              proposals.client_id IS NULL
              AND proposals.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          ) AND status NOT IN ('draft', 'pending_approval')",
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error."))?;

    let Some((version_id, status, owner_id, proposal_no)) = row else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Proposal not found."));
    };
    if !CLIENT_OPEN_STATUSES.contains(&status.as_str()) {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "proposal_closed",
            "This proposal is closed, so comments and revision requests can no longer be added.",
        ));
    }

    let mut tx = state.db.begin().await.map_err(|_| {
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error.")
    })?;

    let inserted_id: String = sqlx::query_scalar(
        r#"
        INSERT INTO proposal_comments (proposal_id, version_id, author_type, author_id, body, is_revision_request, section)
        VALUES ($1::uuid, NULLIF($2, '')::uuid, 'portal', $3::uuid, $4, $5, $6)
        RETURNING id::text
        "#,
    )
    .bind(&id)
    .bind(version_id.as_deref().unwrap_or(""))
    .bind(caller.portal_user_id.to_string())
    .bind(trimmed)
    .bind(is_revision)
    .bind(section.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not save comment."))?;

    if is_revision {
        sqlx::query("UPDATE proposals SET status = 'negotiation' WHERE id::text = $1 AND status IN ('approved', 'sent', 'viewed', 'negotiation', 'accepted')")
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not update proposal."))?;
    }

    let event_type = if is_revision { "revision_requested" } else { "commented" };
    sqlx::query(
        r#"
        INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id, meta)
        VALUES ($1::uuid, NULLIF($2, '')::uuid, $3, 'portal', $4::uuid, $5)
        "#,
    )
    .bind(&id)
    .bind(version_id.as_deref().unwrap_or(""))
    .bind(event_type)
    .bind(caller.portal_user_id.to_string())
    .bind(serde_json::json!({ "comment_id": inserted_id, "request_revision": is_revision, "section": section }))
    .execute(&mut *tx)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not save comment."))?;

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
    sqlx::query(
        r#"
        INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
        VALUES ('staff', $1::uuid, $2, $3, $4, $5)
        "#,
    )
    .bind(&owner_id)
    .bind(kind)
    .bind(&title)
    .bind(trimmed)
    .bind(format!("/sales/proposals/{id}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not notify consultant."))?;

    tx.commit().await.map_err(|_| {
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not save comment.")
    })?;

    let comments = fetch_proposal_comments(&state.db, &id).await;
    let item = comments
        .into_iter()
        .find(|c| c.id == inserted_id)
        .ok_or_else(|| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Saved comment could not be loaded."))?;
    Ok(Json(item))
}


/// E-signature recorded when a client signs a proposal or contract.
#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ProposalSignatureItem {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
}

async fn proposal_signatures(db: &sqlx::PgPool, proposal_id: &str) -> Vec<ProposalSignatureItem> {
    sqlx::query_as(
        r#"
        SELECT id::text AS id,
               signer_type,
               signer_name,
               signature_data,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               evidence_hash
        FROM proposal_signatures
        WHERE proposal_id::text = $1
        ORDER BY signed_at ASC
        "#,
    )
    .bind(proposal_id)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}

#[derive(Serialize)]
pub(super) struct ConfirmProposalResponse {
    id: String,
    status: String,
    accepted_at: String,
}

#[derive(Deserialize, Default)]
pub(super) struct ConfirmProposalRequest {
    #[serde(default)]
    signer_name: String,
    #[serde(default)]
    signature_data: Option<String>,
    #[serde(default)]
    consent_accepted: bool,
}

/// C.7 & C.12 — the client approves a proposal by signing it electronically,
/// the same way they sign a contract: typed full legal name plus consent.
pub(super) async fn confirm_proposal(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ConfirmProposalRequest>>,
) -> ApiResult<ConfirmProposalResponse> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid proposal id."));
    }
    let req = body.map(|Json(value)| value).unwrap_or_default();
    if !req.consent_accepted {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "consent_required",
            "Please confirm that you agree to sign this proposal electronically.",
        ));
    }
    let signer_name = req.signer_name.trim().to_owned();
    if signer_name.len() < 2 || signer_name.len() > 160 {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "invalid_signer_name",
            "Please type your full legal name to sign.",
        ));
    }

    let before: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT status, proposal_no, current_version_id::text FROM proposals WHERE id::text = $1 AND (
            proposals.client_id::text = $2
            OR (
              proposals.client_id IS NULL
              AND proposals.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          )",
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to confirm proposal."))?;
    let Some((before_status, proposal_no, version_id)) = before else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Proposal not found."));
    };
    if matches!(before_status.as_str(), "draft" | "pending_approval") {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Proposal not found."));
    }

    // Staff can mark a proposal accepted. That is not the client's own approval,
    // so record the client's confirmation unless the client already confirmed it.
    let client_already_confirmed: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM proposal_events WHERE proposal_id::text = $1 AND actor_type = 'portal' AND event_type IN ('client_accepted', 'accepted'))",
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(false);

    let already_signed: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM proposal_signatures WHERE proposal_id::text = $1 AND signer_type = 'portal' AND signer_id = $2::uuid)",
    )
    .bind(&id)
    .bind(caller.portal_user_id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap_or(false);
    if already_signed {
        return Err(api_err(
            StatusCode::CONFLICT,
            "already_signed",
            "You have already signed this proposal.",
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

    let mut tx = state.db.begin().await.map_err(|_| {
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not start signing transaction.")
    })?;

    let updated: Option<(String, String, String)> = sqlx::query_as(
        r#"
        UPDATE proposals
        SET status = 'accepted',
            accepted_at = COALESCE(accepted_at, now())
        WHERE id::text = $1
          AND status IN ('approved', 'sent', 'viewed', 'negotiation', 'accepted')
        RETURNING status, to_char(accepted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), owner_id::text
        "#,
    )
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to confirm proposal."))?;

    let Some((status, accepted_at, owner_id)) = updated else {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "cannot_confirm",
            "This proposal cannot be confirmed right now.",
        ));
    };

    sqlx::query(
        r#"
        INSERT INTO proposal_signatures (
            proposal_id, signer_type, signer_id, ip_address, user_agent,
            evidence_hash, signer_name, signature_data, consent_accepted
        )
        VALUES ($1::uuid, 'portal', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7, TRUE)
        ON CONFLICT (proposal_id, signer_type, signer_id) DO NOTHING
        "#,
    )
    .bind(&id)
    .bind(caller.portal_user_id.to_string())
    .bind(&ip_str)
    .bind(&ua)
    .bind(&evidence_hash)
    .bind(&signer_name)
    .bind(&signature_data)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "proposal signature insert failed");
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not record signature.")
    })?;

    if !client_already_confirmed {
        let _ = sqlx::query(
            r#"
            INSERT INTO proposal_events (proposal_id, event_type, actor_type, actor_id, meta)
            VALUES ($1::uuid, 'client_accepted', 'portal', $2::uuid, jsonb_build_object('signed', true, 'signer_name', $3::text))
            "#,
        )
        .bind(&id)
        .bind(caller.portal_user_id.to_string())
        .bind(&signer_name)
        .execute(&mut *tx)
        .await;

        let _ = sqlx::query(
            r#"
            INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
            VALUES ('staff', $1::uuid, 'proposal_accepted', $2, 'The client signed and confirmed this proposal in the client portal.', $3)
            "#,
        )
        .bind(&owner_id)
        .bind(format!("Proposal {proposal_no} signed by client"))
        .bind(format!("/sales/proposals/{id}"))
        .execute(&mut *tx)
        .await;
    }

    tx.commit().await.map_err(|_| {
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not commit signature.")
    })?;

    Ok(Json(ConfirmProposalResponse {
        id,
        status,
        accepted_at,
    }))
}

// ---------------------------------------------------------------------------
// C.7 & C.12 Contracts: List, Detail & E-Signature
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ContractSummaryItem {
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
pub(super) struct ContractsListBody {
    contracts: Vec<ContractSummaryItem>,
}

pub(super) async fn list_contracts(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ContractsListBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let contracts: Vec<ContractSummaryItem> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               contract_no,
               kind,
               status,
               version_no,
               to_char(starts_on, 'YYYY-MM-DD') AS starts_on,
               to_char(expires_on, 'YYYY-MM-DD') AS expires_on,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM contracts
        WHERE client_id::text = $1 AND status <> 'draft'
        ORDER BY created_at DESC, id DESC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load contracts."))?;

    Ok(Json(ContractsListBody { contracts }))
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ContractSignatureItem {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
}

#[derive(Serialize)]
pub(super) struct ContractDetailBody {
    contract: ContractSummaryItem,
    content: serde_json::Value,
    signatures: Vec<ContractSignatureItem>,
}

#[derive(sqlx::FromRow)]
struct ContractDetailRow {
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

pub(super) async fn get_contract(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ContractDetailBody> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid contract id."));
    }

    let row: Option<ContractDetailRow> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               contract_no,
               kind,
               status,
               version_no,
               content,
               to_char(starts_on, 'YYYY-MM-DD') AS starts_on,
               to_char(expires_on, 'YYYY-MM-DD') AS expires_on,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM contracts
        WHERE id::text = $1 AND client_id::text = $2
        "#,
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load contract."))?;

    let Some(row) = row else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Contract not found."));
    };

    let signatures: Vec<ContractSignatureItem> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               signer_type,
               signer_name,
               signature_data,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               evidence_hash
        FROM contract_signatures
        WHERE contract_id::text = $1
        ORDER BY signed_at ASC
        "#,
    )
    .bind(&id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    Ok(Json(ContractDetailBody {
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
    }))
}

#[derive(Deserialize)]
pub(super) struct SignContractRequest {
    signer_name: String,
    #[serde(default)]
    signature_data: Option<String>,
    consent_accepted: bool,
}

#[derive(Serialize)]
pub(super) struct SignContractResponse {
    contract_id: String,
    status: String,
    signed_at: String,
    signer_name: String,
    evidence_hash: String,
}

pub(super) async fn sign_contract(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<SignContractRequest>,
) -> ApiResult<SignContractResponse> {
    let caller = require_portal_caller(&state, &headers)?;
    if !is_uuid_like(&id) {
        return Err(api_err(StatusCode::BAD_REQUEST, "invalid_id", "Invalid contract id."));
    }
    if !req.consent_accepted {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "consent_required",
            "Please confirm that you agree to sign this contract electronically.",
        ));
    }
    let signer_name = req.signer_name.trim();
    if signer_name.len() < 2 || signer_name.len() > 160 {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "invalid_signer_name",
            "Please type your full legal name to sign.",
        ));
    }

    let row: Option<(String, String, serde_json::Value, Option<String>)> = sqlx::query_as(
        r#"
        SELECT contract_no, status, content, signed_at::text
        FROM contracts
        WHERE id::text = $1 AND client_id::text = $2
        "#,
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load contract."))?;

    let Some((contract_no, status, content, existing_signed_at)) = row else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Contract not found."));
    };
    if existing_signed_at.is_some() || status == "signed" || status == "active" {
        return Err(api_err(
            StatusCode::CONFLICT,
            "already_signed",
            "This contract has already been signed.",
        ));
    }
    if status != "sent" {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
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

    let mut tx = state.db.begin().await.map_err(|_| {
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not start signing transaction.")
    })?;

    sqlx::query(
        r#"
        INSERT INTO contract_signatures (
            contract_id, signer_type, signer_id, ip_address, user_agent,
            evidence_hash, signer_name, signature_data
        )
        VALUES ($1::uuid, 'portal', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7)
        "#,
    )
    .bind(&id)
    .bind(caller.portal_user_id.to_string())
    .bind(&ip_str)
    .bind(&ua)
    .bind(&evidence_hash)
    .bind(signer_name)
    .bind(signature_data)
    .execute(&mut *tx)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not record signature."))?;

    let signed_at: String = sqlx::query_scalar(
        r#"
        UPDATE contracts
        SET status = 'signed', signed_at = now()
        WHERE id::text = $1 AND client_id::text = $2
        RETURNING to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI')
        "#,
    )
    .bind(&id)
    .bind(caller.client_id.to_string())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not finalize contract signature."))?;

    tx.commit().await.map_err(|_| {
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not commit signature.")
    })?;

    Ok(Json(SignContractResponse {
        contract_id: id,
        status: "signed".to_owned(),
        signed_at,
        signer_name: signer_name.to_owned(),
        evidence_hash,
    }))
}
