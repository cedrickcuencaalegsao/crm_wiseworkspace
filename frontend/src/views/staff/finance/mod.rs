use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{Notice, SelectField, TextField};
use crate::components::record_table::{Cell, RecordTable, TableRow};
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
    let store = use_workspace();
    let ws = store.snapshot();
    let confirmed: Vec<String> = ws
        .proposals
        .iter()
        .filter(|p| p.confirmed)
        .map(|p| p.id.clone())
        .collect();
    let invoices: Vec<_> = ws
        .invoices
        .iter()
        .filter(|i| confirmed.iter().any(|id| id == &i.proposal_id))
        .cloned()
        .collect();
    let mut invoice_id = use_signal(|| invoices.first().map(|i| i.id.clone()).unwrap_or_default());
    let mut amount = use_signal(|| "1000".to_owned());
    let mut note = use_signal(|| "Bank transfer".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let options: Vec<(String, String)> = invoices
        .iter()
        .map(|i| {
            (
                i.id.clone(),
                format!(
                    "{} · {} · due {}",
                    ws.client_name(&i.client_id),
                    i.id,
                    format_money(i.total - i.paid, &i.currency)
                ),
            )
        })
        .collect();
    let rows: Vec<TableRow> = ws
        .payments
        .iter()
        .filter(|p| {
            ws.invoices
                .iter()
                .find(|i| i.id == p.invoice_id)
                .map(|i| confirmed.iter().any(|id| id == &i.proposal_id))
                .unwrap_or(false)
        })
        .map(|p| TableRow {
            id: p.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&p.client_id)),
                Cell::text(format_money(p.amount, &p.currency)),
                Cell::badge(p.kind.clone()),
                Cell::text(p.at.clone()),
                Cell::text(p.note.clone()),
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
            if options.is_empty() {
                p { class: "page-sub", "No confirmed proposals have an invoice yet." }
            } else {
                div { class: "card",
                    div { class: "portal-form",
                        SelectField { label: "Invoice".to_owned(), value: invoice_id(), options, on_input: move |v| invoice_id.set(v) }
                        TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                        TextField { label: "Note".to_owned(), value: note(), on_input: move |v| note.set(v) }
                    }
                    PrimaryButton {
                        onclick: move |_| {
                            let Some(value) = parse_money(&amount()) else {
                                tone.set("error");
                                notice.set("Enter an amount.".to_owned());
                                return;
                            };
                            match store.update(|ws| ws.record_payment(&invoice_id(), value, &note())) {
                                Ok(()) => { tone.set("ok"); notice.set("Payment recorded.".to_owned()); }
                                Err(err) => { tone.set("error"); notice.set(err); }
                            }
                        },
                        "Record payment"
                    }
                }
            }
            RecordTable {
                columns: vec!["Client".into(), "Amount".into(), "Kind".into(), "Date".into(), "Note".into()],
                rows,
                on_open: move |_| {},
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
    let store = use_workspace();
    let ws = store.snapshot();
    let mut invoice_id = use_signal(|| {
        ws.invoices
            .first()
            .map(|i| i.id.clone())
            .unwrap_or_default()
    });
    let mut amount = use_signal(|| "500".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let options: Vec<(String, String)> = ws
        .invoices
        .iter()
        .map(|i| {
            (
                i.id.clone(),
                format!(
                    "{} · {} {}",
                    ws.client_name(&i.client_id),
                    i.currency,
                    i.status
                ),
            )
        })
        .collect();
    let rows: Vec<TableRow> = ws
        .invoices
        .iter()
        .map(|i| TableRow {
            id: i.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&i.client_id)),
                Cell::text(i.currency.clone()),
                Cell::text(format_money(i.total, &i.currency)),
                Cell::text(format_money(i.paid, &i.currency)),
                Cell::badge(i.status.clone()),
                Cell::text(if i.stripe == "none" {
                    "—".into()
                } else {
                    i.stripe.clone()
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
            div { class: "card",
                div { class: "portal-form",
                    SelectField { label: "Invoice".to_owned(), value: invoice_id(), options, on_input: move |v| invoice_id.set(v) }
                    TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                }
                div { class: "portal-inline",
                    SecondaryButton {
                        onclick: move |_| {
                            let Some(value) = parse_money(&amount()) else { tone.set("error"); notice.set("Enter an amount.".into()); return; };
                            match store.update(|ws| ws.record_payment(&invoice_id(), value, "Partial payment")) {
                                Ok(()) => { tone.set("ok"); notice.set("Partial payment recorded.".into()); }
                                Err(err) => { tone.set("error"); notice.set(err); }
                            }
                        },
                        "Partial payment"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let Some(value) = parse_money(&amount()) else { tone.set("error"); notice.set("Enter an amount.".into()); return; };
                            match store.update(|ws| ws.refund_payment(&invoice_id(), value, "Refund")) {
                                Ok(()) => { tone.set("ok"); notice.set("Refund recorded.".into()); }
                                Err(err) => { tone.set("error"); notice.set(err); }
                            }
                        },
                        "Refund"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let id = invoice_id();
                            store.update(move |ws| {
                                if let Some(row) = ws.invoices.iter_mut().find(|i| i.id == id) {
                                    row.reminder = format!("Reminder sent {}", crate::state::TODAY);
                                }
                                ws.notify("Payment reminder", &format!("Reminder sent for {id}"));
                                ws.audit("changed", &format!("reminder {id}"));
                            });
                            tone.set("ok");
                            notice.set("Reminder sent.".into());
                        },
                        "Send reminder"
                    }
                    PrimaryButton {
                        onclick: move |_| {
                            match store.update(|ws| ws.stripe_checkout(&invoice_id(), true)) {
                                Ok(msg) => { tone.set("ok"); notice.set(msg); }
                                Err(err) => { tone.set("error"); notice.set(err); }
                            }
                        },
                        "Stripe success"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            match store.update(|ws| ws.stripe_checkout(&invoice_id(), false)) {
                                Ok(msg) => { tone.set("warn"); notice.set(msg); }
                                Err(err) => { tone.set("error"); notice.set(err); }
                            }
                        },
                        "Stripe failed"
                    }
                }
                p { class: "page-sub", "Stripe here is a local stand-in. No card number is collected or charged." }
            }
            RecordTable {
                columns: vec!["Client".into(), "Currency".into(), "Total".into(), "Paid".into(), "Status".into(), "Stripe".into()],
                rows,
                on_open: move |id: String| invoice_id.set(id),
            }
        }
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
