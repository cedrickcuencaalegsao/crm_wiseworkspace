use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{use_audit_view, use_workspace, Document, TODAY};

fn doc_officers(ws: &crate::state::Workspace) -> Vec<(String, String)> {
    let mut people = vec![("".into(), "Unassigned".into())];
    people.extend(ws.people("documentation_officer"));
    people
}

#[component]
pub fn DocumentationClients() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let mut tab = use_signal(|| "Clients".to_owned());
    let auth = crate::hooks::use_auth::use_auth();
    let mut live_contracts = use_signal(Vec::<crate::contracts_api::StaffContract>::new);
    let mut contracts_error = use_signal(String::new);
    let contracts_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let Some(token) = contracts_token.clone() else {
            return;
        };
        spawn(async move {
            match crate::contracts_api::list_contracts(&token, None).await {
                Ok(rows) => live_contracts.set(rows),
                Err(err) => contracts_error.set(err.message),
            }
        });
    });
    let rows: Vec<TableRow> = match tab().as_str() {
        "Proposals" => ws
            .proposals
            .iter()
            .map(|p| TableRow {
                id: p.client_id.clone(),
                cells: vec![
                    Cell::text(ws.client_name(&p.client_id)),
                    Cell::text(p.title.clone()),
                    Cell::badge(p.status.clone()),
                ],
            })
            .collect(),
        "Contracts" => live_contracts()
            .iter()
            .map(|c| TableRow {
                id: c.client_id.clone(),
                cells: vec![
                    Cell::text(c.client_name.clone()),
                    Cell::text(format!("{} · {}", c.contract_no, crate::state::contract_label(&c.kind))),
                    Cell::badge(c.status.clone()),
                    Cell::text(if c.signature_count > 0 {
                        format!("Signed by {}", c.signer_name.clone().unwrap_or_else(|| "client".to_owned()))
                    } else if c.status == "sent" {
                        "Awaiting signature".to_owned()
                    } else {
                        "—".to_owned()
                    }),
                ],
            })
            .collect(),
        _ => ws
            .clients
            .iter()
            .map(|c| TableRow {
                id: c.id.clone(),
                cells: vec![
                    Cell::text(c.name.clone()),
                    Cell::text(ws.staff_name(&c.admission_officer)),
                    Cell::text(ws.staff_name(&c.processing_officer)),
                    Cell::badge(c.stage.clone()),
                    Cell::text(if c.endorsed_documentation {
                        "Endorsed"
                    } else {
                        "—"
                    }),
                ],
            })
            .collect(),
    };
    let columns = match tab().as_str() {
        "Proposals" => vec!["Client".into(), "Proposal".into(), "Status".into()],
        "Contracts" => vec!["Client".into(), "Contract".into(), "Status".into(), "E-signature".into()],
        _ => vec![
            "Client".into(),
            "Admission".into(),
            "Processing".into(),
            "Stage".into(),
            "Handoff".into(),
        ],
    };
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Documentation clients" }
                p { class: "page-sub", "Assign officers, and look up clients, proposals, and contracts." }
            }
            FilterBar {
                options: vec!["Clients".into(), "Proposals".into(), "Contracts".into()],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            if tab() == "Contracts" && !contracts_error().is_empty() {
                p { class: "page-sub", "{contracts_error}" }
            }
            RecordTable {
                columns,
                rows,
                on_open: move |id: String| { nav.push(Route::DocumentationClient { id }); },
            }
        }
    }
}

#[component]
pub fn DocumentationClient(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    use_audit_view(format!("documentation client {id}"));
    let mut loaded = use_signal(String::new);
    let mut admission = use_signal(String::new);
    let mut processing = use_signal(String::new);
    let mut note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let record_id = use_signal(|| id.clone());
    use_effect(use_reactive!(|id| {
        if loaded.peek().as_str() == id.as_str() {
            return;
        }
        let ws = store.peek_clone();
        if let Some(client) = ws.clients.iter().find(|c| c.id == id) {
            admission.set(client.admission_officer.clone());
            processing.set(client.processing_officer.clone());
        }
        loaded.set(id.clone());
    }));
    let ws = store.snapshot();
    let Some(client) = ws.clients.iter().find(|c| c.id == record_id()).cloned() else {
        return rsx! { p { class: "page-sub", "Client not found." } };
    };
    let people = doc_officers(&ws);
    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::DocumentationClients {}); }, "Back" }
            h1 { class: "page-title", "{client.name}" }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "portal-form",
                SelectField { label: "Admission officer".to_owned(), value: admission(), options: people.clone(), on_input: move |v| admission.set(v) }
                SelectField { label: "Processing officer".to_owned(), value: processing(), options: people, on_input: move |v| processing.set(v) }
            }
            PrimaryButton {
                onclick: move |_| {
                    let id = record_id();
                    store.update(move |ws| {
                        if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                            row.admission_officer = admission();
                            row.processing_officer = processing();
                        }
                        ws.audit("changed", &format!("assigned officers for {id}"));
                    });
                    notice.set("Officers saved.".into());
                },
                "Save assignment"
            }
            h3 { class: "card-title", "Notes" }
            ul {
                for item in client.notes.iter() {
                    li { key: "{item.id}", "{item.at} · {item.author}: {item.body}" }
                }
            }
            AreaField { label: "Note".to_owned(), value: note(), on_input: move |v| note.set(v) }
            SecondaryButton {
                onclick: move |_| {
                    let id = record_id();
                    store.update(move |ws| {
                        let nid = ws.alloc("CN");
                        if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                            row.notes.insert(0, crate::state::Comment {
                                id: nid,
                                author: "You".into(),
                                body: note(),
                                at: TODAY.into(),
                            });
                        }
                        ws.audit("changed", &format!("note on {id}"));
                    });
                    note.set(String::new());
                },
                "Add note"
            }
        }
    }
}

#[component]
pub fn DocumentationDocuments() -> Element {
    let lookups = crate::lookups::use_lookups();
    let store = use_workspace();
    let ws = store.snapshot();
    let mut client_id = use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut name = use_signal(|| "passport.pdf".to_owned());
    let mut kind = use_signal(|| "passport".to_owned());
    let mut expires = use_signal(|| "2027-01-15".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let clients: Vec<(String, String)> = ws
        .clients
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let kinds = lookups.read().choices("document_kind");
    let rows: Vec<TableRow> = ws
        .documents
        .iter()
        .map(|d| TableRow {
            id: d.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&d.client_id)),
                Cell::text(d.name.clone()),
                Cell::text(d.kind.clone()),
                Cell::text(d.expires.clone()),
                Cell::badge(d.status.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Documents" }
                p { class: "page-sub", "Upload walks compress, then encrypt, then store. Download writes an access log and a watermarked expiring link." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "card",
                div { class: "portal-form",
                    SelectField { label: "Client".to_owned(), value: client_id(), options: clients, on_input: move |v| client_id.set(v) }
                    TextField { label: "File name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                    SelectField { label: "Type".to_owned(), value: kind(), options: kinds, on_input: move |v| kind.set(v) }
                    TextField { label: "Expires".to_owned(), value: expires(), on_input: move |v| expires.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        store.update(|ws| {
                            let id = ws.alloc("DC");
                            ws.documents.insert(0, Document {
                                id,
                                client_id: client_id(),
                                name: name(),
                                kind: kind(),
                                expires: expires(),
                                status: "compressing".into(),
                                access: Vec::new(),
                            });
                            ws.audit("changed", "started a document upload");
                        });
                        tone.set("ok");
                        notice.set("Upload started at compress.".into());
                    },
                    "Start upload"
                }
            }
            RecordTable {
                columns: vec!["Client".into(), "File".into(), "Type".into(), "Expires".into(), "Status".into()],
                rows,
                on_open: move |id: String| {
                    let result = store.update(|ws| ws.advance_document(&id));
                    match result {
                        Ok(status) if status == "stored" => {
                            tone.set("ok");
                            notice.set("Stored. You can download a watermarked link.".into());
                        }
                        Ok(status) => {
                            tone.set("ok");
                            notice.set(format!("Now {status}."));
                        }
                        Err(err) => {
                            tone.set("error");
                            notice.set(err);
                        }
                    }
                },
            }
            p { class: "page-sub", "Open a row to move it to the next step. When it is stored, use Download on the reminders page or the button below." }
            SecondaryButton {
                onclick: move |_| {
                    let id = ws.documents.first().map(|d| d.id.clone()).unwrap_or_default();
                    match store.update(|ws| ws.download_document(&id)) {
                        Ok(msg) => { tone.set("ok"); notice.set(msg); }
                        Err(err) => { tone.set("error"); notice.set(err); }
                    }
                },
                "Download latest stored file"
            }
        }
    }
}

#[component]
pub fn DocumentationStages() -> Element {
    let lookups = crate::lookups::use_lookups();
    let store = use_workspace();
    let ws = store.snapshot();
    let stages: Vec<String> = lookups.read().client_stage_names();
    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "page-header",
                h1 { class: "page-title", "Progress" }
                p { class: "page-sub", "Client stages from intake through completion." }
            }
            div { class: "kanban lead-kanban",
                for stage in stages.iter() {
                    div { key: "{stage}", class: "kanban-col", "data-stage": "{stage.to_ascii_lowercase()}",
                        div { class: "kanban-col-head",
                            div { class: "kanban-col-title",
                                span { class: "kanban-col-dot", "aria-hidden": "true" }
                                strong { "{stage}" }
                                span { class: "kanban-col-count", "{ws.clients.iter().filter(|c| c.stage == *stage).count()}" }
                            }
                        }
                        for client in ws.clients.iter().filter(|c| c.stage == *stage).take(8) {
                            div { key: "{client.id}", class: "kanban-card lead-card",
                                span { "{client.name}" }
                                select {
                                    value: "{client.stage}",
                                    onchange: {
                                        let id = client.id.clone();
                                        move |e: FormEvent| {
                                            let stage = e.value();
                                            let id = id.clone();
                                            store.update(move |ws| {
                                                if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                                                    row.stage = stage;
                                                }
                                                ws.audit("changed", &format!("stage {id}"));
                                            });
                                        }
                                    },
                                    for option in stages.iter() {
                                        option { key: "{client.id}-{option}", value: "{option}", "{option}" }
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

#[component]
pub fn DocumentationReminders() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut notice = use_signal(String::new);
    let rows: Vec<TableRow> = ws
        .documents
        .iter()
        .filter(|d| {
            matches!(d.kind.as_str(), "passport" | "permit" | "test")
                && d.expires.as_str() <= "2027-03-01"
        })
        .map(|d| TableRow {
            id: d.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&d.client_id)),
                Cell::text(d.kind.clone()),
                Cell::text(d.name.clone()),
                Cell::text(d.expires.clone()),
                Cell::badge(if d.expires.as_str() < TODAY {
                    "expired"
                } else {
                    "expiring"
                }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Expiry and deadlines" }
                p { class: "page-sub", "Passports, permits, and test results that are expired or due soon. Open a row to add a deadline reminder and record a download." }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            RecordTable {
                columns: vec!["Client".into(), "Type".into(), "File".into(), "Expires".into(), "Alert".into()],
                rows,
                on_open: move |id: String| {
                    let message = store.update(|ws| {
                        let Some(doc) = ws.documents.iter().find(|d| d.id == id).cloned() else {
                            return "Document not found.".to_owned();
                        };
                        ws.add_task(
                            format!("Application deadline for {}", doc.name),
                            "team",
                            "client",
                            &doc.client_id,
                            &doc.expires,
                            "ST-0006",
                            "deadline",
                        );
                        ws.download_document(&id).unwrap_or_else(|err| err)
                    });
                    notice.set(message);
                },
            }
        }
    }
}
