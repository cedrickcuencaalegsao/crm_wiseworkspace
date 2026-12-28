use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_detail::RecordDetail;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::hooks::use_auth::use_auth;
use crate::proposals_api::ProposalRecord;
use crate::routes::Route;
use crate::state::{
    format_money, parse_money, use_audit_view, use_workspace, CLIENT_STAGES, CURRENCIES,
    PROPOSAL_TEMPLATES, TODAY,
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
                                "{proposal.title} · {format_money(proposal.price, &proposal.currency)} · {proposal.status}"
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
    let nav = navigator();
    let auth = use_auth();
    let mut client_id = use_signal(String::new);
    let mut title = use_signal(|| "Study program".to_owned());
    let mut template = use_signal(|| "Study program".to_owned());
    let mut currency = use_signal(|| "PHP".to_owned());
    let mut amount = use_signal(|| "80000".to_owned());
    let mut discount = use_signal(|| "0".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut saving = use_signal(|| false);
    let mut loading = use_signal(|| true);
    let mut proposals = use_signal(Vec::<ProposalRecord>::new);
    let mut client_rows = use_signal(Vec::<crate::proposals_api::ClientOption>::new);

    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            loading.set(true);
            let listed = crate::proposals_api::list_proposals(&token).await;
            let clients = crate::proposals_api::list_clients(&token).await;
            match listed {
                Ok(rows) => proposals.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            match clients {
                Ok(rows) => {
                    if client_id.peek().is_empty() {
                        if let Some(first) = rows.first() {
                            client_id.set(first.id.clone());
                        }
                    }
                    client_rows.set(rows);
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });

    let clients: Vec<(String, String)> = client_rows()
        .iter()
        .map(|client| (client.id.clone(), client.name.clone()))
        .collect();
    let templates: Vec<(String, String)> = PROPOSAL_TEMPLATES
        .iter()
        .map(|t| (t.to_string(), t.to_string()))
        .collect();
    let currencies: Vec<(String, String)> = CURRENCIES
        .iter()
        .map(|c| (c.to_string(), c.to_string()))
        .collect();
    let loaded = proposals();
    let rows: Vec<TableRow> = loaded
        .iter()
        .map(|proposal| TableRow {
            id: proposal.id.clone(),
            cells: vec![
                Cell::text(proposal.title.clone()),
                Cell::text(proposal.client_name.clone()),
                Cell::text(proposal.template.clone()),
                Cell::text(format_money(proposal.price, &proposal.currency)),
                Cell::badge(proposal.status.clone()),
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
                Notice { tone: tone(), text: notice() }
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
                    disabled: saving(),
                    onclick: {
                        let token = auth.session().map(|session| session.access_token);
                        let nav = nav.clone();
                        move |_| {
                        let Some(price) = parse_money(&amount()) else {
                            tone.set("error");
                            notice.set("Enter a valid amount.".to_owned());
                            return;
                        };
                        if client_id().trim().is_empty() {
                            tone.set("error");
                            notice.set("Choose a client.".to_owned());
                            return;
                        }
                        let Some(token) = token.clone() else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let discount_pct = discount().trim().parse::<u32>().unwrap_or(0);
                        let body = serde_json::json!({
                            "client_id": client_id(),
                            "title": title(),
                            "template": template(),
                            "currency": currency(),
                            "price": price,
                            "discount_pct": discount_pct,
                        });
                        saving.set(true);
                        spawn(async move {
                            match crate::proposals_api::create_proposal(&token, body).await {
                                Ok(created) => {
                                    nav.push(Route::SalesProposal { id: created.id });
                                }
                                Err(err) => {
                                    tone.set("error");
                                    notice.set(err.message);
                                    saving.set(false);
                                }
                            }
                        });
                        }
                    },
                    "Create proposal"
                }
            }
            if loading() && loaded.is_empty() {
                p { class: "page-sub", "Loading proposals." }
            } else {
                RecordTable {
                    columns: vec!["Title".into(), "Client".into(), "Template".into(), "Price".into(), "Status".into()],
                    rows,
                    empty: "No proposals yet.".to_owned(),
                    on_open: move |id: String| { nav.push(Route::SalesProposal { id }); },
                }
            }
        }
    }
}

#[component]
pub fn SalesProposal(id: String) -> Element {
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    use_audit_view(format!("proposal {id}"));
    let mut title = use_signal(String::new);
    let mut discount = use_signal(String::new);
    let mut item_name = use_signal(|| "Professional fees".to_owned());
    let mut item_amount = use_signal(|| "10000".to_owned());
    let mut version_note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let saving = use_signal(|| false);
    let mut phase = use_signal(|| "loading".to_owned());
    let mut proposal = use_signal(|| None::<ProposalRecord>);

    use_effect(use_reactive!(|id| {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            phase.set("missing".to_owned());
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        let id = id.clone();
        phase.set("loading".to_owned());
        spawn(async move {
            match crate::proposals_api::get_proposal(&token, &id).await {
                Ok(row) => {
                    title.set(row.title.clone());
                    discount.set(row.discount_pct.to_string());
                    proposal.set(Some(row));
                    phase.set("ready".to_owned());
                }
                Err(err) if err.status == 404 => {
                    proposal.set(None);
                    phase.set("missing".to_owned());
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                    phase.set("missing".to_owned());
                }
            }
        });
    }));

    if phase() == "loading" && proposal().is_none() {
        return rsx! { p { class: "page-sub", "Loading proposal." } };
    }
    let Some(record) = proposal() else {
        return rsx! {
            section { class: "portal-stack",
                if !notice().is_empty() {
                    Notice { tone: tone(), text: notice() }
                }
                p { class: "page-sub", "Proposal not found." }
            }
        };
    };
    let record_id = record.id.clone();

    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::SalesProposals {}); }, "Back to proposals" }
            h1 { class: "page-title", "{record.title}" }
            p { class: "page-sub",
                "{record.client_name} · {record.template} · {format_money(record.price, &record.currency)} · approvals {record.approvals_done}/{record.approvals_needed}"
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordDetail { title: "Builder".to_owned(),
                TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                TextField { label: "Discount %".to_owned(), value: discount(), on_input: move |v| discount.set(v) }
                ul {
                    for (index, item) in record.items.iter().enumerate() {
                        li { key: "{index}", "{item.name} · {format_money(item.amount, &record.currency)}" }
                    }
                }
                div { class: "portal-form",
                    TextField { label: "Line item".to_owned(), value: item_name(), on_input: move |v| item_name.set(v) }
                    TextField { label: "Amount".to_owned(), value: item_amount(), on_input: move |v| item_amount.set(v) }
                }
                div { class: "portal-inline",
                    SecondaryButton {
                        disabled: saving(),
                        onclick: {
                            let token = auth.session().map(|session| session.access_token);
                            move |_| {
                            let Some(amount) = parse_money(&item_amount()) else {
                                tone.set("error");
                                notice.set("Enter a line amount.".to_owned());
                                return;
                            };
                            let Some(current) = proposal() else { return };
                            let mut items: Vec<serde_json::Value> = current
                                .items
                                .iter()
                                .map(|item| serde_json::json!({ "name": item.name, "amount": item.amount }))
                                .collect();
                            items.push(serde_json::json!({ "name": item_name(), "amount": amount }));
                            let discount_pct = discount().trim().parse::<u32>().unwrap_or(current.discount_pct);
                            save_proposal(
                                token.clone(),
                                current.id,
                                serde_json::json!({
                                    "title": title(),
                                    "discount_pct": discount_pct,
                                    "items": items,
                                }),
                                proposal,
                                title,
                                discount,
                                notice,
                                tone,
                                saving,
                                SaveNotice::Silent,
                            );
                            }
                        },
                        "Add line"
                    }
                    SecondaryButton {
                        disabled: saving(),
                        onclick: {
                            let token = auth.session().map(|session| session.access_token);
                            move |_| {
                            let Some(current) = proposal() else { return };
                            let note = version_note();
                            let discount_pct = discount().trim().parse::<u32>().unwrap_or(0);
                            version_note.set(String::new());
                            save_proposal(
                                token.clone(),
                                current.id,
                                serde_json::json!({
                                    "save_version": true,
                                    "title": title(),
                                    "discount_pct": discount_pct,
                                    "note": note,
                                }),
                                proposal,
                                title,
                                discount,
                                notice,
                                tone,
                                saving,
                                SaveNotice::Text("Version saved."),
                            );
                            }
                        },
                        "Save version"
                    }
                }
                AreaField { label: "Version note".to_owned(), value: version_note(), on_input: move |v| version_note.set(v) }
                ul {
                    for version in record.versions.iter() {
                        li { key: "{version.version}", "v{version.version} · {version.at} · {version.note}" }
                    }
                }
                h3 { class: "card-title", "Client comments & revision requests" }
                if record.comments.is_empty() {
                    p { class: "page-sub", "No comments from the client yet." }
                } else {
                    ul { class: "staff-proposal-comments",
                        for comment in record.comments.iter() {
                            li { key: "{comment.id}",
                                strong { "{comment.author}" }
                                if comment.is_revision_request {
                                    span { class: "staff-proposal-revision-badge", "Revision requested" }
                                }
                                if let Some(label) = comment.section.as_deref().and_then(proposal_section_label) {
                                    span { class: "staff-proposal-section-badge", "Section: {label}" }
                                }
                                span { " · {comment.at}" }
                                p { "{comment.body}" }
                            }
                        }
                    }
                }
                div { class: "portal-inline",
                    SecondaryButton {
                        disabled: saving(),
                        onclick: {
                            let id = record_id.clone();
                            let token = auth.session().map(|session| session.access_token);
                            move |_| mark_status(token.clone(), id.clone(), "pending", proposal, title, discount, notice, tone, saving)
                        },
                        "Submit for approval"
                    }
                    SecondaryButton {
                        disabled: saving(),
                        onclick: {
                            let id = record_id.clone();
                            let token = auth.session().map(|session| session.access_token);
                            move |_| mark_status(token.clone(), id.clone(), "sent", proposal, title, discount, notice, tone, saving)
                        },
                        "Mark sent"
                    }
                    SecondaryButton {
                        disabled: saving(),
                        onclick: {
                            let id = record_id.clone();
                            let token = auth.session().map(|session| session.access_token);
                            move |_| mark_status(token.clone(), id.clone(), "viewed", proposal, title, discount, notice, tone, saving)
                        },
                        "Mark viewed"
                    }
                    PrimaryButton {
                        disabled: saving(),
                        onclick: {
                            let id = record_id.clone();
                            let token = auth.session().map(|session| session.access_token);
                            move |_| mark_status(token.clone(), id.clone(), "confirmed", proposal, title, discount, notice, tone, saving)
                        },
                        "Confirm"
                    }
                    if access.sales_manager {
                        SecondaryButton {
                            disabled: saving(),
                            onclick: {
                                let token = auth.session().map(|session| session.access_token);
                                move |_| {
                                let Some(current) = proposal() else { return };
                                save_proposal(
                                    token.clone(),
                                    current.id,
                                    serde_json::json!({ "decision": "approve" }),
                                    proposal,
                                    title,
                                    discount,
                                    notice,
                                    tone,
                                    saving,
                                    SaveNotice::Approved,
                                );
                                }
                            },
                            "Approve"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: {
                                let token = auth.session().map(|session| session.access_token);
                                move |_| {
                                let Some(current) = proposal() else { return };
                                save_proposal(
                                    token.clone(),
                                    current.id,
                                    serde_json::json!({ "decision": "reject" }),
                                    proposal,
                                    title,
                                    discount,
                                    notice,
                                    tone,
                                    saving,
                                    SaveNotice::Text("Rejected."),
                                );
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

enum SaveNotice {
    Silent,
    Text(&'static str),
    Approved,
}

fn mark_status(
    token: Option<String>,
    id: String,
    status: &'static str,
    proposal: Signal<Option<ProposalRecord>>,
    title: Signal<String>,
    discount: Signal<String>,
    notice: Signal<String>,
    tone: Signal<&'static str>,
    saving: Signal<bool>,
) {
    save_proposal(
        token,
        id,
        serde_json::json!({ "status": status }),
        proposal,
        title,
        discount,
        notice,
        tone,
        saving,
        SaveNotice::Text(match status {
            "pending" => "Proposal marked pending.",
            "sent" => "Proposal marked sent.",
            "viewed" => "Proposal marked viewed.",
            "confirmed" => "Proposal marked confirmed.",
            _ => "Proposal updated.",
        }),
    );
}

fn save_proposal(
    token: Option<String>,
    id: String,
    body: serde_json::Value,
    mut proposal: Signal<Option<ProposalRecord>>,
    mut title: Signal<String>,
    mut discount: Signal<String>,
    mut notice: Signal<String>,
    mut tone: Signal<&'static str>,
    mut saving: Signal<bool>,
    saved: SaveNotice,
) {
    let Some(token) = token else {
        tone.set("error");
        notice.set("Sign in to continue.".to_owned());
        return;
    };
    saving.set(true);
    spawn(async move {
        match crate::proposals_api::patch_proposal(&token, &id, body).await {
            Ok(row) => {
                let mut approved_tone = "ok";
                let message = match saved {
                    SaveNotice::Silent => String::new(),
                    SaveNotice::Text(text) => text.to_owned(),
                    SaveNotice::Approved => {
                        if row.approvals_done >= row.approvals_needed {
                            match row.approval_email_status.as_deref() {
                                Some("queued") => {
                                    "Approved. Approval email queued for the client.".to_owned()
                                }
                                Some("skipped_no_email") => {
                                    approved_tone = "warn";
                                    "Approved, but no email was sent because this client has no email address.".to_owned()
                                }
                                _ => "Approved.".to_owned(),
                            }
                        } else {
                            "First approval recorded. A second approval is required because of the price or discount.".to_owned()
                        }
                    }
                };
                title.set(row.title.clone());
                discount.set(row.discount_pct.to_string());
                proposal.set(Some(row));
                if message.is_empty() {
                    notice.set(String::new());
                } else {
                    tone.set(approved_tone);
                    notice.set(message);
                }
            }
            Err(err) => {
                tone.set("error");
                notice.set(err.message);
            }
        }
        saving.set(false);
    });
}

/// Human label for a proposal section key sent by the client portal.
fn proposal_section_label(section: &str) -> Option<&'static str> {
    match section {
        "title" => Some("Title"),
        "service" => Some("Service"),
        "pricing" => Some("Pricing"),
        "summary" => Some("Summary"),
        "items" => Some("Included Items"),
        "milestones" => Some("Payment Milestones"),
        _ => None,
    }
}
