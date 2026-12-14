use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::calendar::{hour_later, CalEvent, CalendarView};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_detail::RecordDetail;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{use_audit_view, use_workspace, CalendarItem, Engagement, LEAD_STAGES, TODAY};

fn officers(ws: &crate::state::Workspace) -> Vec<(String, String)> {
    let mut people = vec![("".into(), "Unassigned".into())];
    people.extend(ws.people("case_officer"));
    people
}

#[component]
pub fn SalesLeads() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let mut mode = use_signal(|| "All".to_owned());
    let mut leads: Vec<_> = ws.leads.clone();
    if mode() == "Top 50" {
        leads.sort_by(|a, b| b.score.cmp(&a.score));
        leads.truncate(50);
    } else if mode() == "Assignments" {
        leads.retain(|l| !l.assigned_to.is_empty());
    } else if mode() == "Engagements" {
        leads.retain(|l| !l.engagements.is_empty());
    }
    let rows: Vec<TableRow> = leads
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.score.to_string()),
                Cell::text(ws.staff_name(&lead.assigned_to)),
                Cell::text(lead.schedule.clone()),
                Cell::text(lead.engagements.len().to_string()),
                Cell::badge(lead.stage.clone()),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = leads
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.score.to_string(),
                ws.staff_name(&lead.assigned_to),
                lead.schedule.clone(),
                lead.stage.clone(),
            ]
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Sales leads".to_owned(),
                subtitle: "Listings, assignments, engagements, and the top 50 by score.".to_owned(),
                export_name: "sales-leads".to_owned(),
                export_headers: vec!["Name".into(), "Score".into(), "Officer".into(), "Schedule".into(), "Engagements".into(), "Stage".into()],
                export_rows,
            }
            FilterBar {
                options: vec!["All".into(), "Assignments".into(), "Engagements".into(), "Top 50".into()],
                current: mode(),
                on_pick: move |v| mode.set(v),
            }
            RecordTable {
                columns: vec!["Name".into(), "Score".into(), "Officer".into(), "Schedule".into(), "Engagements".into(), "Stage".into()],
                rows,
                on_open: move |id: String| { nav.push(Route::SalesLead { id }); },
            }
        }
    }
}

#[component]
pub fn SalesLead(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    use_audit_view(format!("sales lead {id}"));
    let mut loaded = use_signal(String::new);
    let mut schedule = use_signal(String::new);
    let mut officer = use_signal(String::new);
    let mut next_officer = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut kind = use_signal(|| "call".to_owned());
    let mut note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let record_id = use_signal(|| id.clone());

    use_effect(use_reactive!(|id| {
        if loaded.peek().as_str() == id.as_str() {
            return;
        }
        let ws = store.peek_clone();
        if let Some(lead) = ws.leads.iter().find(|l| l.id == id) {
            schedule.set(lead.schedule.clone());
            officer.set(lead.assigned_to.clone());
            next_officer.set(lead.assigned_to.clone());
        }
        loaded.set(id.clone());
    }));

    let ws = store.snapshot();
    let Some(lead) = ws.leads.iter().find(|l| l.id == record_id()).cloned() else {
        return rsx! { p { class: "page-sub", "Lead not found." } };
    };
    let people = officers(&ws);
    let kinds = vec![
        ("call".into(), "Call".into()),
        ("meeting".into(), "Meeting".into()),
        ("email".into(), "Email".into()),
    ];
    let slots: Vec<(String, String)> = crate::state::SCHEDULES
        .iter()
        .map(|s| (s.to_string(), s.to_string()))
        .collect();

    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::SalesLeads {}); }, "Back to leads" }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordDetail { title: lead.name(),
                p { class: "page-sub", "{lead.interest} · {lead.stage} · score {lead.score}" }
                if let Some(client_id) = lead.client_id.clone() {
                    p { "Client folio {client_id}" }
                }
                div { class: "portal-form",
                    SelectField { label: "Schedule".to_owned(), value: schedule(), options: slots, on_input: move |v| schedule.set(v) }
                    SelectField { label: "Officer".to_owned(), value: officer(), options: people.clone(), on_input: move |v| officer.set(v) }
                }
                SecondaryButton {
                    onclick: move |_| {
                        let id = record_id();
                        store.update(move |ws| {
                            if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                row.schedule = schedule();
                                row.assigned_to = officer();
                            }
                            ws.audit("changed", &format!("scheduled lead {id}"));
                        });
                        tone.set("ok");
                        notice.set("Schedule saved.".to_owned());
                    },
                    "Save schedule"
                }
                if access.sales_manager {
                    h3 { class: "card-title", "Reassign" }
                    div { class: "portal-form",
                        SelectField { label: "New officer".to_owned(), value: next_officer(), options: people, on_input: move |v| next_officer.set(v) }
                        TextField { label: "Reason".to_owned(), value: reason(), on_input: move |v| reason.set(v) }
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let id = record_id();
                            store.update(move |ws| {
                                let from = ws.leads.iter().find(|l| l.id == id).map(|l| l.assigned_to.clone()).unwrap_or_default();
                                let hist = ws.alloc("RH");
                                if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                    row.history.insert(0, crate::state::Reassignment {
                                        id: hist,
                                        from_officer: from,
                                        to_officer: next_officer(),
                                        reason: reason(),
                                        at: TODAY.into(),
                                    });
                                    row.assigned_to = next_officer();
                                }
                                ws.audit("changed", &format!("reassigned lead {id}"));
                            });
                            notice.set("Lead reassigned.".to_owned());
                        },
                        "Reassign"
                    }
                }
                h3 { class: "card-title", "Engagements" }
                ul {
                    for item in lead.engagements.iter() {
                        li { key: "{item.id}", "{item.at} · {item.kind} · {item.by}: {item.note}" }
                    }
                }
                div { class: "portal-form",
                    SelectField { label: "Kind".to_owned(), value: kind(), options: kinds, on_input: move |v| kind.set(v) }
                    AreaField { label: "Note".to_owned(), value: note(), on_input: move |v| note.set(v) }
                }
                SecondaryButton {
                    onclick: move |_| {
                        let id = record_id();
                        store.update(move |ws| {
                            let eid = ws.alloc("EG");
                            if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                row.engagements.insert(0, Engagement {
                                    id: eid,
                                    kind: kind(),
                                    note: note(),
                                    at: TODAY.into(),
                                    by: "You".into(),
                                });
                            }
                            ws.audit("changed", &format!("engagement on lead {id}"));
                        });
                        note.set(String::new());
                        notice.set("Engagement added.".to_owned());
                    },
                    "Add engagement"
                }
                PrimaryButton {
                    onclick: move |_| {
                        let id = record_id();
                        let result = store.update(|ws| ws.convert_lead(&id));
                        match result {
                            Ok(client_id) => {
                                tone.set("ok");
                                notice.set(format!("Converted to client {client_id}."));
                                nav.push(Route::SalesClient { id: client_id });
                            }
                            Err(err) => {
                                tone.set("error");
                                notice.set(err);
                            }
                        }
                    },
                    "Convert to client folio"
                }
            }
        }
    }
}

#[component]
pub fn SalesPipeline() -> Element {
    let store = use_workspace();
    let mut board = use_signal(|| "Leads".to_owned());
    let ws = store.snapshot();
    let lead_stages: Vec<String> = LEAD_STAGES.iter().map(|s| s.to_string()).collect();
    let client_stages: Vec<String> = crate::state::CLIENT_STAGES
        .iter()
        .map(|s| s.to_string())
        .collect();

    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Pipeline" }
                p { class: "page-sub", "Move a card to update its stage." }
            }
            FilterBar {
                options: vec!["Leads".into(), "Clients".into()],
                current: board(),
                on_pick: move |v| board.set(v),
            }
            if board() == "Leads" {
                div { class: "kanban",
                    for stage in lead_stages.iter() {
                        div { key: "{stage}", class: "kanban-col",
                            strong { "{stage}" }
                            for lead in ws.leads.iter().filter(|l| l.stage == *stage) {
                                div { key: "{lead.id}", class: "kanban-card",
                                    span { "{lead.name()}" }
                                    select {
                                        value: "{lead.stage}",
                                        onchange: {
                                            let id = lead.id.clone();
                                            move |e: FormEvent| {
                                                let stage = e.value();
                                                let id = id.clone();
                                                store.update(move |ws| {
                                                    if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                                        row.stage = stage;
                                                    }
                                                    ws.audit("changed", &format!("moved lead {id}"));
                                                });
                                            }
                                        },
                                        for option in lead_stages.iter() {
                                            option { key: "{lead.id}-{option}", value: "{option}", "{option}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "kanban",
                    for stage in client_stages.iter() {
                        div { key: "{stage}", class: "kanban-col",
                            strong { "{stage}" }
                            for client in ws.clients.iter().filter(|c| c.stage == *stage) {
                                div { key: "{client.id}", class: "kanban-card",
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
                                                    ws.audit("changed", &format!("moved client {id}"));
                                                });
                                            }
                                        },
                                        for option in client_stages.iter() {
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
}

#[component]
pub fn SalesAppointments() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut title = use_signal(|| "Consultation".to_owned());
    let mut date = use_signal(|| "2026-12-16".to_owned());
    let mut start = use_signal(|| "09:30".to_owned());
    let mut end = use_signal(|| "10:30".to_owned());
    let mut officer = use_signal(|| "ST-0003".to_owned());
    let mut client_id = use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut composer_open = use_signal(|| false);
    let people = officers(&ws);
    let clients: Vec<(String, String)> = ws
        .clients
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let events: Vec<CalEvent> = ws
        .calendar
        .iter()
        .filter(|item| item.kind != "personal" || !item.officer.is_empty())
        .map(|item| {
            let officer_name = if item.officer.is_empty() {
                String::new()
            } else {
                ws.staff_name(&item.officer)
            };
            let client = ws.client_name(&item.client_id);
            let detail = match (officer_name.is_empty(), client.is_empty()) {
                (true, true) => item.kind.clone(),
                (false, true) => officer_name,
                (true, false) => client,
                (false, false) => format!("{officer_name} · {client}"),
            };
            CalEvent {
                id: item.id.clone(),
                title: item.title.clone(),
                date: item.date.clone(),
                start: item.start.clone(),
                end: item.end.clone(),
                detail,
            }
        })
        .collect();

    rsx! {
        CalendarView {
            events,
            composer_open,
            on_open: move |slot: Option<(String, String)>| {
                notice.set(String::new());
                if let Some((next_date, next_start)) = slot {
                    date.set(next_date);
                    start.set(next_start.clone());
                    end.set(hour_later(&next_start));
                }
            },
            div { class: "cal-form",
                p { class: "cal-hint", "A booking is refused when that officer already has an overlapping slot. Ava Santos is booked 09:00–10:00 on 16 Dec 2026." }
                if !notice().is_empty() {
                    Notice { tone: tone(), text: notice() }
                }
                div { class: "portal-form",
                    TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                    TextField { label: "Date".to_owned(), value: date(), on_input: move |v| date.set(v) }
                    TextField { label: "Start".to_owned(), value: start(), on_input: move |v| start.set(v) }
                    TextField { label: "End".to_owned(), value: end(), on_input: move |v| end.set(v) }
                    SelectField { label: "Officer".to_owned(), value: officer(), options: people, on_input: move |v| officer.set(v) }
                    SelectField { label: "Client".to_owned(), value: client_id(), options: clients, on_input: move |v| client_id.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let id = store.map(|ws| {
                            let mut seq = ws.seq;
                            seq += 1;
                            format!("preview-{seq}")
                        });
                        let item = CalendarItem {
                            id,
                            title: title(),
                            date: date(),
                            start: start(),
                            end: end(),
                            officer: officer(),
                            client_id: client_id(),
                            kind: "team".into(),
                        };
                        match store.update(|ws| {
                            let id = ws.alloc("CA");
                            let mut item = item;
                            item.id = id;
                            ws.book_appointment(item)
                        }) {
                            Ok(()) => {
                                tone.set("ok");
                                notice.set("Appointment booked.".to_owned());
                                composer_open.set(false);
                            }
                            Err(err) => { tone.set("error"); notice.set(err); }
                        }
                    },
                    "Book"
                }
            }
        }
    }
}

#[component]
pub fn SalesFollowUps() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .tasks
        .iter()
        .filter(|t| t.kind == "follow_up" || t.link_kind == "proposal")
        .map(|task| TableRow {
            id: task.id.clone(),
            cells: vec![
                Cell::text(task.title.clone()),
                Cell::text(task.due.clone()),
                Cell::text(task.link_id.clone()),
                Cell::badge(if task.done { "completed" } else { "pending" }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Follow-ups" }
                p { class: "page-sub", "A team task is created when a proposal is marked sent or viewed." }
            }
            RecordTable {
                columns: vec!["Task".into(), "Due".into(), "Proposal".into(), "Status".into()],
                rows,
                empty: "No follow-ups yet. Mark a proposal sent to create one.".to_owned(),
                on_open: move |id: String| {
                    store.update(move |ws| {
                        if let Some(task) = ws.tasks.iter_mut().find(|t| t.id == id) {
                            task.done = !task.done;
                        }
                    });
                },
            }
        }
    }
}

#[component]
pub fn SalesApprovals() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .proposals
        .iter()
        .filter(|p| {
            p.status == "pending" || p.status == "draft" || p.approvals_done < p.approvals_needed
        })
        .map(|p| TableRow {
            id: p.id.clone(),
            cells: vec![
                Cell::text(p.title.clone()),
                Cell::text(ws.client_name(&p.client_id)),
                Cell::text(crate::state::format_money(p.price, &p.currency)),
                Cell::text(format!("{}%", p.discount_pct)),
                Cell::text(format!("{}/{}", p.approvals_done, p.approvals_needed)),
                Cell::badge(p.status.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Approvals" }
                p { class: "page-sub", "Sales managers approve proposals. A 15% discount or a price of PHP 150,000 or more needs a second approval." }
            }
            RecordTable {
                columns: vec!["Proposal".into(), "Client".into(), "Price".into(), "Discount".into(), "Approvals".into(), "Status".into()],
                rows,
                on_open: move |id: String| { nav.push(Route::SalesProposal { id }); },
            }
        }
    }
}

#[component]
pub fn SalesRankings() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut ranks: Vec<(String, usize, usize)> = ws
        .people("case_officer")
        .into_iter()
        .map(|(id, name)| {
            let conversions = ws
                .leads
                .iter()
                .filter(|l| l.assigned_to == id && l.stage == "Converted")
                .count();
            let clients = ws.clients.iter().filter(|c| c.case_officer == id).count();
            (name, conversions, clients)
        })
        .collect();
    ranks.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    let rows: Vec<TableRow> = ranks
        .iter()
        .enumerate()
        .map(|(index, (name, conversions, clients))| TableRow {
            id: name.clone(),
            cells: vec![
                Cell::text((index + 1).to_string()),
                Cell::text(name.clone()),
                Cell::text(conversions.to_string()),
                Cell::text(clients.to_string()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Team rankings".to_owned(),
                subtitle: "Case officers by converted leads, then active clients.".to_owned(),
                export_name: "sales-rankings".to_owned(),
                export_headers: vec!["Rank".into(), "Officer".into(), "Conversions".into(), "Clients".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            RecordTable {
                columns: vec!["Rank".into(), "Officer".into(), "Conversions".into(), "Clients".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn SalesLookups() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut tab = use_signal(|| "Appointments".to_owned());
    let rows = match tab().as_str() {
        "Schools and programs" => ws
            .schools
            .iter()
            .map(|s| TableRow {
                id: s.id.clone(),
                cells: vec![
                    Cell::text(s.school.clone()),
                    Cell::text(s.program.clone()),
                    Cell::text(s.country.clone()),
                ],
            })
            .collect(),
        "Contracts" => ws
            .contracts
            .iter()
            .map(|c| TableRow {
                id: c.id.clone(),
                cells: vec![
                    Cell::text(c.title.clone()),
                    Cell::text(ws.client_name(&c.client_id)),
                    Cell::text(crate::state::contract_label(&c.kind)),
                    Cell::badge(c.status.clone()),
                ],
            })
            .collect(),
        "Payments" => ws
            .payments
            .iter()
            .map(|p| TableRow {
                id: p.id.clone(),
                cells: vec![
                    Cell::text(ws.client_name(&p.client_id)),
                    Cell::text(crate::state::format_money(p.amount, &p.currency)),
                    Cell::text(p.at.clone()),
                    Cell::badge(p.kind.clone()),
                ],
            })
            .collect(),
        _ => ws
            .calendar
            .iter()
            .map(|item| TableRow {
                id: item.id.clone(),
                cells: vec![
                    Cell::text(item.title.clone()),
                    Cell::text(item.date.clone()),
                    Cell::text(ws.staff_name(&item.officer)),
                    Cell::text(ws.client_name(&item.client_id)),
                ],
            })
            .collect(),
    };
    let columns = match tab().as_str() {
        "Schools and programs" => vec!["School".into(), "Program".into(), "Country".into()],
        "Contracts" => vec![
            "Contract".into(),
            "Client".into(),
            "Type".into(),
            "Status".into(),
        ],
        "Payments" => vec![
            "Client".into(),
            "Amount".into(),
            "Date".into(),
            "Kind".into(),
        ],
        _ => vec![
            "Title".into(),
            "Date".into(),
            "Officer".into(),
            "Client".into(),
        ],
    };
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Lookups" }
                p { class: "page-sub", "Appointments, schools and programs, contracts, and payments." }
            }
            FilterBar {
                options: vec!["Appointments".into(), "Schools and programs".into(), "Contracts".into(), "Payments".into()],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            RecordTable { columns, rows, on_open: move |_| {} }
        }
    }
}
