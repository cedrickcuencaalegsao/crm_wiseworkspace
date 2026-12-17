use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{Notice, SelectField, TextField};
use crate::components::record_table::{Cell, RecordTable, TableRow};
use crate::finance_api::{InvoiceRecord, PaymentRecord};
use crate::hooks::use_auth::use_auth;
use crate::state::{
    contract_label, format_money, parse_money, use_workspace, CONTRACT_KINDS, CURRENCIES,
};

#[component]
pub fn FinanceClients() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut query = use_signal(String::new);
    let needle = query().to_ascii_lowercase();
    let clients: Vec<_> = ws
        .clients
        .iter()
        .filter(|c| {
            needle.is_empty()
                || c.name.to_ascii_lowercase().contains(&needle)
                || c.email.to_ascii_lowercase().contains(&needle)
                || c.id.to_ascii_lowercase().contains(&needle)
        })
        .cloned()
        .collect();
    let rows: Vec<TableRow> = clients
        .iter()
        .map(|c| TableRow {
            id: c.id.clone(),
            cells: vec![
                Cell::text(c.name.clone()),
                Cell::text(c.email.clone()),
                Cell::badge(if c.endorsed_finance {
                    "endorsed".to_owned()
                } else {
                    c.stage.clone()
                }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Client lookup" }
                p { class: "page-sub", "Find a client before recording a payment or contract." }
            }
            TextField { label: "Name, email, or id".to_owned(), value: query(), on_input: move |v| query.set(v) }
            RecordTable {
                columns: vec!["Client".into(), "Email".into(), "Status".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn FinancePayments() -> Element {
    let auth = use_auth();
    let mut invoices = use_signal(Vec::<InvoiceRecord>::new);
    let mut payments = use_signal(Vec::<PaymentRecord>::new);
    let mut invoice_id = use_signal(String::new);
    let mut amount = use_signal(|| "1000".to_owned());
    let mut note = use_signal(|| "Bank transfer".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut loading = use_signal(|| true);
    let mut saving = use_signal(|| false);
    let mut revision = use_signal(|| 0u32);

    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let _ = revision();
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            loading.set(true);
            match crate::finance_api::list_invoices(&token).await {
                Ok(rows) => {
                    let current = invoice_id.peek().clone();
                    if !payable(&rows).iter().any(|row| row.id == current) {
                        if let Some(first) = payable(&rows).first() {
                            invoice_id.set(first.id.clone());
                        }
                    }
                    invoices.set(rows);
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            match crate::finance_api::list_payments(&token).await {
                Ok(rows) => payments.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });

    let options: Vec<(String, String)> = payable(&invoices())
        .iter()
        .map(|invoice| {
            (
                invoice.id.clone(),
                format!(
                    "{} · {} · due {}",
                    invoice.client_name,
                    invoice.invoice_no,
                    format_money(invoice.outstanding_minor, &invoice.currency)
                ),
            )
        })
        .collect();
    let rows: Vec<TableRow> = payments()
        .iter()
        .map(|payment| TableRow {
            id: payment.id.clone(),
            cells: vec![
                Cell::text(payment.client_name.clone()),
                Cell::text(format_money(payment.amount_minor, &payment.currency)),
                Cell::badge(payment.kind.clone()),
                Cell::text(payment.at.clone()),
                Cell::text(payment.note.clone()),
            ],
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Payments".to_owned(),
                subtitle: "Only confirmed proposals can take a payment.".to_owned(),
                export_name: "payments".to_owned(),
                export_headers: vec!["Client".into(), "Amount".into(), "Kind".into(), "Date".into(), "Note".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if loading() && invoices().is_empty() {
                p { class: "page-sub", "Loading payments." }
            } else if options.is_empty() {
                p { class: "page-sub", "No confirmed proposals have an invoice yet." }
            } else {
                div { class: "card",
                    div { class: "portal-form",
                        SelectField { label: "Invoice".to_owned(), value: invoice_id(), options, on_input: move |v| invoice_id.set(v) }
                        TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                        TextField { label: "Note".to_owned(), value: note(), on_input: move |v| note.set(v) }
                    }
                    PrimaryButton {
                        disabled: saving(),
                        onclick: move |_| {
                            let Some(value) = parse_money(&amount()) else {
                                tone.set("error");
                                notice.set("Enter an amount.".to_owned());
                                return;
                            };
                            let Some(token) = auth.session().map(|session| session.access_token) else {
                                tone.set("error");
                                notice.set("Sign in to continue.".to_owned());
                                return;
                            };
                            let reference = note().trim().to_owned();
                            let body = serde_json::json!({
                                "invoice_id": invoice_id(),
                                "amount_minor": value,
                                "method": "bank_transfer",
                                "reference_no": if reference.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(reference) },
                            });
                            saving.set(true);
                            spawn(async move {
                                match crate::finance_api::record_payment(&token, body).await {
                                    Ok(()) => {
                                        tone.set("ok");
                                        notice.set("Payment recorded.".to_owned());
                                        let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                    }
                                    Err(err) => {
                                        tone.set("error");
                                        notice.set(err.message);
                                    }
                                }
                                saving.set(false);
                            });
                        },
                        "Record payment"
                    }
                }
            }
            if !(loading() && payments().is_empty()) {
                RecordTable {
                    columns: vec!["Client".into(), "Amount".into(), "Kind".into(), "Date".into(), "Note".into()],
                    rows,
                    empty: "No payments yet.".to_owned(),
                    on_open: move |_| {},
                }
            }
        }
    }
}

#[component]
pub fn FinanceContracts() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut kind = use_signal(|| "all".to_owned());
    let mut notice = use_signal(String::new);
    let options: Vec<(String, String)> = std::iter::once(("all".into(), "All types".into()))
        .chain(
            CONTRACT_KINDS
                .iter()
                .map(|(code, label)| (code.to_string(), label.to_string())),
        )
        .collect();
    let rows: Vec<TableRow> = ws
        .contracts
        .iter()
        .filter(|c| kind() == "all" || c.kind == kind())
        .map(|c| TableRow {
            id: c.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&c.client_id)),
                Cell::text(contract_label(&c.kind)),
                Cell::text(format_money(c.amount, &c.currency)),
                Cell::text(c.expires.clone()),
                Cell::badge(c.status.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Contracts" }
                p { class: "page-sub", "Initial consultation, MOA education, MOA generic, and retainer." }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            SelectField { label: "Type".to_owned(), value: kind(), options, on_input: move |v| kind.set(v) }
            RecordTable {
                columns: vec!["Client".into(), "Type".into(), "Amount".into(), "Expires".into(), "Status".into()],
                rows,
                on_open: move |id: String| {
                    store.update(move |ws| {
                        if let Some(row) = ws.contracts.iter_mut().find(|c| c.id == id) {
                            row.status = if row.status == "active" { "expiring".into() } else { "active".into() };
                            row.renewal_alert = row.status == "expiring";
                        }
                        ws.audit("changed", &format!("contract {id}"));
                    });
                    notice.set("Contract status toggled.".to_owned());
                },
            }
        }
    }
}

#[component]
pub fn FinanceInvoices() -> Element {
    let auth = use_auth();
    let mut invoices = use_signal(Vec::<InvoiceRecord>::new);
    let mut payments = use_signal(Vec::<PaymentRecord>::new);
    let mut invoice_id = use_signal(String::new);
    let mut amount = use_signal(|| "500".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut loading = use_signal(|| true);
    let mut saving = use_signal(|| false);
    let mut revision = use_signal(|| 0u32);

    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let _ = revision();
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            loading.set(true);
            match crate::finance_api::list_invoices(&token).await {
                Ok(rows) => {
                    let current = invoice_id.peek().clone();
                    if !rows.iter().any(|row| row.id == current) {
                        if let Some(first) = rows.first() {
                            invoice_id.set(first.id.clone());
                        }
                    }
                    invoices.set(rows);
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            match crate::finance_api::list_payments(&token).await {
                Ok(rows) => payments.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });

    let options: Vec<(String, String)> = invoices()
        .iter()
        .map(|invoice| {
            (
                invoice.id.clone(),
                format!(
                    "{} · {} {}",
                    invoice.client_name,
                    invoice.currency,
                    invoice_badge(&invoice.status)
                ),
            )
        })
        .collect();
    let rows: Vec<TableRow> = invoices()
        .iter()
        .map(|invoice| TableRow {
            id: invoice.id.clone(),
            cells: vec![
                Cell::text(invoice.client_name.clone()),
                Cell::text(invoice.currency.clone()),
                Cell::text(format_money(invoice.total_minor, &invoice.currency)),
                Cell::text(format_money(invoice.paid_minor, &invoice.currency)),
                Cell::badge(invoice_badge(&invoice.status)),
                Cell::text(if invoice.stripe == "none" {
                    "—".into()
                } else {
                    invoice.stripe.clone()
                }),
            ],
        })
        .collect();
    let currencies = CURRENCIES.join(", ");

    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Invoices" }
                p { class: "page-sub", "Partial payments, refunds, reminders, and a simulated Stripe checkout. Currencies: {currencies}." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if loading() && invoices().is_empty() {
                p { class: "page-sub", "Loading invoices." }
            } else if options.is_empty() {
                p { class: "page-sub", "No invoices yet." }
            } else {
                div { class: "card",
                    div { class: "portal-form",
                        SelectField { label: "Invoice".to_owned(), value: invoice_id(), options, on_input: move |v| invoice_id.set(v) }
                        TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                    }
                    div { class: "portal-inline",
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(value) = parse_money(&amount()) else { tone.set("error"); notice.set("Enter an amount.".into()); return; };
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "invoice_id": invoice_id(),
                                    "amount_minor": value,
                                    "method": "other",
                                    "reference_no": "Partial payment",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::record_payment(&token, body).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Partial payment recorded.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Partial payment"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(value) = parse_money(&amount()) else { tone.set("error"); notice.set("Enter an amount.".into()); return; };
                                let selected = invoice_id();
                                let Some(payment) = payments().iter().find(|payment| {
                                    payment.kind == "payment"
                                        && payment.invoice_id.as_deref() == Some(selected.as_str())
                                        && matches!(payment.status.as_str(), "succeeded" | "partially_refunded")
                                }).cloned() else {
                                    tone.set("error");
                                    notice.set("This invoice has no payment to refund.".into());
                                    return;
                                };
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "amount_minor": value,
                                    "reason": "Refund",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::refund_payment(&token, &payment.payment_id, body).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Refund recorded.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Refund"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let id = invoice_id();
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::remind_invoice(&token, &id).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Reminder sent.".into());
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Send reminder"
                        }
                        PrimaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let selected = invoice_id();
                                let Some(invoice) = invoices().iter().find(|invoice| invoice.id == selected).cloned() else {
                                    tone.set("error");
                                    notice.set("Invoice not found.".into());
                                    return;
                                };
                                if invoice.outstanding_minor <= 0 {
                                    tone.set("ok");
                                    notice.set("This invoice is already paid.".into());
                                    return;
                                }
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "invoice_id": invoice.id,
                                    "amount_minor": invoice.outstanding_minor,
                                    "method": "stripe",
                                    "status": "succeeded",
                                    "reference_no": "Stripe checkout",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::record_payment(&token, body).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Stripe marked this invoice paid. No card was charged.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Stripe success"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let selected = invoice_id();
                                let Some(invoice) = invoices().iter().find(|invoice| invoice.id == selected).cloned() else {
                                    tone.set("error");
                                    notice.set("Invoice not found.".into());
                                    return;
                                };
                                if invoice.outstanding_minor <= 0 {
                                    tone.set("warn");
                                    notice.set("Stripe marked this invoice failed. No card was charged.".into());
                                    return;
                                }
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "invoice_id": invoice.id,
                                    "amount_minor": invoice.outstanding_minor,
                                    "method": "stripe",
                                    "status": "failed",
                                    "reference_no": "Stripe failed",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::record_payment(&token, body).await {
                                        Ok(()) => {
                                            tone.set("warn");
                                            notice.set("Stripe marked this invoice failed. No card was charged.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Stripe failed"
                        }
                    }
                    p { class: "page-sub", "Stripe here is a local stand-in. No card number is collected or charged." }
                }
            }
            if !(loading() && invoices().is_empty()) {
                RecordTable {
                    columns: vec!["Client".into(), "Currency".into(), "Total".into(), "Paid".into(), "Status".into(), "Stripe".into()],
                    rows,
                    empty: "No invoices yet.".to_owned(),
                    on_open: move |id: String| invoice_id.set(id),
                }
            }
        }
    }
}

fn payable(invoices: &[InvoiceRecord]) -> Vec<InvoiceRecord> {
    invoices
        .iter()
        .filter(|invoice| {
            invoice.outstanding_minor > 0
                && matches!(invoice.status.as_str(), "issued" | "partially_paid")
        })
        .cloned()
        .collect()
}

fn invoice_badge(status: &str) -> String {
    match status {
        "issued" => "open".to_owned(),
        "partially_paid" => "partial".to_owned(),
        "void" => "refunded".to_owned(),
        other => other.to_owned(),
    }
}

#[component]
pub fn FinanceRenewals() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .contracts
        .iter()
        .filter(|c| c.renewal_alert || c.expires.as_str() <= "2026-12-31")
        .map(|c| TableRow {
            id: c.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&c.client_id)),
                Cell::text(contract_label(&c.kind)),
                Cell::text(c.expires.clone()),
                Cell::badge(if c.renewal_alert {
                    "expiring".to_owned()
                } else {
                    c.status.clone()
                }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Renewals" }
                p { class: "page-sub", "Contracts that expire this year, or that were flagged for renewal." }
            }
            RecordTable {
                columns: vec!["Client".into(), "Type".into(), "Expires".into(), "Alert".into()],
                rows,
                empty: "No renewals due.".to_owned(),
                on_open: move |id: String| {
                    store.update(move |ws| {
                        if let Some(row) = ws.contracts.iter_mut().find(|c| c.id == id) {
                            row.expires = "2027-12-14".into();
                            row.renewal_alert = false;
                            row.status = "active".into();
                        }
                        ws.audit("changed", &format!("renewed {id}"));
                    });
                },
            }
        }
    }
}

#[component]
pub fn FinanceReports() -> Element {
    let ws = use_workspace().snapshot();
    let mut totals: Vec<(String, i64)> = CURRENCIES.iter().map(|c| (c.to_string(), 0)).collect();
    for payment in &ws.payments {
        if payment.kind == "refund" {
            continue;
        }
        if let Some(row) = totals.iter_mut().find(|t| t.0 == payment.currency) {
            row.1 += payment.amount;
        }
    }
    let rows: Vec<TableRow> = totals
        .iter()
        .map(|(currency, amount)| TableRow {
            id: currency.clone(),
            cells: vec![
                Cell::text(currency.clone()),
                Cell::text(format_money(*amount, currency)),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Revenue".to_owned(),
                subtitle: "Collected payments by currency. Amounts stay in the currency they were recorded in.".to_owned(),
                export_name: "revenue".to_owned(),
                export_headers: vec!["Currency".into(), "Collected".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            RecordTable {
                columns: vec!["Currency".into(), "Collected".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}
