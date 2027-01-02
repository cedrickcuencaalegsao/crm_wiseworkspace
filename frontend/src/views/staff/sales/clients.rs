use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_detail::RecordDetail;
use crate::components::record_table::{badge_class, Cell, FilterBar, RecordTable, TableRow};
use crate::hooks::use_auth::use_auth;
use crate::proposals_api::ProposalRecord;
use crate::routes::Route;
use crate::state::{
    format_money, parse_money, use_audit_view, use_workspace, TODAY,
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
        section { class: "portal-stack sales-page",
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
    let lookups = crate::lookups::use_lookups();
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
                    section { class: "portal-stack sales-page",
                        button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::SalesClients {}); }, "Back to clients" }
                        h1 { class: "page-title", "{client.name()}" }
                        p { class: "page-sub", "{client.email} · {client.phone}" }
                        div { class: "card",
                            p { class: "lead-card-meta", "Folio {client.client_no}" }
                            p { class: "lead-card-meta", "Stage {client.stage}" }
                            p { class: "lead-card-meta", "Case officer {officer}" }
                        }
                        ClientContractsPanel { client_id: client.id.clone() }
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
    let stages: Vec<(String, String)> = lookups
        .read()
        .client_stage_names()
        .into_iter()
        .map(|s| (s.clone(), s))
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
        section { class: "portal-stack sales-page",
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
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut loading = use_signal(|| true);
    let mut proposals = use_signal(Vec::<ProposalRecord>::new);
    // Every proposal the caller can see, kept for the exports, which do not follow the search.
    let mut all_proposals = use_signal(Vec::<ProposalRecord>::new);
    // Text in the table search box. The backend filters the proposals with it.
    let mut search = use_signal(String::new);
    // Counts search requests so a slow earlier response cannot replace a newer one.
    let mut search_seq = use_signal(|| 0u64);

    let session_token = auth.session().map(|session| session.access_token);
    let search_token = session_token.clone();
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
            match listed {
                Ok(rows) => {
                    all_proposals.set(rows.clone());
                    if search_seq() == 0 {
                        proposals.set(rows);
                    }
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });

    let loaded = proposals();
    let export_rows: Vec<Vec<String>> = all_proposals()
        .iter()
        .map(|proposal| {
            vec![
                proposal.title.clone(),
                proposal.client_name.clone(),
                proposal.template.clone(),
                format_money(proposal.price, &proposal.currency),
                proposal.status.clone(),
            ]
        })
        .collect();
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

    let mut status_filter = use_signal(|| "all".to_owned());
    let status_tabs: Vec<(String, String)> = {
        let known = all_proposals();
        let mut tabs = vec![
            ("all".to_owned(), "All proposals".to_owned()),
            ("draft".to_owned(), "Draft".to_owned()),
            ("pending".to_owned(), "Pending".to_owned()),
            ("approved".to_owned(), "Approved".to_owned()),
            ("confirmed".to_owned(), "Confirmed".to_owned()),
        ];
        for proposal in known.iter() {
            let key = proposal.status.trim().to_ascii_lowercase();
            if !key.is_empty() && !tabs.iter().any(|(known, _)| known == &key) {
                let mut label = key.clone();
                if let Some(first) = label.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                tabs.push((key, label));
            }
        }
        tabs
    };
    let status_count = |key: &str| -> usize {
        if key == "all" {
            loaded.len()
        } else {
            loaded
                .iter()
                .filter(|proposal| proposal.status.trim().eq_ignore_ascii_case(key))
                .count()
        }
    };
    let active_status = status_filter();
    let visible_rows: Vec<TableRow> = loaded
        .iter()
        .zip(rows.iter())
        .filter(|(proposal, _)| {
            active_status == "all" || proposal.status.trim().eq_ignore_ascii_case(&active_status)
        })
        .map(|(_, row)| row.clone())
        .collect();
    rsx! {
        section { class: "portal-stack sp-page",
            PageToolbar {
                title: "Proposals".to_owned(),
                subtitle: "Templates, versions, confirmation, and the builder.".to_owned(),
                export_name: "proposals".to_owned(),
                show_export_icons: true,
                export_headers: vec!["Title".into(), "Client".into(), "Template".into(), "Price".into(), "Status".into()],
                export_rows,
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "sp-stats", role: "group", "aria-label": "Filter proposals by status",
                for (key, label) in status_tabs.iter() {
                    button {
                        key: "{key}",
                        r#type: "button",
                        class: if status_filter() == *key { "sp-stat is-active" } else { "sp-stat" },
                        "aria-pressed": if status_filter() == *key { "true" } else { "false" },
                        onclick: {
                            let key = key.clone();
                            move |_| status_filter.set(key.clone())
                        },
                        span { class: "sp-stat-label", "{label}" }
                        strong { class: "sp-stat-value", "{status_count(key)}" }
                    }
                }
            }
            section { class: "card sp-card sp-list", "aria-labelledby": "sp-list-title",
                header { class: "sp-card-head",
                    div {
                        h2 { class: "sp-card-title", id: "sp-list-title", "All proposals" }
                        p { class: "sp-card-sub",
                            if status_filter() == "all" {
                                "{visible_rows.len()} proposals. Select a row to open it."
                            } else {
                                "{visible_rows.len()} {status_filter()} proposals. Select a row to open it."
                            }
                        }
                    }
                }
                if loading() && loaded.is_empty() {
                    p { class: "sp-empty", role: "status", "Loading proposals…" }
                } else {
                    RecordTable {
                        columns: vec!["Title".into(), "Client".into(), "Template".into(), "Price".into(), "Status".into()],
                        rows: visible_rows,
                        empty: if !search().trim().is_empty() {
                            "No proposals match this search.".to_owned()
                        } else if status_filter() == "all" {
                            "No proposals yet.".to_owned()
                        } else {
                            "No proposals with this status.".to_owned()
                        },
                        server_search: true,
                        on_search: move |value: String| {
                            search.set(value.clone());
                            let seq = search_seq() + 1;
                            search_seq.set(seq);
                            let Some(token) = search_token.clone() else {
                                return;
                            };
                            spawn(async move {
                                let listed =
                                    crate::proposals_api::search_proposals(&token, &value).await;
                                if search_seq() != seq {
                                    return;
                                }
                                match listed {
                                    Ok(found) => {
                                        if value.trim().is_empty() {
                                            all_proposals.set(found.clone());
                                        }
                                        proposals.set(found);
                                    }
                                    Err(err) => {
                                        tone.set("error");
                                        notice.set(err.message);
                                    }
                                }
                            });
                        },
                        on_open: move |id: String| { nav.push(Route::SalesProposal { id }); },
                    }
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
    let mut confirm_approve = use_signal(|| false);
    let mut phase = use_signal(|| "loading".to_owned());
    let mut proposal = use_signal(|| None::<ProposalRecord>);
    let is_admin = access.admin;
    let mut admin_signer = use_signal(|| {
        auth.session()
            .map(|session| {
                format!("{} {}", session.staff.first_name.trim(), session.staff.last_name.trim())
                    .trim()
                    .to_owned()
            })
            .unwrap_or_default()
    });
    let mut admin_consent = use_signal(|| false);
    let mut admin_signing = use_signal(|| false);
    let sign_proposal_id = id.clone();
    let admin_sign = move |_| {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        let name = admin_signer().trim().to_owned();
        if name.chars().count() < 2 {
            tone.set("error");
            notice.set("Type your full legal name to sign.".to_owned());
            return;
        }
        if !admin_consent() {
            tone.set("error");
            notice.set("Check the consent box before signing.".to_owned());
            return;
        }
        let pid = sign_proposal_id.clone();
        admin_signing.set(true);
        spawn(async move {
            match crate::proposals_api::sign_proposal(&token, &pid, &name).await {
                Ok(row) => {
                    tone.set("ok");
                    notice.set("Proposal signed electronically for the agency.".to_owned());
                    proposal.set(Some(row));
                    admin_consent.set(false);
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            admin_signing.set(false);
        });
    };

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
        return rsx! { p { class: "sp-empty", role: "status", "Loading proposal…" } };
    }
    let Some(record) = proposal() else {
        return rsx! {
            section { class: "portal-stack sales-page",
                if !notice().is_empty() {
                    Notice { tone: tone(), text: notice() }
                }
                p { class: "page-sub", "Proposal not found." }
            }
        };
    };
    let items_total: i64 = record.items.iter().map(|item| item.amount).sum();
    let status_class = badge_class(&record.status);

    rsx! {
        section { class: "portal-stack sp-page sp-detail",
            div { class: "sp-detail-head",
                SecondaryButton {
                    onclick: move |_| { nav.push(Route::SalesProposals {}); },
                    span { "aria-hidden": "true", "‹" }
                    "Back to proposals"
                }
                div { class: "sp-detail-title-row",
                    div { class: "sp-detail-title",
                        if !record.proposal_no.trim().is_empty() {
                            span { class: "sp-eyebrow", "{record.proposal_no}" }
                        }
                        h1 { class: "page-title", "{record.title}" }
                        p { class: "page-sub", "{record.client_name} · {record.template}" }
                    }
                    span { class: "{status_class} sp-status", "{record.status}" }
                }
                dl { class: "sp-meta",
                    div { class: "sp-meta-item",
                        dt { "Price" }
                        dd { "{format_money(record.price, &record.currency)}" }
                    }
                    div { class: "sp-meta-item",
                        dt { "Discount" }
                        dd { "{record.discount_pct}%" }
                    }
                    div { class: "sp-meta-item",
                        dt { "Approvals" }
                        dd { "{record.approvals_done} of {record.approvals_needed}" }
                    }
                    div { class: "sp-meta-item",
                        dt { "Versions" }
                        dd { "{record.versions.len()}" }
                    }
                    div { class: "sp-meta-item",
                        dt { "Client confirmed" }
                        dd { if record.confirmed { "Yes" } else { "No" } }
                    }
                }
            }
            section { class: "card sp-card",
                header { class: "sp-card-head",
                    h2 { class: "card-title", "Electronic signatures" }
                }
                if record.signatures.is_empty() {
                    p { class: "page-sub", "No electronic signature has been recorded for this proposal yet." }
                } else {
                    ul { class: "esign-list",
                        for sig in record.signatures.iter() {
                            li { key: "{sig.id}", class: "esign-item",
                                div { class: "esign-item-head",
                                    strong {
                                        "{sig.signer_name.as_deref().unwrap_or_default()} · "
                                        if sig.signer_type == "staff" { "Administrator" } else { "Client" }
                                    }
                                    span { class: "page-sub", "Signed {sig.signed_at} (PHT)" }
                                }
                                if let Some(script) = sig.signature_data.as_deref() {
                                    div { class: "portal-sig-script is-compact", "{script}" }
                                }
                                p { class: "page-sub esign-hash", "SHA-256 evidence hash: {sig.evidence_hash}" }
                            }
                        }
                    }
                }
                if is_admin {
                    {
                        let admin_signed = record.signatures.iter().any(|sig| sig.signer_type == "staff");
                        let signable = !matches!(record.status.as_str(), "draft" | "pending" | "pending_approval" | "rejected" | "expired");
                        rsx! {
                            if admin_signed {
                                p { class: "page-sub", "An administrator has signed this proposal for the agency." }
                            } else if signable {
                                div { class: "esign-admin-sign",
                                    h3 { class: "esign-subtitle", "Administrator e-signature" }
                                    p { class: "page-sub", "Type your full legal name to sign this proposal for the agency. Your signature is recorded next to the client's." }
                                    TextField {
                                        label: "Full legal name".to_owned(),
                                        value: admin_signer(),
                                        on_input: move |v| admin_signer.set(v),
                                    }
                                    if !admin_signer().trim().is_empty() {
                                        div { class: "portal-sig-preview",
                                            span { class: "portal-sig-caption", "Electronic signature preview" }
                                            div { class: "portal-sig-script", "{admin_signer}" }
                                        }
                                    }
                                    label { class: "portal-checkbox",
                                        input {
                                            r#type: "checkbox",
                                            checked: admin_consent(),
                                            onchange: move |evt: Event<FormData>| admin_consent.set(evt.checked()),
                                        }
                                        span { "I agree that my typed name is my legally binding electronic signature for the agency." }
                                    }
                                    div { class: "esign-actions",
                                        PrimaryButton {
                                            disabled: admin_signing() || !admin_consent() || admin_signer().trim().chars().count() < 2,
                                            onclick: admin_sign,
                                            if admin_signing() { "Signing…" } else { "Sign as administrator" }
                                        }
                                    }
                                }
                            } else {
                                p { class: "page-sub", "Approve and send this proposal before signing it for the agency." }
                            }
                        }
                    }
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            section { class: "card sp-card sp-lead", "aria-labelledby": "sp-lead-title",
                header { class: "sp-card-head",
                    div {
                        h2 { class: "sp-card-title", id: "sp-lead-title", "Lead details" }
                        p { class: "sp-card-sub", "Information from the lead this proposal belongs to." }
                    }
                    if let Some(lead) = record.lead.as_ref() {
                        if !lead.lead_no.trim().is_empty() {
                            span { class: "sp-eyebrow", "{lead.lead_no}" }
                        }
                    }
                }
                if let Some(lead) = record.lead.as_ref() {
                    div { class: "sp-lead-rating",
                        div { class: "sp-lead-rating-main",
                            span { class: "sp-lead-label", "Rating" }
                            span { class: "sp-lead-rating-value",
                                if lead.score > 0 { "{lead.score.clamp(0, 100)}%" } else { "Not rated" }
                            }
                        }
                        span { class: "sp-lead-chip sp-lead-chip-{lead_rating_tone(lead.score)}", "{lead_rating_level(lead.score)}" }
                    }
                    div { class: "sp-lead-groups",
                        div { class: "sp-lead-group",
                            h3 { class: "sp-subtitle", "Personal information" }
                            dl { class: "sp-lead-fields",
                                for (label, value) in lead_personal_fields(lead) {
                                    div { key: "{label}", class: "sp-lead-field",
                                        dt { "{label}" }
                                        dd { class: if value.is_empty() { "is-empty" } else { "" },
                                            if value.is_empty() { "—" } else { "{value}" }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "sp-lead-group",
                            h3 { class: "sp-subtitle", "Inquiry and pipeline" }
                            dl { class: "sp-lead-fields",
                                for (label, value) in lead_pipeline_fields(lead) {
                                    div { key: "{label}", class: "sp-lead-field",
                                        dt { "{label}" }
                                        dd { class: if value.is_empty() { "is-empty" } else { "" },
                                            if value.is_empty() { "—" } else { "{value}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "sp-lead-groups",
                        div { class: "sp-lead-group",
                            h3 { class: "sp-subtitle", "Notes" }
                            if lead.notes.is_empty() {
                                p { class: "sp-empty", "No notes on this lead yet." }
                            } else {
                                ul { class: "sp-lead-notes",
                                    for (index, note) in lead.notes.iter().enumerate() {
                                        li { key: "{index}",
                                            span { class: "sp-lead-note-meta", "{note.author} · {note.at}" }
                                            p { "{note.body}" }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "sp-lead-group",
                            h3 { class: "sp-subtitle", "Engagements" }
                            if lead.engagements.is_empty() {
                                p { class: "sp-empty", "No engagements logged for this lead yet." }
                            } else {
                                ul { class: "sp-lead-notes",
                                    for (index, item) in lead.engagements.iter().enumerate() {
                                        li { key: "{index}",
                                            span { class: "sp-lead-note-meta",
                                                "{lead_engagement_kind(&item.kind)} · {item.author} · {item.at}"
                                            }
                                            p { "{item.body}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    p { class: "sp-empty", "This proposal is not linked to a lead, so there are no lead details to show." }
                }
            }
            div { class: "sp-detail-grid",
                div { class: "sp-detail-main",
                    section { class: "card sp-card", "aria-labelledby": "sp-builder-title",
                        header { class: "sp-card-head",
                            div {
                                h2 { class: "sp-card-title", id: "sp-builder-title", "Builder" }
                                p { class: "sp-card-sub", "Edit the title and discount, add line items, then save a version." }
                            }
                        }
                        div { class: "portal-form sp-builder-form",
                            TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                            TextField { label: "Discount %".to_owned(), value: discount(), on_input: move |v| discount.set(v) }
                        }
                        div { class: "sp-lines",
                            div { class: "sp-lines-head",
                                h3 { class: "sp-subtitle", "Line items" }
                                span { class: "sp-card-sub", "{record.items.len()} items" }
                            }
                            div { class: "data-table-wrap",
                                table { class: "data-table sp-lines-table",
                                    thead {
                                        tr {
                                            th { scope: "col", "Line item" }
                                            th { scope: "col", class: "sp-num", "Amount" }
                                        }
                                    }
                                    tbody {
                                        if record.items.is_empty() {
                                            tr {
                                                td { colspan: "2", class: "data-table-empty", "No line items yet. Add one below." }
                                            }
                                        }
                                        for (index, item) in record.items.iter().enumerate() {
                                            tr { key: "{index}",
                                                td { "{item.name}" }
                                                td { class: "sp-num", "{format_money(item.amount, &record.currency)}" }
                                            }
                                        }
                                    }
                                    if !record.items.is_empty() {
                                        tfoot {
                                            tr {
                                                th { scope: "row", "Line items total" }
                                                td { class: "sp-num", "{format_money(items_total, &record.currency)}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "sp-add-line",
                            div { class: "portal-form sp-add-line-form",
                                TextField { label: "Line item".to_owned(), value: item_name(), on_input: move |v| item_name.set(v) }
                                TextField { label: "Amount".to_owned(), value: item_amount(), on_input: move |v| item_amount.set(v) }
                            }
                            div { class: "portal-inline sp-add-line-actions",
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
                            }
                        }
                    }
                    section { class: "card sp-card", "aria-labelledby": "sp-version-title",
                        header { class: "sp-card-head",
                            div {
                                h2 { class: "sp-card-title", id: "sp-version-title", "Save a version" }
                                p { class: "sp-card-sub", "Saving a version stores the current title and discount with your note." }
                            }
                        }
                        AreaField { label: "Version note".to_owned(), value: version_note(), on_input: move |v| version_note.set(v) }
                        div { class: "sp-card-foot",
                    PrimaryButton {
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
                    }
                    if access.sales_manager || access.marketing_manager {
                    section { class: "card sp-card sp-actions", "aria-labelledby": "sp-actions-title",
                        header { class: "sp-card-head",
                            div {
                                h2 { class: "sp-card-title", id: "sp-actions-title", "Status and approval" }
                                p { class: "sp-card-sub", "Approve or reject this proposal." }
                            }
                        }
                div { class: "portal-inline sp-actions-row",
                        PrimaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                if proposal().is_some() {
                                    confirm_approve.set(true);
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
                aside { class: "sp-detail-side",
                    section { class: "card sp-card", "aria-labelledby": "sp-history-title",
                        header { class: "sp-card-head",
                            div {
                                h2 { class: "sp-card-title", id: "sp-history-title", "Version history" }
                                p { class: "sp-card-sub", "{record.versions.len()} saved" }
                            }
                        }
                        if record.versions.is_empty() {
                            p { class: "sp-empty", "No versions saved yet." }
                        } else {
                            ol { class: "sp-versions",
                                for version in record.versions.iter() {
                                    li { key: "{version.version}", class: "sp-version",
                                        span { class: "sp-version-tag", "v{version.version}" }
                                        div { class: "sp-version-body",
                                            p { class: "sp-version-note",
                                                if version.note.trim().is_empty() { "No note" } else { "{version.note}" }
                                            }
                                            span { class: "sp-version-at", "{version.at}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    section { class: "card sp-card", "aria-labelledby": "sp-comments-title",
                        header { class: "sp-card-head",
                            div {
                                h2 { class: "sp-card-title", id: "sp-comments-title", "Client comments & revision requests" }
                                p { class: "sp-card-sub", "{record.comments.len()} from the client" }
                            }
                        }
                        if record.comments.is_empty() {
                            p { class: "sp-empty", "No comments from the client yet." }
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
                    }
                }
            }
        }
        if confirm_approve() {
            div {
                class: "lead-modal-scrim",
                onclick: move |_| confirm_approve.set(false),
                div {
                    class: "lead-modal",
                    role: "dialog",
                    aria_modal: "true",
                    aria_labelledby: "proposal-detail-approve-title",
                    onclick: move |event: MouseEvent| event.stop_propagation(),
                    div { class: "lead-modal-head",
                        h2 { id: "proposal-detail-approve-title", "Approve this proposal?" }
                    }
                    p { class: "page-sub", "One approval is enough. Confirm to approve this proposal." }
                    div { class: "portal-inline lead-modal-actions",
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| confirm_approve.set(false),
                            "Cancel"
                        }
                        PrimaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(current) = proposal() else {
                                    confirm_approve.set(false);
                                    return;
                                };
                                confirm_approve.set(false);
                                let token = auth.session().map(|session| session.access_token);
                                save_proposal(
                                    token,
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
                            },
                            "Confirm approval"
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
                            "Approval recorded.".to_owned()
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


/// Interest level label for a 0-100 lead rating (same thresholds as the lead kanban).
fn lead_rating_level(score: i32) -> &'static str {
    match score {
        i32::MIN..=0 => "Not rated",
        1..=39 => "Cold",
        40..=69 => "Warm",
        _ => "Hot",
    }
}

fn lead_rating_tone(score: i32) -> &'static str {
    match score {
        i32::MIN..=0 => "none",
        1..=39 => "cold",
        40..=69 => "warm",
        _ => "hot",
    }
}

fn lead_full_name(lead: &crate::proposals_api::ProposalLead) -> String {
    [lead.first_name.trim(), lead.middle_name.trim(), lead.last_name.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<&str>>()
        .join(" ")
}

fn lead_personal_fields(lead: &crate::proposals_api::ProposalLead) -> Vec<(&'static str, String)> {
    vec![
        ("Full name", lead_full_name(lead)),
        ("First name", lead.first_name.trim().to_owned()),
        ("Middle name", lead.middle_name.trim().to_owned()),
        ("Last name", lead.last_name.trim().to_owned()),
        ("Email", lead.email.trim().to_owned()),
        ("Phone", lead.phone.trim().to_owned()),
        ("Date of birth", lead.date_of_birth.trim().to_owned()),
        ("Nationality", lead.nationality.trim().to_owned()),
        ("Country of residence", lead.residence.trim().to_owned()),
        ("Home address", lead.home_address.trim().to_owned()),
        ("Preferred language", lead.preferred_language.trim().to_owned()),
        ("Time zone", lead.timezone.trim().to_owned()),
        ("Facebook", lead.facebook.trim().to_owned()),
        ("Instagram", lead.instagram.trim().to_owned()),
        ("TikTok", lead.tiktok.trim().to_owned()),
        ("LinkedIn", lead.linkedin.trim().to_owned()),
    ]
}

fn lead_inquiry_label(lead: &crate::proposals_api::ProposalLead) -> String {
    let label = match lead.inquiry_type.trim() {
        "student" => "Student",
        "tourist" => "Tourist",
        "owp" => "Open work permit",
        "eeprofile" => "Express Entry profile",
        "other" => "Other",
        "" => "",
        other => return other.to_owned(),
    };
    let other = lead.inquiry_other.trim();
    if lead.inquiry_type.trim() == "other" && !other.is_empty() {
        format!("Other: {other}")
    } else if !other.is_empty() && !label.is_empty() {
        format!("{label} ({other})")
    } else {
        label.to_owned()
    }
}

fn lead_status_label(status: &str) -> String {
    match status.trim() {
        "new" => "New".to_owned(),
        "contacted" => "Contacted".to_owned(),
        "qualified" => "Under Internal Review".to_owned(),
        "converted" => "Converted".to_owned(),
        "lost" => "Lost".to_owned(),
        other => other.to_owned(),
    }
}

fn lead_pipeline_fields(lead: &crate::proposals_api::ProposalLead) -> Vec<(&'static str, String)> {
    let partner = {
        let name = lead.partner_name.trim();
        let kind = lead.partner_kind.trim();
        if name.is_empty() {
            String::new()
        } else if kind.is_empty() {
            name.to_owned()
        } else {
            format!("{name} ({kind})")
        }
    };
    vec![
        ("Lead no.", lead.lead_no.trim().to_owned()),
        ("Source", lead.source.trim().to_owned()),
        ("Interest", lead.interest.trim().to_owned()),
        ("Inquiry type", lead_inquiry_label(lead)),
        ("Destination country", lead.destination.trim().to_owned()),
        ("Stage", lead.stage.trim().to_owned()),
        ("Status", lead_status_label(&lead.status)),
        ("FSW lead", if lead.is_fsw { "Yes".to_owned() } else { "No".to_owned() }),
        ("Assigned to", lead.assignee_name.trim().to_owned()),
        ("Created by", lead.created_by_name.trim().to_owned()),
        ("Partner institution", partner),
        ("Client no.", lead.client_no.trim().to_owned()),
        ("Created", lead.created_at.trim().to_owned()),
        ("Last updated", lead.updated_at.trim().to_owned()),
    ]
}

fn lead_engagement_kind(kind: &str) -> String {
    match kind.trim() {
        "call" => "Call".to_owned(),
        "meeting" => "Meeting".to_owned(),
        "email" => "Email".to_owned(),
        "chat" => "Chat".to_owned(),
        "visit" => "Visit".to_owned(),
        "other" | "" => "Other".to_owned(),
        other => other.to_owned(),
    }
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


/// Contracts of one client with their e-signature status (S.15 lookup).
#[component]
fn ClientContractsPanel(client_id: String) -> Element {
    let auth = crate::hooks::use_auth::use_auth();
    let mut rows = use_signal(Vec::<crate::contracts_api::StaffContract>::new);
    let mut error = use_signal(String::new);
    let mut loaded = use_signal(|| false);
    let token = auth.session().map(|session| session.access_token);
    use_effect(use_reactive!(|client_id| {
        let Some(token) = token.clone() else {
            return;
        };
        spawn(async move {
            match crate::contracts_api::list_contracts(&token, Some(&client_id)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(err.message),
            }
            loaded.set(true);
        });
    }));
    rsx! {
        div { class: "card",
            h2 { class: "card-title", "Contracts" }
            if !error().is_empty() {
                p { class: "page-sub", "{error}" }
            } else if loaded() && rows().is_empty() {
                p { class: "page-sub", "No contracts for this client yet." }
            }
            ul { class: "esign-list",
                for c in rows().iter() {
                    li { key: "{c.id}", class: "esign-item",
                        div { class: "esign-item-head",
                            strong { "{c.contract_no} · {crate::state::contract_label(&c.kind)}" }
                            span { class: "page-sub", "{c.status}" }
                        }
                        p { class: "page-sub",
                            if c.signature_count > 0 {
                                "Signed electronically by {c.signer_name.as_deref().unwrap_or_default()}"
                                if let Some(at) = c.signed_at.as_deref() {
                                    " on {at} (PHT)"
                                }
                            } else if c.status == "sent" {
                                "Awaiting the client's electronic signature"
                            } else if c.status == "draft" {
                                "Draft, not sent for signature yet"
                            } else {
                                "No electronic signature recorded"
                            }
                        }
                    }
                }
            }
        }
    }
}
