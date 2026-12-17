use dioxus::prelude::*;

use crate::components::buttons::PrimaryButton;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{
    format_money, use_workspace, Invoice, PORTAL_CLIENT_ID, PORTAL_EXPIRY_CUTOFF, TODAY,
};

use super::locale::{format_portal_date, use_portal_locale};

/// Public front door. The logo and Owly come from `PublicLayout`.
#[component]
pub fn Landing() -> Element {
    let nav = navigator();

    rsx! {
        h1 { "Wise Workspace" }
        p { class: "auth-subtitle",
            "WISE Immigration and Study Services."
            br {}
            "Think Visa. Think Wise."
        }
        PrimaryButton {
            class: "auth-action",
            onclick: move |_| {
                nav.push(Route::ClientAuth {});
            },
            "Sign in"
        }
    }
}

fn balance_due(invoices: &[Invoice]) -> String {
    let mut rows: Vec<(String, i64)> = Vec::new();
    for invoice in invoices {
        let due = invoice.total - invoice.paid;
        if due <= 0 {
            continue;
        }
        if let Some(row) = rows.iter_mut().find(|row| row.0 == invoice.currency) {
            row.1 += due;
        } else {
            rows.push((invoice.currency.clone(), due));
        }
    }
    if rows.is_empty() {
        let currency = invoices
            .first()
            .map(|invoice| invoice.currency.as_str())
            .unwrap_or("PHP");
        return format_money(0, currency);
    }
    rows.into_iter()
        .map(|(currency, amount)| format_money(amount, &currency))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Signed-in client home.
#[component]
pub fn ClientHome() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let ws = store.snapshot();
    let Some(client) = ws.portal_client().cloned() else {
        return rsx! {
            p { class: "page-sub", "{text.missing_client}" }
        };
    };
    let open = ws
        .proposals
        .iter()
        .filter(|proposal| {
            proposal.client_id == PORTAL_CLIENT_ID
                && !proposal.confirmed
                && proposal.status != "rejected"
        })
        .count();
    let invoices: Vec<_> = ws
        .invoices
        .iter()
        .filter(|invoice| invoice.client_id == PORTAL_CLIENT_ID)
        .cloned()
        .collect();
    let expiring = ws
        .documents
        .iter()
        .filter(|document| {
            document.client_id == PORTAL_CLIENT_ID
                && !document.expires.is_empty()
                && document.expires.as_str() <= PORTAL_EXPIRY_CUTOFF
        })
        .count();
    let next = ws
        .calendar
        .iter()
        .filter(|item| item.client_id == PORTAL_CLIENT_ID && item.date.as_str() >= TODAY)
        .min_by(|a, b| a.date.cmp(&b.date).then_with(|| a.start.cmp(&b.start)));
    let next_label = next
        .map(|item| {
            format!(
                "{} {} · {}",
                format_portal_date(&item.date, lang),
                item.start,
                item.title
            )
        })
        .unwrap_or_else(|| text.none_scheduled.to_owned());
    let officer = ws.staff_name(&client.case_officer);
    let due = balance_due(&invoices);
    let links = vec![
        (text.updates, Route::ClientUpdates {}),
        (text.proposals, Route::ClientProposals {}),
        (text.contracts, Route::ClientContracts {}),
        (text.payments, Route::ClientPayments {}),
        (text.documents, Route::ClientDocuments {}),
        (text.messages, Route::ClientMessages {}),
        (text.reminders, Route::ClientReminders {}),
    ];

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{client.name}" }
                p { class: "page-sub", "{text.dash_sub}" }
                p { class: "page-sub", "{text.stage}: {client.stage} · {text.officer}: {officer}" }
            }
            div { class: "portal-stats",
                section { class: "card",
                    p { class: "card-desc", "{text.open_proposals}" }
                    h3 { class: "card-title", "{open}" }
                }
                section { class: "card",
                    p { class: "card-desc", "{text.balance_due}" }
                    h3 { class: "card-title", "{due}" }
                }
                section { class: "card",
                    p { class: "card-desc", "{text.expiring_documents}" }
                    h3 { class: "card-title", "{expiring}" }
                }
                section { class: "card",
                    p { class: "card-desc", "{text.next_appointment}" }
                    h3 { class: "card-title", "{next_label}" }
                }
            }
            div { class: "portal-inline",
                for (label , route) in links {
                    Link {
                        key: "{label}",
                        class: "card-link",
                        to: route.clone(),
                        "{label}"
                    }
                }
            }
        }
    }
}

#[component]
pub fn ClientUpdates() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let mut filter = use_signal(|| "all".to_owned());
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .notifications
        .iter()
        .filter(|note| note.client_id.as_deref() == Some(PORTAL_CLIENT_ID))
        .filter(|note| filter() == "all" || !note.read)
        .map(|note| TableRow {
            id: note.id.clone(),
            cells: vec![
                Cell::text(note.title.clone()),
                Cell::text(note.body.clone()),
                Cell::text(format_portal_date(&note.at, lang)),
                Cell::badge(if note.read { "read" } else { "new" }),
            ],
        })
        .collect();
    let current = if filter() == "unread" {
        text.unread
    } else {
        text.all
    };
    let all = text.all;
    let unread = text.unread;

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.updates}" }
                p { class: "page-sub", "{text.updates_sub}" }
            }
            FilterBar {
                options: vec![all.to_owned(), unread.to_owned()],
                current: current.to_owned(),
                on_pick: move |value| {
                    if value == unread {
                        filter.set("unread".to_owned());
                    } else {
                        filter.set("all".to_owned());
                    }
                },
            }
            RecordTable {
                columns: vec!["Title".into(), "Detail".into(), "When".into(), "State".into()],
                rows,
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            if let Some(note) = ws
                                .notifications
                                .iter_mut()
                                .find(|note| note.id == id)
                            {
                                note.read = true;
                            }
                        });
                },
            }
        }
    }
}
