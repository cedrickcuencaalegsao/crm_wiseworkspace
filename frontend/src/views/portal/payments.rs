use base64::Engine;
use dioxus::prelude::*;
use wasm_bindgen::JsCast;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{
    create_stripe_checkout, download_document_bytes, fetch_documents, fetch_payment_receipt,
    fetch_payments, upload_document, ExchangeRateItem, PaymentReceipt, PaymentsOverview,
    PortalApiError, PortalDocumentsData, UploadDocumentPayload,
};
use crate::routes::Route;

use super::locale::{format_portal_money, format_status_label, use_portal_locale};
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

fn convert_minor(
    amount_minor: i64,
    from: &str,
    to: &str,
    rates: &[ExchangeRateItem],
) -> Option<i64> {
    let f = from.trim().to_ascii_uppercase();
    let t = to.trim().to_ascii_uppercase();
    if f == t {
        return Some(amount_minor);
    }
    if let Some(r) = rates
        .iter()
        .find(|r| r.base_currency.eq_ignore_ascii_case(&f) && r.quote_currency.eq_ignore_ascii_case(&t))
    {
        return Some(((amount_minor as f64) * r.rate).round() as i64);
    }
    if let Some(r) = rates
        .iter()
        .find(|r| r.base_currency.eq_ignore_ascii_case(&t) && r.quote_currency.eq_ignore_ascii_case(&f))
    {
        if r.rate > 0.0 {
            return Some(((amount_minor as f64) / r.rate).round() as i64);
        }
    }
    None
}

fn trigger_browser_download(bytes: &[u8], file_name: &str, mime_type: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime_type);
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = document.create_element("a") {
        if let Ok(anchor) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
            anchor.set_href(&url);
            anchor.set_download(file_name);
            anchor.click();
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn format_bytes(size: Option<i64>) -> String {
    let Some(b) = size else {
        return "—".to_owned();
    };
    if b < 1024 {
        format!("{b} B")
    } else if b < 1024 * 1024 {
        format!("{:.1} KB", (b as f64) / 1024.0)
    } else {
        format!("{:.2} MB", (b as f64) / (1024.0 * 1024.0))
    }
}

/// Payment methods a client can choose on the payments page.
struct PortalPayMethod {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    icon: &'static str,
    /// True when the portal can complete the payment online by itself.
    online: bool,
}

const PORTAL_PAY_METHODS: [PortalPayMethod; 5] = [
    PortalPayMethod {
        id: "paypal",
        label: "PayPal",
        hint: "Pay with your PayPal account",
        icon: icons::WALLET,
        online: false,
    },
    PortalPayMethod {
        id: "stripe",
        label: "Stripe",
        hint: "Pay online by card",
        icon: icons::CREDIT_CARD,
        online: true,
    },
    PortalPayMethod {
        id: "bank_transfer",
        label: "Bank Transfer",
        hint: "Transfer from your bank",
        icon: icons::LANDMARK,
        online: false,
    },
    PortalPayMethod {
        id: "gcash",
        label: "GCash",
        hint: "Pay with the GCash app",
        icon: icons::SMARTPHONE,
        online: false,
    },
    PortalPayMethod {
        id: "maya",
        label: "Maya",
        hint: "Pay with the Maya app",
        icon: icons::BANKNOTE,
        online: false,
    },
];

fn pay_method(id: &str) -> &'static PortalPayMethod {
    PORTAL_PAY_METHODS
        .iter()
        .find(|m| m.id == id)
        .unwrap_or(&PORTAL_PAY_METHODS[1])
}

/// Next step for a method the portal cannot complete online. No account
/// numbers are shown because none are stored in the system.
fn manual_method_steps(id: &str) -> &'static str {
    match id {
        "paypal" => {
            "PayPal checkout is not connected to the portal yet. Message your consultant to ask for the Wise PayPal payment details, then upload your PayPal receipt here."
        }
        "bank_transfer" => {
            "Message your consultant for the Wise bank account details, make the transfer, then upload your deposit slip or transfer receipt here."
        }
        "gcash" => {
            "Message your consultant for the Wise GCash details, send the payment, then upload your GCash receipt or screenshot here."
        }
        "maya" => {
            "Message your consultant for the Wise Maya details, send the payment, then upload your Maya receipt or screenshot here."
        }
        _ => "Message your consultant for payment details, then upload your proof of payment here.",
    }
}

/// Grid of the five payment methods. `scope` keeps element ids unique when the
/// grid appears both in the Payment Options card and on an invoice.
fn pay_method_grid(
    scope: &str,
    selected: &str,
    stripe_enabled: bool,
    mut chosen: Signal<String>,
) -> Element {
    rsx! {
        div {
            class: "portal-pay-methods",
            role: "radiogroup",
            aria_label: "Payment Options",
            for method in PORTAL_PAY_METHODS.iter() {
                {
                    let id = method.id;
                    let is_selected = selected == id;
                    let class = if is_selected { "portal-pay-method is-selected" } else { "portal-pay-method" };
                    let status = if method.online {
                        if stripe_enabled { "Online Checkout" } else { "Checkout Unavailable" }
                    } else {
                        "Pay, Then Upload Proof"
                    };
                    rsx! {
                        button {
                            key: "{scope}-{id}",
                            class: "{class}",
                            r#type: "button",
                            role: "radio",
                            aria_checked: if is_selected { "true" } else { "false" },
                            onclick: move |_| chosen.set(id.to_owned()),
                            span { class: "portal-pay-method-icon",
                                Icon { svg: method.icon, size: 22 }
                            }
                            span { class: "portal-pay-method-text",
                                span { class: "portal-pay-method-name", "{method.label}" }
                                span { class: "portal-pay-method-hint", "{method.hint}" }
                            }
                            span { class: "portal-pay-method-status",
                                if is_selected {
                                    Icon { svg: icons::CHECK, size: 14 }
                                }
                                span { "{status}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// C.6, C.10, C.11 — Invoices, payment status in own currency, Stripe Checkout, and official receipts.
#[component]
pub fn ClientPayments() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut data = use_signal(|| None::<PaymentsOverview>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
    let mut paying_invoice = use_signal(|| None::<String>);
    let chosen_method = use_signal(|| "stripe".to_owned());
    let mut proof_uploading = use_signal(|| false);
    let mut proof_status = use_signal(|| None::<String>);
    let mut proof_invoice_no = use_signal(|| None::<String>);
    let mut active_receipt = use_signal(|| None::<PaymentReceipt>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_payments(&session.access_token).await {
                Ok(ov) => {
                    data.set(Some(ov));
                    loading.set(false);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    });

    // Upload proof of a manual payment (PayPal, bank transfer, GCash, Maya).
    // The file is stored as a portal document for staff review. It never
    // changes the invoice or records a payment.
    let on_proof_selected = move |evt: Event<FormData>| {
        let files = evt.files();
        let Some(file) = files.into_iter().next() else {
            return;
        };
        let Some(doc_type) = data().and_then(|ov| ov.proof_document_type_id.clone()) else {
            proof_status.set(Some(
                "Proof upload is not available right now. Please upload it from Documents or message your consultant.".to_owned(),
            ));
            return;
        };
        let method_label = pay_method(&chosen_method()).label;
        let invoice_no = proof_invoice_no();
        let Some(session) = auth.client() else {
            return;
        };
        proof_uploading.set(true);
        proof_status.set(None);
        spawn(async move {
            let original = file.name();
            let mime_type = file.content_type();
            match file.read_bytes().await {
                Ok(bytes) => {
                    if bytes.len() > 10 * 1024 * 1024 {
                        proof_status.set(Some("File exceeds the 10 MB limit.".to_owned()));
                        proof_uploading.set(false);
                        return;
                    }
                    let prefix = match invoice_no.as_deref() {
                        Some(no) => format!("{method_label} proof - Invoice {no} - "),
                        None => format!("{method_label} proof - "),
                    };
                    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes.as_ref());
                    let payload = UploadDocumentPayload {
                        document_type_id: doc_type,
                        file_name: format!("{prefix}{original}"),
                        mime_type,
                        content_base64: b64,
                        expires_on: None,
                        replaces_document_id: None,
                    };
                    match upload_document(&session.access_token, &payload).await {
                        Ok(saved) => {
                            proof_status.set(Some(format!(
                                "Uploaded {} for review. Your invoice stays unpaid until staff confirms the payment.",
                                saved.file_name
                            )));
                            proof_uploading.set(false);
                        }
                        Err(PortalApiError::Unauthorized) => {
                            auth.sign_out();
                            nav.replace(Route::ClientAuth {});
                        }
                        Err(err) => {
                            proof_status.set(Some(err.message().to_owned()));
                            proof_uploading.set(false);
                        }
                    }
                }
                Err(_) => {
                    proof_status.set(Some("Could not read the selected file.".to_owned()));
                    proof_uploading.set(false);
                }
            }
        });
    };

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.payments}" }
                p { class: "page-sub", "{text.payments_sub}" }
            }

            if let Some(msg) = notice() {
                div { class: "card portal-banner",
                    p { "{msg}" }
                    button {
                        class: "portal-mini-btn",
                        r#type: "button",
                        onclick: move |_| notice.set(None),
                        "Dismiss"
                    }
                }
            }

            if loading() && data().is_none() {
                PortalSkeleton { kind: SkeletonKind::Payments, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button {
                        class: "portal-profile-retry",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        "{text.retry}"
                    }
                }
            } else if let Some(ov) = data() {
                // Summary tiles
                {
                    let currency = ov
                        .preferred_currency
                        .clone()
                        .or_else(|| ov.invoices.first().map(|inv| inv.currency.clone()))
                        .or_else(|| ov.payments.first().map(|pay| pay.currency.clone()))
                        .unwrap_or_else(|| "PHP".to_owned());
                    let outstanding: i64 = ov
                        .invoices
                        .iter()
                        .filter(|inv| inv.balance_minor > 0)
                        .map(|inv| {
                            if inv.currency.eq_ignore_ascii_case(&currency) {
                                Some(inv.balance_minor)
                            } else {
                                convert_minor(inv.balance_minor, &inv.currency, &currency, &ov.exchange_rates)
                            }
                        })
                        .flatten()
                        .sum();
                    let open_count = ov.invoices.iter().filter(|inv| inv.balance_minor > 0).count();
                    let paid_total: i64 = ov
                        .payments
                        .iter()
                        .map(|pay| {
                            if pay.currency.eq_ignore_ascii_case(&currency) {
                                Some(pay.amount_minor)
                            } else {
                                convert_minor(pay.amount_minor, &pay.currency, &currency, &ov.exchange_rates)
                            }
                        })
                        .flatten()
                        .sum();
                    rsx! {
                        div { class: "portal-kpi-grid portal-skeleton-tiles",
                            div { class: "portal-kpi",
                                span { class: "portal-kpi-label",
                                    Icon { svg: icons::CREDIT_CARD, size: 16 }
                                    span { "Outstanding Balance" }
                                }
                                strong { class: "portal-kpi-val", "{format_portal_money(outstanding, &currency)}" }
                                span { class: "portal-kpi-hint", "{open_count} open" }
                            }
                            div { class: "portal-kpi",
                                span { class: "portal-kpi-label",
                                    Icon { svg: icons::SHEET, size: 16 }
                                    span { "Invoices" }
                                }
                                strong { class: "portal-kpi-val", "{ov.invoices.len()}" }
                                span { class: "portal-kpi-hint", "Issued to your folio" }
                            }
                            div { class: "portal-kpi",
                                span { class: "portal-kpi-label",
                                    Icon { svg: icons::RECEIPT, size: 16 }
                                    span { "Payments Recorded" }
                                }
                                strong { class: "portal-kpi-val", "{format_portal_money(paid_total, &currency)}" }
                                span { class: "portal-kpi-hint", "{ov.payments.len()} payments" }
                            }
                        }
                    }
                }

                // Payment options: always visible, even when there are no invoices.
                {
                    let selected = chosen_method();
                    let method = pay_method(&selected);
                    let stripe_enabled = ov.stripe_enabled;
                    let proof_type = ov.proof_document_type_id.clone();
                    let payable: Vec<(String, String)> = ov
                        .invoices
                        .iter()
                        .filter(|inv| inv.balance_minor > 0 && matches!(inv.status.as_str(), "issued" | "partially_paid"))
                        .map(|inv| (inv.id.clone(), inv.invoice_no.clone()))
                        .collect();
                    let has_payable = !payable.is_empty();
                    let is_uploading = proof_uploading();
                    let can_upload = proof_type.is_some();
                    rsx! {
                        div { id: "portal-payment-options", class: "card portal-pay-options",
                            div { class: "portal-section-head",
                                h2 { class: "card-title", "Payment Options" }
                                span { class: "portal-profile-badge is-folio", "Selected: {method.label}" }
                            }
                            p { class: "page-sub portal-pay-options-sub",
                                "Choose how you want to pay. Choosing a method does not mark an invoice as paid."
                            }
                            {pay_method_grid("options", &selected, stripe_enabled, chosen_method)}

                            div { class: "portal-pay-detail", aria_live: "polite",
                                div { class: "portal-pay-detail-head",
                                    span { class: "portal-pay-method-icon",
                                        Icon { svg: method.icon, size: 22 }
                                    }
                                    div {
                                        h3 { class: "portal-pay-detail-title", "{method.label}" }
                                        if method.online {
                                            p { class: "portal-pay-detail-text",
                                                if !stripe_enabled {
                                                    "Online Stripe payments are not available yet. Please message your consultant to arrange payment."
                                                } else if has_payable {
                                                    "Pay securely by card through Stripe Checkout. Use Pay Online with Stripe on the invoice you want to pay below."
                                                } else {
                                                    "Pay securely by card through Stripe Checkout. When your consultant issues an invoice, Pay Online with Stripe appears on it."
                                                }
                                            }
                                        } else {
                                            p { class: "portal-pay-detail-text", "{manual_method_steps(method.id)}" }
                                        }
                                    }
                                }
                                if !method.online {
                                    ol { class: "portal-pay-steps",
                                        li { "Message your consultant to get the {method.label} payment details." }
                                        li { "Send your payment and keep the receipt or screenshot." }
                                        li { "Upload the proof of payment here. Staff will confirm it before the invoice is marked as paid." }
                                    }
                                    div { class: "portal-pay-detail-actions",
                                        Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                            Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                            span { "{text.message_consultant}" }
                                        }
                                        if can_upload {
                                            label { class: "portal-btn portal-btn-primary portal-pay-upload",
                                                Icon { svg: icons::UPLOAD, size: 16 }
                                                span {
                                                    if is_uploading {
                                                        "Uploading…"
                                                    } else {
                                                        "Upload Proof of Payment"
                                                    }
                                                }
                                                input {
                                                    class: "portal-pay-file-input",
                                                    r#type: "file",
                                                    accept: ".pdf,.png,.jpg,.jpeg,.webp,.doc,.docx,.xls,.xlsx,.txt",
                                                    disabled: is_uploading,
                                                    aria_label: "Upload Proof of Payment",
                                                    onchange: on_proof_selected,
                                                }
                                            }
                                        } else {
                                            Link { class: "portal-btn portal-btn-primary", to: Route::ClientDocuments {},
                                                Icon { svg: icons::FILE_UP, size: 16 }
                                                span { "Upload Proof in Documents" }
                                            }
                                        }
                                    }
                                    if let Some(msg) = proof_status() {
                                        p { class: "portal-pay-proof-status", role: "status", "{msg}" }
                                    }
                                }
                            }
                        }
                    }
                }

                // Invoices section
                div { class: "card",
                    div { class: "portal-section-head",
                        h2 { class: "card-title", "Invoices" }
                        if let Some(pref_cur) = ov.preferred_currency.as_deref() {
                            span { class: "portal-profile-badge is-folio", "Preferred currency: {pref_cur}" }
                        }
                    }
                    if ov.invoices.is_empty() {
                        PortalEmptyState {
                            icon: icons::CREDIT_CARD,
                            title: "No Invoices Yet",
                            text: "No invoices have been issued yet. When your consultant issues one, you can review the balance and pay online here.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientProposals {},
                                Icon { svg: icons::FILE_TEXT, size: 16 }
                                span { "{text.proposals}" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    } else {
                        div { class: "portal-invoice-list",
                            for inv in ov.invoices.iter() {
                                {
                                    let inv_id = inv.id.clone();
                                    let is_paying = paying_invoice().as_deref() == Some(inv.id.as_str());
                                    let pref_hint = ov.preferred_currency.as_deref().and_then(|pref| {
                                        if pref.eq_ignore_ascii_case(&inv.currency) {
                                            None
                                        } else {
                                            convert_minor(inv.balance_minor, &inv.currency, pref, &ov.exchange_rates)
                                                .map(|amt| format!("≈ {}", format_portal_money(amt, pref)))
                                        }
                                    });
                                    rsx! {
                                        div { key: "{inv.id}", class: "portal-invoice-card",
                                            div { class: "portal-profile-head",
                                                div {
                                                    strong { "{inv.invoice_no}" }
                                                    p { class: "portal-profile-meta",
                                                        if let Some(due) = inv.due_on.as_deref() {
                                                            "Due {locale.fmt_date(due)}"
                                                        } else {
                                                            "Issued {locale.fmt_date(&inv.created_at)}"
                                                        }
                                                    }
                                                }
                                                span {
                                                    class: if inv.status == "paid" {
                                                        "portal-profile-badge is-status"
                                                    } else {
                                                        "portal-profile-badge is-folio"
                                                    },
                                                    "{format_status_label(&inv.status)}"
                                                }
                                            }
                                            if !inv.items.is_empty() {
                                                ul { class: "portal-line-items",
                                                    for item in inv.items.iter() {
                                                        li { key: "{item.id}",
                                                            span { "{item.description} × {item.quantity}" }
                                                            span { "{format_portal_money(item.unit_price_minor * (item.quantity as i64), &inv.currency)}" }
                                                        }
                                                    }
                                                }
                                            }
                                            div { class: "portal-invoice-totals",
                                                span { "Total: {format_portal_money(inv.total_minor, &inv.currency)}" }
                                                span { "Paid: {format_portal_money(inv.paid_minor, &inv.currency)}" }
                                                strong {
                                                    "Balance: {format_portal_money(inv.balance_minor, &inv.currency)}"
                                                    if let Some(hint) = pref_hint {
                                                        " ({hint})"
                                                    }
                                                }
                                            }
                                            if inv.balance_minor > 0 && matches!(inv.status.as_str(), "issued" | "partially_paid") {
                                                {
                                                    let selected = chosen_method();
                                                    let method = pay_method(&selected);
                                                    let inv_no_for_method = inv.invoice_no.clone();
                                                    rsx! {
                                                        div { class: "portal-invoice-methods",
                                                            span { class: "portal-invoice-methods-label", "Payment Method" }
                                                            {pay_method_grid(&format!("inv-{}", inv.id), &selected, ov.stripe_enabled, chosen_method)}
                                                        }
                                                        div { class: "portal-invoice-actions",
                                                            if method.online {
                                                                PrimaryButton {
                                                                    disabled: is_paying,
                                                                    onclick: move |_| {
                                                                        let id = inv_id.clone();
                                                                        if let Some(session) = auth.client() {
                                                                            paying_invoice.set(Some(id.clone()));
                                                                            notice.set(None);
                                                                            spawn(async move {
                                                                                match create_stripe_checkout(&session.access_token, &id).await {
                                                                                    Ok(res) => {
                                                                                        if let Some(win) = web_sys::window() {
                                                                                            let _ = win.location().set_href(&res.checkout_url);
                                                                                        }
                                                                                        paying_invoice.set(None);
                                                                                    }
                                                                                    Err(err) => {
                                                                                        notice.set(Some(err.message().to_owned()));
                                                                                        paying_invoice.set(None);
                                                                                    }
                                                                                }
                                                                            });
                                                                        }
                                                                    },
                                                                    if is_paying {
                                                                        "Opening Stripe Checkout…"
                                                                    } else {
                                                                        "{text.pay_online_stripe}"
                                                                    }
                                                                }
                                                            } else {
                                                                SecondaryButton {
                                                                    onclick: move |_| {
                                                                        proof_invoice_no.set(Some(inv_no_for_method.clone()));
                                                                        notice.set(Some(format!(
                                                                            "{} selected for invoice {}. Follow the steps under Payment Options, then upload your proof of payment.",
                                                                            pay_method(&chosen_method()).label,
                                                                            inv_no_for_method
                                                                        )));
                                                                        if let Some(win) = web_sys::window() {
                                                                            if let Some(doc) = win.document() {
                                                                                if let Some(el) = doc.get_element_by_id("portal-payment-options") {
                                                                                    el.scroll_into_view();
                                                                                }
                                                                            }
                                                                        }
                                                                    },
                                                                    Icon { svg: method.icon, size: 16 }
                                                                    "Pay with {method.label}"
                                                                }
                                                                Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                                                    Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                                                    span { "{text.message_consultant}" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Payment History & Receipts
                div { class: "card",
                    h2 { class: "card-title", "Payment History & Receipts" }
                    if ov.payments.is_empty() {
                        PortalEmptyState {
                            icon: icons::RECEIPT,
                            title: "No Payments Yet",
                            text: "No payments recorded yet. Once a payment is received, it will be listed here with an official receipt you can view and print.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientProposals {},
                                Icon { svg: icons::FILE_TEXT, size: 16 }
                                span { "View Proposals" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for pay in ov.payments.iter() {
                                {
                                    let pid = pay.id.clone();
                                    rsx! {
                                        li { key: "{pay.id}", class: "portal-profile-list-item",
                                            div { class: "portal-profile-head",
                                                div {
                                                    strong { "{pay.payment_no} · {format_portal_money(pay.amount_minor, &pay.currency)}" }
                                                    p { class: "portal-profile-meta",
                                                        "{format_status_label(&pay.method)}"
                                                        if let Some(inv_no) = pay.invoice_no.as_deref() {
                                                            " · Invoice {inv_no}"
                                                        }
                                                        if let Some(rec) = pay.received_at.as_deref() {
                                                            " · {locale.fmt_date(rec)}"
                                                        }
                                                    }
                                                }
                                                div { class: "portal-notif-actions",
                                                    span { class: "portal-profile-badge is-status", "{format_status_label(&pay.status)}" }
                                                    button {
                                                        class: "portal-mini-btn",
                                                        r#type: "button",
                                                        onclick: move |_| {
                                                            let id = pid.clone();
                                                            if let Some(session) = auth.client() {
                                                                spawn(async move {
                                                                    match fetch_payment_receipt(&session.access_token, &id).await {
                                                                        Ok(r) => active_receipt.set(Some(r)),
                                                                        Err(err) => notice.set(Some(err.message().to_owned())),
                                                                    }
                                                                });
                                                            }
                                                        },
                                                        "{text.view_receipt}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Printable Receipt Drawer / Card
                if let Some(rcpt) = active_receipt() {
                    div { class: "card portal-receipt-card",
                        div { class: "portal-profile-head",
                            div {
                                p { class: "portal-eyebrow", "Official Payment Receipt" }
                                h2 { class: "card-title", "{rcpt.payment_no}" }
                            }
                            div { class: "portal-notif-actions",
                                SecondaryButton {
                                    onclick: move |_| {
                                        if let Some(win) = web_sys::window() {
                                            let _ = win.print();
                                        }
                                    },
                                    "Print Receipt"
                                }
                                button {
                                    class: "portal-mini-btn",
                                    r#type: "button",
                                    onclick: move |_| active_receipt.set(None),
                                    "Close"
                                }
                            }
                        }
                        dl { class: "portal-profile-dl",
                            div { class: "portal-profile-row", dt { "Client" } dd { "{rcpt.client_name} ({rcpt.client_no})" } }
                            div { class: "portal-profile-row", dt { "Email" } dd { "{rcpt.client_email}" } }
                            if let Some(inv_no) = rcpt.invoice_no.as_deref() {
                                div { class: "portal-profile-row", dt { "Invoice" } dd { "{inv_no}" } }
                            }
                            div { class: "portal-profile-row", dt { "Amount" } dd { "{format_portal_money(rcpt.amount_minor, &rcpt.currency)}" } }
                            div { class: "portal-profile-row", dt { "Method" } dd { "{format_status_label(&rcpt.method)}" } }
                            div { class: "portal-profile-row", dt { "Status" } dd { "{format_status_label(&rcpt.status)}" } }
                            if let Some(ref_no) = rcpt.reference_no.as_deref() {
                                div { class: "portal-profile-row", dt { "Reference" } dd { "{ref_no}" } }
                            }
                            if let Some(rec) = rcpt.received_at.as_deref() {
                                div { class: "portal-profile-row", dt { "Received" } dd { "{locale.fmt_date(rec)}" } }
                            }
                            if let Some(branch) = rcpt.branch_name.as_deref() {
                                div { class: "portal-profile-row", dt { "Branch" } dd { "{branch}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// C.3 — Upload documents with a tap, see rejection reasons clearly, re-upload, and download.
#[component]
pub fn ClientDocuments() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut data = use_signal(|| None::<PortalDocumentsData>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut status_msg = use_signal(|| None::<String>);
    let mut selected_type_id = use_signal(String::new);
    let mut expires_on = use_signal(String::new);
    let mut replaces_id = use_signal(|| None::<String>);
    let mut uploading = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_documents(&session.access_token).await {
                Ok(d) => {
                    if selected_type_id().is_empty() {
                        if let Some(first) = d.document_types.first() {
                            selected_type_id.set(first.id.clone());
                        }
                    }
                    data.set(Some(d));
                    loading.set(false);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    });

    let on_file_selected = move |evt: Event<FormData>| {
        let files = evt.files();
        let Some(file) = files.into_iter().next() else {
            return;
        };
        let doc_type = selected_type_id();
        if doc_type.is_empty() {
            status_msg.set(Some("Please choose a document type first.".to_owned()));
            return;
        }
        let exp = expires_on().trim().to_owned();
        let rep = replaces_id();
        let Some(session) = auth.client() else {
            return;
        };
        uploading.set(true);
        status_msg.set(None);
        spawn(async move {
            let file_name = file.name();
            let mime_type = file.content_type();
            match file.read_bytes().await {
                Ok(bytes) => {
                    if bytes.len() > 10 * 1024 * 1024 {
                        status_msg.set(Some("File exceeds the 10 MB limit.".to_owned()));
                        uploading.set(false);
                        return;
                    }
                    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes.as_ref());
                    let payload = UploadDocumentPayload {
                        document_type_id: doc_type,
                        file_name,
                        mime_type,
                        content_base64: b64,
                        expires_on: if exp.is_empty() { None } else { Some(exp) },
                        replaces_document_id: rep,
                    };
                    match upload_document(&session.access_token, &payload).await {
                        Ok(saved) => {
                            status_msg.set(Some(format!(
                                "Uploaded {} for review.",
                                saved.file_name
                            )));
                            replaces_id.set(None);
                            expires_on.set(String::new());
                            uploading.set(false);
                            reload += 1;
                        }
                        Err(err) => {
                            status_msg.set(Some(err.message().to_owned()));
                            uploading.set(false);
                        }
                    }
                }
                Err(_) => {
                    status_msg.set(Some("Could not read the selected file.".to_owned()));
                    uploading.set(false);
                }
            }
        });
    };

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.documents}" }
                p { class: "page-sub", "{text.documents_sub}" }
            }

            if let Some(msg) = status_msg() {
                div { class: "card portal-banner",
                    p { "{msg}" }
                    button {
                        class: "portal-mini-btn",
                        r#type: "button",
                        onclick: move |_| status_msg.set(None),
                        "Dismiss"
                    }
                }
            }

            if loading() && data().is_none() {
                PortalSkeleton { kind: SkeletonKind::Upload, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button {
                        class: "portal-profile-retry",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        "{text.retry}"
                    }
                }
            } else if let Some(d) = data() {
                // One-tap Upload / Re-upload Card
                div { class: "card portal-upload-card",
                    div { class: "portal-section-head",
                        h2 { class: "card-title",
                            if replaces_id().is_some() {
                                "{text.reupload}"
                            } else {
                                "{text.upload_document}"
                            }
                        }
                        if replaces_id().is_some() {
                            button {
                                class: "portal-mini-btn",
                                r#type: "button",
                                onclick: move |_| replaces_id.set(None),
                                "Cancel re-upload"
                            }
                        }
                    }
                    div { class: "portal-upload-grid",
                        label { class: "portal-field",
                            span { "Document type" }
                            select {
                                value: "{selected_type_id}",
                                onchange: move |evt: Event<FormData>| selected_type_id.set(evt.value()),
                                for dt in d.document_types.iter() {
                                    option { key: "{dt.id}", value: "{dt.id}", "{dt.name}" }
                                }
                            }
                        }
                        label { class: "portal-field",
                            span { "Expiry date (optional)" }
                            input {
                                r#type: "date",
                                placeholder: "YYYY-MM-DD",
                                title: "Expiry date (optional), YYYY-MM-DD",
                                value: "{expires_on}",
                                oninput: move |evt: Event<FormData>| expires_on.set(evt.value()),
                            }
                        }
                        label { class: "portal-upload-drop",
                            Icon { svg: icons::UPLOAD, size: 20 }
                            span {
                                if uploading() {
                                    "Uploading…"
                                } else {
                                    "Tap to choose PDF, image, or Office file (max 10 MB)"
                                }
                            }
                            input {
                                class: "portal-file-input",
                                r#type: "file",
                                accept: ".pdf,.png,.jpg,.jpeg,.webp,.doc,.docx,.xls,.xlsx,.txt",
                                disabled: uploading(),
                                onchange: on_file_selected,
                            }
                        }
                    }
                }

                // Documents list
                div { class: "card",
                    h2 { class: "card-title", "Your Documents ({d.documents.len()})" }
                    if d.documents.is_empty() {
                        PortalEmptyState {
                            icon: icons::FILE_UP,
                            title: "No Documents Yet",
                            text: "No documents uploaded yet. Use the upload area above to send your first file, and its review status will appear here.",
                            compact: true,
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for doc in d.documents.iter() {
                                {
                                    let doc_id_reup = doc.id.clone();
                                    let doc_id_dl = doc.id.clone();
                                    let doc_name = doc.file_name.clone();
                                    let doc_type_id = doc.document_type_id.clone();
                                    let is_rejected = doc.review_status == "rejected";
                                    rsx! {
                                        li { key: "{doc.id}", class: "portal-profile-list-item",
                                            div { class: "portal-profile-head",
                                                div {
                                                    strong { "{doc.document_type_name}" }
                                                    p { class: "portal-profile-meta",
                                                        "{doc.file_name} · {format_bytes(doc.size_bytes)} · Uploaded {locale.fmt_date(&doc.created_at)}"
                                                        if let Some(exp) = doc.expires_on.as_deref() {
                                                            " · Expires {locale.fmt_date(exp)}"
                                                        }
                                                    }
                                                }
                                                div { class: "portal-notif-actions",
                                                    span {
                                                        class: match doc.review_status.as_str() {
                                                            "approved" => "portal-profile-badge is-status",
                                                            "rejected" => "portal-profile-badge is-danger",
                                                            _ => "portal-profile-badge is-folio",
                                                        },
                                                        "{format_status_label(&doc.review_status)}"
                                                    }
                                                    if is_rejected {
                                                        button {
                                                            class: "portal-mini-btn is-primary",
                                                            r#type: "button",
                                                            onclick: move |_| {
                                                                selected_type_id.set(doc_type_id.clone());
                                                                replaces_id.set(Some(doc_id_reup.clone()));
                                                                status_msg.set(Some("Select a replacement file in the upload box above.".to_owned()));
                                                            },
                                                            "{text.reupload}"
                                                        }
                                                    }
                                                    button {
                                                        class: "portal-mini-btn",
                                                        r#type: "button",
                                                        onclick: move |_| {
                                                            let id = doc_id_dl.clone();
                                                            let fname = doc_name.clone();
                                                            if let Some(session) = auth.client() {
                                                                spawn(async move {
                                                                    match download_document_bytes(&session.access_token, &id).await {
                                                                        Ok((bytes, mime)) => trigger_browser_download(&bytes, &fname, &mime),
                                                                        Err(err) => status_msg.set(Some(err.message().to_owned())),
                                                                    }
                                                                });
                                                            }
                                                        },
                                                        "{text.download}"
                                                    }
                                                }
                                            }
                                            if is_rejected {
                                                div { class: "portal-rejection-box",
                                                    strong { "{text.rejection_reason}: " }
                                                    span {
                                                        {doc.rejection_reason.as_deref().unwrap_or("Returned for correction. Please upload a clearer copy.")}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
