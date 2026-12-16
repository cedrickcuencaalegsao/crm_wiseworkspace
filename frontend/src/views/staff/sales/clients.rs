use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_detail::RecordDetail;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{
    format_money, use_audit_view, use_workspace, Proposal, ProposalItem, ProposalVersion,
    CLIENT_STAGES, CURRENCIES, PROPOSAL_TEMPLATES, TODAY,
};

#[component]
pub fn SalesClients() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .clients
        .iter()
        .map(|client| TableRow {
            id: client.id.clone(),
            cells: vec![
                Cell::text(client.name.clone()),
                Cell::text(client.email.clone()),
                Cell::badge(client.stage.clone()),
                Cell::text(ws.staff_name(&client.case_officer)),
                Cell::text(if client.endorsed_finance {
                    "Endorsed"
                } else {
                    "—"
                }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Clients".to_owned(),
                subtitle: "Profiles, stages, documents, proposals, contracts, and endorsement.".to_owned(),
                export_name: "sales-clients".to_owned(),
                export_headers: vec!["Name".into(), "Email".into(), "Stage".into(), "Officer".into()],
                export_rows: ws.clients.iter().map(|c| vec![c.name.clone(), c.email.clone(), c.stage.clone(), ws.staff_name(&c.case_officer)]).collect(),
            }
            RecordTable {
                columns: vec!["Name".into(), "Email".into(), "Stage".into(), "Officer".into(), "Handoff".into()],
                rows,
                on_open: move |id: String| { nav.push(Route::SalesClient { id }); },
            }
        }
    }
}

#[component]
pub fn SalesClient(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    use_audit_view(format!("client {id}"));
    let mut remote = use_signal(|| None::<crate::leads_api::ClientRecord>);
    let mut remote_state = use_signal(|| "idle".to_owned());
    let mut tab = use_signal(|| "Profile".to_owned());
    let mut stage = use_signal(String::new);
    let mut loaded = use_signal(String::new);
    let mut note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let record_id = use_signal(|| id.clone());

    use_effect(use_reactive!(|id| {
        if !crate::leads_api::is_staff_id(&id) {
            remote_state.set("skip".to_owned());
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            remote_state.set("missing".to_owned());
            return;
        };
        remote_state.set("loading".to_owned());
        let id = id.clone();
        spawn(async move {
            match crate::leads_api::get_client(&token, &id).await {
                Ok(row) => {
                    remote.set(Some(row));
                    remote_state.set("ready".to_owned());
                }
                Err(_) => remote_state.set("missing".to_owned()),
            }
        });
    }));

    use_effect(use_reactive!(|id| {
        if loaded.peek().as_str() == id.as_str() {
            return;
        }
        let ws = store.peek_clone();
        if let Some(client) = ws.clients.iter().find(|c| c.id == id) {
            stage.set(client.stage.clone());
        }
        loaded.set(id.clone());
    }));

    if crate::leads_api::is_staff_id(&record_id()) {
        if remote_state() == "ready" {
            if let Some(client) = remote() {
                let officer = if client.case_officer.trim().is_empty() {
                    "Unassigned".to_owned()
                } else {
                    client.case_officer.clone()
                };
                return rsx! {
                    section { class: "portal-stack",
                        button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::SalesClients {}); }, "Back to clients" }
                        h1 { class: "page-title", "{client.name()}" }
                        p { class: "page-sub", "{client.email} · {client.phone}" }
                        div { class: "card",
                            p { class: "lead-card-meta", "Folio {client.client_no}" }
                            p { class: "lead-card-meta", "Stage {client.stage}" }
                            p { class: "lead-card-meta", "Case officer {officer}" }
                        }
                    }
                };
            }
        }
        if remote_state() == "missing" {
            return rsx! { p { class: "page-sub", "Client not found." } };
        }
        return rsx! { p { class: "page-sub", "Loading client." } };
    }

    let ws = store.snapshot();
    let Some(client) = ws.clients.iter().find(|c| c.id == record_id()).cloned() else {
        return rsx! { p { class: "page-sub", "Client not found." } };
    };
    let stages: Vec<(String, String)> = CLIENT_STAGES
        .iter()
        .map(|s| (s.to_string(), s.to_string()))
        .collect();
    let payments: Vec<_> = ws
        .payments
        .iter()
        .filter(|p| p.client_id == client.id)
        .cloned()
        .collect();
    let documents: Vec<_> = ws
        .documents
        .iter()
        .filter(|d| d.client_id == client.id)
        .cloned()
        .collect();
    let proposals: Vec<_> = ws
        .proposals
        .iter()
        .filter(|p| p.client_id == client.id)
        .cloned()
        .collect();
    let contracts: Vec<_> = ws
        .contracts
        .iter()
        .filter(|c| c.client_id == client.id)
        .cloned()
        .collect();

    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::SalesClients {}); }, "Back to clients" }
            h1 { class: "page-title", "{client.name}" }
            p { class: "page-sub", "{client.email} · {client.phone}" }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            FilterBar {
                options: vec!["Profile".into(), "Engagements".into(), "Payments".into(), "Stages".into(), "Documents".into(), "Proposals".into(), "Contracts".into(), "Endorse".into()],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            match tab().as_str() {
                "Engagements" => rsx! {
                    ul {
                        for item in client.engagements.iter() {
                            li { key: "{item.id}", "{item.at} · {item.kind}: {item.note}" }
                        }
                    }
                    AreaField { label: "Note".to_owned(), value: note(), on_input: move |v| note.set(v) }
                    SecondaryButton {
                        onclick: move |_| {
                            let id = record_id();
                            store.update(move |ws| {
                                let eid = ws.alloc("EG");
                                if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                                    row.engagements.insert(0, crate::state::Engagement {
                                        id: eid,
                                        kind: "meeting".into(),
                                        note: note(),
                                        at: TODAY.into(),
                                        by: "You".into(),
                                    });
                                }
                            });
                            note.set(String::new());
                        },
                        "Add engagement"
                    }
                },
                "Payments" => rsx! {
                    ul {
                        for payment in payments.iter() {
                            li { key: "{payment.id}", "{payment.at} · {format_money(payment.amount, &payment.currency)} · {payment.kind} · {payment.note}" }
                        }
                    }
                    p { class: "page-sub", "Recording payments is done in Finance, and only for confirmed proposals." }
                },
                "Stages" => rsx! {
                    SelectField { label: "Stage".to_owned(), value: stage(), options: stages, on_input: move |v| stage.set(v) }
                    PrimaryButton {
                        onclick: move |_| {
                            let id = record_id();
                            store.update(move |ws| {
                                if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                                    row.stage = stage();
                                }
                                ws.audit("changed", &format!("stage for {id}"));
                            });
                            notice.set("Stage updated.".to_owned());
                        },
                        "Save stage"
                    }
                },
                "Documents" => rsx! {
                    ul {
                        for doc in documents.iter() {
                            li { key: "{doc.id}", "{doc.name} · {doc.kind} · expires {doc.expires} · {doc.status}" }
                        }
                    }
                },
                "Proposals" => rsx! {
                    ul {
                        for proposal in proposals.iter() {
                            li { key: "{proposal.id}",
                                button {
                                    class: "card-link",
                                    r#type: "button",
                                    onclick: {
                                        let pid = proposal.id.clone();
                                        move |_| { nav.push(Route::SalesProposal { id: pid.clone() }); }
                                    },
                                    "{proposal.title}"
                                }
                                " · {format_money(proposal.price, &proposal.currency)} · {proposal.status}"
                                if proposal.confirmed { " · confirmed" }
                            }
                        }
                    }
                    SecondaryButton {
                        onclick: move |_| { nav.push(Route::SalesProposals {}); },
                        "Open proposal builder"
                    }
                },
                "Contracts" => rsx! {
                    ul {
                        for contract in contracts.iter() {
                            li { key: "{contract.id}", "{contract.title} · {crate::state::contract_label(&contract.kind)} · {contract.status} · expires {contract.expires}" }
                        }
                    }
                },
                "Endorse" => rsx! {
                    p { class: "page-sub",
                        if client.endorsed_finance {
                            "This client is already with Finance and Documentation."
                        } else {
                            "Endorse after a proposal is confirmed. Finance and Documentation both see the handoff."
                        }
                    }
                    PrimaryButton {
                        disabled: client.endorsed_finance,
                        onclick: move |_| {
                            let id = record_id();
                            match store.update(|ws| ws.endorse_client(&id)) {
                                Ok(()) => { tone.set("ok"); notice.set("Endorsed to Finance and Documentation.".to_owned()); }
                                Err(err) => { tone.set("error"); notice.set(err); }
                            }
                        },
                        "Endorse"
                    }
                },
                _ => rsx! {
                    RecordDetail { title: "Profile".to_owned(),
                        p { "Case officer: {ws.staff_name(&client.case_officer)}" }
                        p { "Stage: {client.stage}" }
                        ul {
                            for item in client.notes.iter() {
                                li { key: "{item.id}", "{item.at} · {item.author}: {item.body}" }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
pub fn SalesProposals() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let mut client_id = use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut title = use_signal(|| "Study program".to_owned());
    let mut template = use_signal(|| "Study program".to_owned());
    let mut currency = use_signal(|| "PHP".to_owned());
    let mut amount = use_signal(|| "80000".to_owned());
    let mut discount = use_signal(|| "0".to_owned());
    let mut notice = use_signal(String::new);
    let clients: Vec<(String, String)> = ws
        .clients
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let templates: Vec<(String, String)> = PROPOSAL_TEMPLATES
        .iter()
        .map(|t| (t.to_string(), t.to_string()))
        .collect();
    let currencies: Vec<(String, String)> = CURRENCIES
        .iter()
        .map(|c| (c.to_string(), c.to_string()))
        .collect();
    let rows: Vec<TableRow> = ws
        .proposals
        .iter()
        .map(|p| TableRow {
            id: p.id.clone(),
            cells: vec![
                Cell::text(p.title.clone()),
                Cell::text(ws.client_name(&p.client_id)),
                Cell::text(p.template.clone()),
                Cell::text(format_money(p.price, &p.currency)),
                Cell::badge(p.status.clone()),
            ],
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Proposals".to_owned(),
                subtitle: "Templates, versions, confirmation, and the builder.".to_owned(),
                export_name: "proposals".to_owned(),
                export_headers: vec!["Title".into(), "Client".into(), "Template".into(), "Price".into(), "Status".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "card",
                h3 { class: "card-title", "New proposal" }
                div { class: "portal-form",
                    SelectField { label: "Client".to_owned(), value: client_id(), options: clients, on_input: move |v| client_id.set(v) }
                    TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                    SelectField { label: "Template".to_owned(), value: template(), options: templates, on_input: move |v| template.set(v) }
                    SelectField { label: "Currency".to_owned(), value: currency(), options: currencies, on_input: move |v| currency.set(v) }
                    TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                    TextField { label: "Discount %".to_owned(), value: discount(), on_input: move |v| discount.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let Some(price) = crate::state::parse_money(&amount()) else {
                            notice.set("Enter a valid amount.".to_owned());
                            return;
                        };
                        let discount_pct = discount().trim().parse::<u32>().unwrap_or(0);
                        let new_id = store.update(|ws| {
                            let id = ws.alloc("PR");
                            let mut proposal = Proposal {
                                id: id.clone(),
                                client_id: client_id(),
                                title: title(),
                                template: template(),
                                status: "draft".into(),
                                currency: currency(),
                                price,
                                discount_pct,
                                items: vec![ProposalItem { name: "Professional fees".into(), amount: price }],
                                versions: vec![ProposalVersion { version: 1, note: "Created from template.".into(), at: TODAY.into() }],
                                comments: Vec::new(),
                                signature: String::new(),
                                approvals_needed: 1,
                                approvals_done: 0,
                                confirmed: false,
                            };
                            proposal.sync_policy();
                            ws.proposals.insert(0, proposal);
                            ws.audit("changed", &format!("created proposal {id}"));
                            id
                        });
                        nav.push(Route::SalesProposal { id: new_id });
                    },
                    "Create proposal"
                }
            }
            RecordTable {
                columns: vec!["Title".into(), "Client".into(), "Template".into(), "Price".into(), "Status".into()],
                rows,
                on_open: move |id: String| { nav.push(Route::SalesProposal { id }); },
            }
        }
    }
}

#[component]
pub fn SalesProposal(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    use_audit_view(format!("proposal {id}"));
    let mut loaded = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut discount = use_signal(String::new);
    let mut item_name = use_signal(|| "Professional fees".to_owned());
    let mut item_amount = use_signal(|| "10000".to_owned());
    let mut version_note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let record_id = use_signal(|| id.clone());

    use_effect(use_reactive!(|id| {
        if loaded.peek().as_str() == id.as_str() {
            return;
        }
        let ws = store.peek_clone();
        if let Some(proposal) = ws.proposals.iter().find(|p| p.id == id) {
            title.set(proposal.title.clone());
            discount.set(proposal.discount_pct.to_string());
        }
        loaded.set(id.clone());
    }));

    let ws = store.snapshot();
    let Some(proposal) = ws.proposals.iter().find(|p| p.id == record_id()).cloned() else {
        return rsx! { p { class: "page-sub", "Proposal not found." } };
    };

    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::SalesProposals {}); }, "Back to proposals" }
            h1 { class: "page-title", "{proposal.title}" }
            p { class: "page-sub",
                "{ws.client_name(&proposal.client_id)} · {proposal.template} · {format_money(proposal.price, &proposal.currency)} · approvals {proposal.approvals_done}/{proposal.approvals_needed}"
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordDetail { title: "Builder".to_owned(),
                TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                TextField { label: "Discount %".to_owned(), value: discount(), on_input: move |v| discount.set(v) }
                ul {
                    for (index, item) in proposal.items.iter().enumerate() {
                        li { key: "{index}", "{item.name} · {format_money(item.amount, &proposal.currency)}" }
                    }
                }
                div { class: "portal-form",
                    TextField { label: "Line item".to_owned(), value: item_name(), on_input: move |v| item_name.set(v) }
                    TextField { label: "Amount".to_owned(), value: item_amount(), on_input: move |v| item_amount.set(v) }
                }
                div { class: "portal-inline",
                    SecondaryButton {
                        onclick: move |_| {
                            let Some(amount) = crate::state::parse_money(&item_amount()) else {
                                tone.set("error");
                                notice.set("Enter a line amount.".to_owned());
                                return;
                            };
                            let id = record_id();
                            store.update(move |ws| {
                                if let Some(row) = ws.proposals.iter_mut().find(|p| p.id == id) {
                                    row.items.push(ProposalItem { name: item_name(), amount });
                                    row.price = row.items.iter().map(|i| i.amount).sum();
                                    row.discount_pct = discount().trim().parse().unwrap_or(row.discount_pct);
                                    row.title = title();
                                    row.sync_policy();
                                }
                            });
                        },
                        "Add line"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let id = record_id();
                            store.update(move |ws| {
                                if let Some(row) = ws.proposals.iter_mut().find(|p| p.id == id) {
                                    let version = row.versions.last().map(|v| v.version + 1).unwrap_or(1);
                                    row.title = title();
                                    row.discount_pct = discount().trim().parse().unwrap_or(0);
                                    row.sync_policy();
                                    row.versions.push(ProposalVersion {
                                        version,
                                        note: if version_note().trim().is_empty() { "Updated".into() } else { version_note() },
                                        at: TODAY.into(),
                                    });
                                }
                                ws.audit("changed", &format!("version of proposal {id}"));
                            });
                            version_note.set(String::new());
                            notice.set("Version saved.".to_owned());
                        },
                        "Save version"
                    }
                }
                AreaField { label: "Version note".to_owned(), value: version_note(), on_input: move |v| version_note.set(v) }
                ul {
                    for version in proposal.versions.iter() {
                        li { key: "{version.version}", "v{version.version} · {version.at} · {version.note}" }
                    }
                }
                div { class: "portal-inline",
                    SecondaryButton { onclick: move |_| mark(store, record_id(), "pending", notice, tone), "Submit for approval" }
                    SecondaryButton { onclick: move |_| mark(store, record_id(), "sent", notice, tone), "Mark sent" }
                    SecondaryButton { onclick: move |_| mark(store, record_id(), "viewed", notice, tone), "Mark viewed" }
                    PrimaryButton { onclick: move |_| mark(store, record_id(), "confirmed", notice, tone), "Confirm" }
                    if access.sales_manager {
                        SecondaryButton {
                            onclick: move |_| {
                                let id = record_id();
                                match store.update(|ws| ws.approve_proposal(&id)) {
                                    Ok(msg) => { tone.set("ok"); notice.set(msg); }
                                    Err(err) => { tone.set("error"); notice.set(err); }
                                }
                            },
                            "Approve"
                        }
                        SecondaryButton {
                            onclick: move |_| {
                                let id = record_id();
                                match store.update(|ws| ws.reject_proposal(&id)) {
                                    Ok(()) => { tone.set("ok"); notice.set("Rejected.".to_owned()); }
                                    Err(err) => { tone.set("error"); notice.set(err); }
                                }
                            },
                            "Reject"
                        }
                    }
                }
            }
        }
    }
}

fn mark(
    store: crate::state::WorkspaceStore,
    id: String,
    status: &'static str,
    mut notice: Signal<String>,
    mut tone: Signal<&'static str>,
) {
    let status_owned = status.to_owned();
    match store.update(move |ws| ws.mark_proposal(&id, &status_owned)) {
        Ok(()) => {
            tone.set("ok");
            notice.set(format!("Proposal marked {status}."));
        }
        Err(err) => {
            tone.set("error");
            notice.set(err);
        }
    }
}
