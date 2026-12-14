use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, TextField};
use crate::components::record_table::{Cell, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{contract_label, format_money, use_workspace, PORTAL_CLIENT_ID};

use super::locale::{format_portal_date, use_portal_locale};

#[component]
pub fn ClientProposals() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let nav = navigator();
    let store = use_workspace();
    let ws = store.snapshot();
    let proposals: Vec<_> = ws
        .proposals
        .iter()
        .filter(|proposal| proposal.client_id == PORTAL_CLIENT_ID)
        .cloned()
        .collect();
    let rows: Vec<TableRow> = proposals
        .iter()
        .map(|proposal| TableRow {
            id: proposal.id.clone(),
            cells: vec![
                Cell::text(proposal.title.clone()),
                Cell::text(format_money(proposal.price, &proposal.currency)),
                Cell::badge(proposal.status.clone()),
                Cell::badge(if proposal.confirmed {
                    "confirmed"
                } else {
                    "open"
                }),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.cells.iter().map(|cell| cell.text.clone()).collect())
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: text.proposals.to_owned(),
                subtitle: text.proposals_sub.to_owned(),
                export_name: "portal-proposals".to_owned(),
                export_headers: vec!["Title".into(), "Price".into(), "Status".into(), "Confirmed".into()],
                export_rows,
            }
            RecordTable {
                columns: vec!["Title".into(), "Price".into(), "Status".into(), "Confirmed".into()],
                rows,
                on_open: move |id: String| {
                    nav.push(Route::ClientProposal { id });
                },
            }
        }
    }
}

#[component]
pub fn ClientProposal(id: String) -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let nav = navigator();
    let record_id = id.clone();
    let mut note = use_signal(String::new);
    let mut signature = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let ws = store.snapshot();
    let Some(proposal) = ws
        .proposals
        .iter()
        .find(|proposal| proposal.id == record_id && proposal.client_id == PORTAL_CLIENT_ID)
        .cloned()
    else {
        return rsx! { p { class: "page-sub", "{text.not_found}" } };
    };
    let can_confirm = matches!(proposal.status.as_str(), "sent" | "viewed");
    let price = format_money(proposal.price, &proposal.currency);

    rsx! {
        section { class: "portal-stack",
            button {
                class: "card-link",
                r#type: "button",
                onclick: move |_| {
                    nav.push(Route::ClientProposals {});
                },
                "{text.back_proposals}"
            }
            header { class: "page-header",
                h1 { class: "page-title", "{proposal.title}" }
                p { class: "page-sub", "{price} · {proposal.status}" }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if !proposal.signature.is_empty() {
                p { class: "page-sub", "{text.signed}: {proposal.signature}" }
            }
            section { class: "card",
                h3 { class: "card-title", "{text.items}" }
                ul {
                    for item in proposal.items.iter() {
                        li { key: "{item.name}",
                            "{item.name} · {format_money(item.amount, &proposal.currency)}"
                        }
                    }
                }
            }
            section { class: "card",
                h3 { class: "card-title", "{text.versions}" }
                ul {
                    for version in proposal.versions.iter() {
                        li { key: "{version.version}",
                            "v{version.version} · {format_portal_date(&version.at, lang)} · {version.note}"
                        }
                    }
                }
            }
            section { class: "card",
                h3 { class: "card-title", "{text.comments}" }
                ul {
                    for comment in proposal.comments.iter() {
                        li { key: "{comment.id}",
                            "{format_portal_date(&comment.at, lang)} · {comment.author}: {comment.body}"
                        }
                    }
                }
                AreaField {
                    label: text.note.to_owned(),
                    value: note(),
                    on_input: move |value| note.set(value),
                }
                SecondaryButton {
                    onclick: {
                        let id = record_id.clone();
                        move |_| {
                            match store.update(|ws| ws.request_revision(&id, &note())) {
                                Ok(()) => {
                                    note.set(String::new());
                                    tone.set("ok");
                                    notice.set("Revision requested.".to_owned());
                                }
                                Err(err) => {
                                    tone.set("error");
                                    notice.set(err);
                                }
                            }
                        }
                    },
                    "{text.request_revision}"
                }
            }
            section { class: "card",
                h3 { class: "card-title", "{text.signed}" }
                TextField {
                    label: text.signature.to_owned(),
                    value: signature(),
                    on_input: move |value| signature.set(value),
                }
                div { class: "portal-inline",
                    if can_confirm {
                        PrimaryButton {
                            onclick: {
                                let id = record_id.clone();
                                move |_| {
                                    match store.update(|ws| ws.mark_proposal(&id, "confirmed")) {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Proposal confirmed.".to_owned());
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err);
                                        }
                                    }
                                }
                            },
                            "{text.confirm}"
                        }
                    }
                    PrimaryButton {
                        onclick: {
                            let id = record_id.clone();
                            move |_| {
                                match store.update(|ws| ws.client_decide(&id, true, &signature())) {
                                    Ok(()) => {
                                        signature.set(String::new());
                                        tone.set("ok");
                                        notice.set("Proposal accepted.".to_owned());
                                    }
                                    Err(err) => {
                                        tone.set("error");
                                        notice.set(err);
                                    }
                                }
                            }
                        },
                        "{text.accept}"
                    }
                    SecondaryButton {
                        onclick: {
                            let id = record_id.clone();
                            move |_| {
                                match store.update(|ws| ws.client_decide(&id, false, &signature())) {
                                    Ok(()) => {
                                        signature.set(String::new());
                                        tone.set("ok");
                                        notice.set("Proposal rejected.".to_owned());
                                    }
                                    Err(err) => {
                                        tone.set("error");
                                        notice.set(err);
                                    }
                                }
                            }
                        },
                        "{text.reject}"
                    }
                }
            }
        }
    }
}

#[component]
pub fn ClientContracts() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let nav = navigator();
    let store = use_workspace();
    let ws = store.snapshot();
    let contracts: Vec<_> = ws
        .contracts
        .iter()
        .filter(|contract| contract.client_id == PORTAL_CLIENT_ID)
        .cloned()
        .collect();
    let rows: Vec<TableRow> = contracts
        .iter()
        .map(|contract| TableRow {
            id: contract.id.clone(),
            cells: vec![
                Cell::text(contract.title.clone()),
                Cell::text(contract_label(&contract.kind).to_owned()),
                Cell::text(format_money(contract.amount, &contract.currency)),
                Cell::text(format_portal_date(&contract.expires, lang)),
                Cell::badge(if contract.confirmed {
                    "confirmed"
                } else {
                    contract.status.as_str()
                }),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.cells.iter().map(|cell| cell.text.clone()).collect())
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: text.contracts.to_owned(),
                subtitle: text.contracts_sub.to_owned(),
                export_name: "portal-contracts".to_owned(),
                export_headers: vec!["Title".into(), "Kind".into(), "Amount".into(), "Expires".into(), "Status".into()],
                export_rows,
            }
            RecordTable {
                columns: vec!["Title".into(), "Kind".into(), "Amount".into(), "Expires".into(), "Status".into()],
                rows,
                on_open: move |id: String| {
                    nav.push(Route::ClientContract { id });
                },
            }
        }
    }
}

#[component]
pub fn ClientContract(id: String) -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let nav = navigator();
    let record_id = id.clone();
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let ws = store.snapshot();
    let Some(contract) = ws
        .contracts
        .iter()
        .find(|contract| contract.id == record_id && contract.client_id == PORTAL_CLIENT_ID)
        .cloned()
    else {
        return rsx! { p { class: "page-sub", "{text.not_found}" } };
    };
    let amount = format_money(contract.amount, &contract.currency);
    let kind = contract_label(&contract.kind);
    let status_label = if contract.confirmed {
        "confirmed".to_owned()
    } else {
        contract.status.clone()
    };

    rsx! {
        section { class: "portal-stack",
            button {
                class: "card-link",
                r#type: "button",
                onclick: move |_| {
                    nav.push(Route::ClientContracts {});
                },
                "{text.back_contracts}"
            }
            header { class: "page-header",
                h1 { class: "page-title", "{contract.title}" }
                p { class: "page-sub",
                    "{kind} · {amount} · {format_portal_date(&contract.starts, lang)} – {format_portal_date(&contract.expires, lang)}"
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            p { class: "page-sub", "{status_label}" }
            if !contract.confirmed {
                PrimaryButton {
                    onclick: {
                        let id = record_id.clone();
                        move |_| {
                            match store.update(|ws| ws.confirm_contract(&id)) {
                                Ok(()) => {
                                    tone.set("ok");
                                    notice.set("Contract confirmed.".to_owned());
                                }
                                Err(err) => {
                                    tone.set("error");
                                    notice.set(err);
                                }
                            }
                        }
                    },
                    "{text.confirm}"
                }
            }
        }
    }
}
