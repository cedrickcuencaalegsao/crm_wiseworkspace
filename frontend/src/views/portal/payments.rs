use dioxus::prelude::*;

use crate::components::buttons::PrimaryButton;
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{Notice, SelectField, TextField};
use crate::components::record_table::{Cell, RecordTable, TableRow};
use crate::state::{format_money, use_workspace, PORTAL_CLIENT_ID};

use super::locale::{format_portal_date, use_portal_locale};

#[component]
pub fn ClientPayments() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let mut invoice_id = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let ws = store.snapshot();
    let invoices: Vec<_> = ws
        .invoices
        .iter()
        .filter(|invoice| invoice.client_id == PORTAL_CLIENT_ID)
        .cloned()
        .collect();
    let payments: Vec<_> = ws
        .payments
        .iter()
        .filter(|payment| payment.client_id == PORTAL_CLIENT_ID)
        .cloned()
        .collect();
    let payable: Vec<(String, String)> = invoices
        .iter()
        .filter(|invoice| matches!(invoice.status.as_str(), "open" | "partial"))
        .map(|invoice| {
            (
                invoice.id.clone(),
                format!(
                    "{} · {}",
                    invoice.id,
                    format_money(invoice.total - invoice.paid, &invoice.currency)
                ),
            )
        })
        .collect();
    use_effect(move || {
        if !invoice_id.peek().is_empty() {
            return;
        }
        let ws = store.peek_clone();
        if let Some(invoice) = ws.invoices.iter().find(|invoice| {
            invoice.client_id == PORTAL_CLIENT_ID
                && matches!(invoice.status.as_str(), "open" | "partial")
        }) {
            invoice_id.set(invoice.id.clone());
        }
    });
    let invoice_rows: Vec<TableRow> = invoices
        .iter()
        .map(|invoice| TableRow {
            id: invoice.id.clone(),
            cells: vec![
                Cell::text(invoice.id.clone()),
                Cell::text(format_money(invoice.total, &invoice.currency)),
                Cell::text(format_money(invoice.paid, &invoice.currency)),
                Cell::badge(invoice.status.clone()),
                Cell::badge(invoice.stripe.clone()),
            ],
        })
        .collect();
    let payment_rows: Vec<TableRow> = payments
        .iter()
        .map(|payment| TableRow {
            id: payment.id.clone(),
            cells: vec![
                Cell::text(format_portal_date(&payment.at, lang)),
                Cell::text(format_money(payment.amount, &payment.currency)),
                Cell::badge(payment.kind.clone()),
                Cell::text(payment.note.clone()),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = invoice_rows
        .iter()
        .map(|row| row.cells.iter().map(|cell| cell.text.clone()).collect())
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: text.payments.to_owned(),
                subtitle: text.payments_sub.to_owned(),
                export_name: "portal-payments".to_owned(),
                export_headers: vec!["Invoice".into(), "Total".into(), "Paid".into(), "Status".into(), "Stripe".into()],
                export_rows,
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if !payable.is_empty() {
                div { class: "portal-form",
                    SelectField {
                        label: text.invoices.to_owned(),
                        value: invoice_id(),
                        options: payable.clone(),
                        on_input: move |value| invoice_id.set(value),
                    }
                }
                PrimaryButton {
                    onclick: move |_| {
                        match store.update(|ws| ws.stripe_checkout(&invoice_id(), true)) {
                            Ok(message) => {
                                tone.set("ok");
                                notice.set(message);
                            }
                            Err(err) => {
                                tone.set("error");
                                notice.set(err);
                            }
                        }
                    },
                    "{text.pay}"
                }
            }
            h3 { class: "card-title", "{text.invoices}" }
            RecordTable {
                columns: vec!["Invoice".into(), "Total".into(), "Paid".into(), "Status".into(), "Stripe".into()],
                rows: invoice_rows,
                on_open: move |id: String| invoice_id.set(id),
            }
            h3 { class: "card-title", "{text.payments}" }
            RecordTable {
                columns: vec!["When".into(), "Amount".into(), "Kind".into(), "Note".into()],
                rows: payment_rows,
                on_open: |_| {},
            }
        }
    }
}

#[component]
pub fn ClientDocuments() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| "passport".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let ws = store.snapshot();
    let documents: Vec<_> = ws
        .documents
        .iter()
        .filter(|document| document.client_id == PORTAL_CLIENT_ID)
        .cloned()
        .collect();
    let rows: Vec<TableRow> = documents
        .iter()
        .map(|document| {
            let expires = if document.expires.is_empty() {
                "—".to_owned()
            } else {
                format_portal_date(&document.expires, lang)
            };
            TableRow {
                id: document.id.clone(),
                cells: vec![
                    Cell::text(document.name.clone()),
                    Cell::text(document.kind.clone()),
                    Cell::text(expires),
                    Cell::badge(document.status.clone()),
                ],
            }
        })
        .collect();
    let export_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.cells.iter().map(|cell| cell.text.clone()).collect())
        .collect();
    let kinds = vec![
        ("passport".into(), "Passport".into()),
        ("permit".into(), "Permit".into()),
        ("test".into(), "Test".into()),
        ("other".into(), "Other".into()),
    ];

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: text.documents.to_owned(),
                subtitle: text.documents_sub.to_owned(),
                export_name: "portal-documents".to_owned(),
                export_headers: vec!["Name".into(), "Type".into(), "Expires".into(), "Status".into()],
                export_rows,
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "portal-form",
                TextField {
                    label: text.document_name.to_owned(),
                    value: name(),
                    on_input: move |value| name.set(value),
                }
                SelectField {
                    label: text.document_type.to_owned(),
                    value: kind(),
                    options: kinds,
                    on_input: move |value| kind.set(value),
                }
            }
            PrimaryButton {
                onclick: move |_| {
                    match store.update(|ws| ws.upload_document(&name(), &kind())) {
                        Ok(_) => {
                            name.set(String::new());
                            tone.set("ok");
                            notice.set("Document uploaded.".to_owned());
                        }
                        Err(err) => {
                            tone.set("error");
                            notice.set(err);
                        }
                    }
                },
                "{text.upload}"
            }
            RecordTable {
                columns: vec!["Name".into(), "Type".into(), "Expires".into(), "Status".into()],
                rows,
                on_open: |_| {},
            }
        }
    }
}
