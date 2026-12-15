use dioxus::prelude::*;

use crate::access::use_access;
use crate::hooks::use_auth::use_auth;
use crate::components::avatar::Avatar;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::calendar::{hour_later, CalEvent, CalendarView};
use crate::components::icons::{self, Icon};
use crate::components::lead_board::LeadBoard;
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, CheckField, Notice, SelectField, TextField};
use crate::components::record_detail::RecordDetail;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{
    use_audit_view, use_workspace, CalendarItem, Engagement, Lead, LEAD_STAGES, SCHEDULES, TODAY,
};

fn officers(ws: &crate::state::Workspace) -> Vec<(String, String)> {
    let mut people = vec![("".into(), "Unassigned".into())];
    people.extend(ws.people("case_officer"));
    people
}

/// How many officer faces show before the rest collapse into +N.
const OFFICER_FACES: usize = 4;

struct ActiveOfficer {
    id: String,
    name: String,
}

/// Case officers who still have an open lead on the board.
fn active_officers(leads: &[crate::leads_api::BoardLead]) -> Vec<ActiveOfficer> {
    let mut seen = Vec::new();
    let mut officers = Vec::new();
    for lead in leads {
        if lead.assigned_to.is_empty() || lead.stage == "Converted" || lead.stage == "Lost" {
            continue;
        }
        if seen.iter().any(|id: &String| id == &lead.assigned_to) {
            continue;
        }
        seen.push(lead.assigned_to.clone());
        let name = if lead.assignee_name.is_empty() {
            "Case officer".to_owned()
        } else {
            lead.assignee_name.clone()
        };
        officers.push(ActiveOfficer {
            id: lead.assigned_to.clone(),
            name,
        });
    }
    officers
}

fn local_duplicates(leads: &[crate::leads_api::BoardLead], email: &str, phone: &str) -> Vec<String> {
    let email = email.trim().to_ascii_lowercase();
    let phone = phone.trim().to_owned();
    leads
        .iter()
        .filter(|lead| {
            (!email.is_empty() && lead.email.to_ascii_lowercase() == email)
                || (!phone.is_empty() && lead.phone == phone)
        })
        .map(|lead| lead.lead_no.clone())
        .collect()
}

fn named_options(items: &[&str]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|item| ((*item).to_owned(), (*item).to_owned()))
        .collect()
}

fn schedule_options() -> Vec<(String, String)> {
    let mut rows = vec![("".to_owned(), "No schedule".to_owned())];
    rows.extend(
        SCHEDULES
            .iter()
            .map(|slot| (slot.to_string(), slot.to_string())),
    );
    rows
}

fn lead_matches(lead: &crate::leads_api::BoardLead, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let needle = query.to_ascii_lowercase();
    lead.name().to_ascii_lowercase().contains(&needle)
        || lead.source.to_ascii_lowercase().contains(&needle)
}

#[component]
pub fn SalesLeads() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut board = use_signal(Vec::<crate::leads_api::BoardLead>::new);
    let mut reload = use_signal(|| 0u32);
    let mut saving = use_signal(|| false);
    let mut view = use_signal(|| "Board".to_owned());
    let mut entry_open = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(|| "Website".to_owned());
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut assignee = use_signal(String::new);
    let mut schedule = use_signal(String::new);
    let mut fsw = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let mut mode = use_signal(|| "All".to_owned());
    let mut query = use_signal(String::new);
    let mut officer_filter = use_signal(String::new);
    let mut faces_open = use_signal(|| false);

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_board(&token).await {
                Ok(rows) => board.set(rows),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
        });
    });

    let ws = store.snapshot();
    let loaded = board();
    let entry_officers = officers(&ws);
    let officers = active_officers(&loaded);
    let face_limit = if faces_open() {
        officers.len()
    } else {
        OFFICER_FACES.min(officers.len())
    };
    let hidden_officers = officers.len().saturating_sub(face_limit);
    let needle = query();
    let selected_officer = officer_filter();

    let mut list_leads = loaded.clone();
    if mode() == "Top 50" {
        list_leads.sort_by(|a, b| b.score.cmp(&a.score));
        list_leads.truncate(50);
    } else if mode() == "Assignments" {
        list_leads.retain(|lead| !lead.assigned_to.is_empty());
    } else if mode() == "Engagements" {
        list_leads.clear();
    }
    let rows: Vec<TableRow> = list_leads
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.score.to_string()),
                Cell::text(if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                }),
                Cell::text(String::new()),
                Cell::text("0".to_owned()),
                Cell::badge(lead.stage.clone()),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = list_leads
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.score.to_string(),
                if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                },
                String::new(),
                "0".to_owned(),
                lead.stage.clone(),
            ]
        })
        .collect();
    let can_add = access.sales;
    let sources = crate::leads_api::source_options();
    let interests = named_options(&[
        "Student Visa",
        "Tourist Visa",
        "Work Permit",
        "Study Program",
        "Permanent Residence",
    ]);
    let slots = schedule_options();

    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "Leads" }
                    p { class: "page-sub",
                        if view() == "Board" {
                            "Drag a card to change its stage."
                        } else {
                            "Listings, assignments, engagements, and the top 50 by score."
                        }
                    }
                }
                FilterBar {
                    options: vec!["Board".into(), "List".into()],
                    current: view(),
                    on_pick: move |value| view.set(value),
                }
            }

            if view() == "Board" {
                div { class: "lead-board-tools",
                    div { class: "lead-board-search",
                        span { class: "lead-board-search-icon",
                            Icon { svg: icons::SEARCH, size: 16 }
                        }
                        input {
                            r#type: "search",
                            placeholder: "Search leads",
                            aria_label: "Search leads by name, interest, or source",
                            value: "{needle}",
                            oninput: move |event: FormEvent| query.set(event.value()),
                        }
                    }
                    if !officers.is_empty() {
                        div { class: "officer-stack", aria_label: "Case officers working open leads",
                            for (index, officer) in officers.iter().take(face_limit).enumerate() {
                                button {
                                    key: "{officer.id}",
                                    r#type: "button",
                                    class: if selected_officer == officer.id { "officer-stack-btn is-active" } else { "officer-stack-btn" },
                                    title: "{officer.name}",
                                    aria_label: "Show leads for {officer.name}",
                                    aria_pressed: selected_officer == officer.id,
                                    onclick: {
                                        let id = officer.id.clone();
                                        move |_| {
                                            if officer_filter() == id {
                                                officer_filter.set(String::new());
                                            } else {
                                                officer_filter.set(id.clone());
                                            }
                                        }
                                    },
                                    Avatar { name: officer.name.clone(), index }
                                }
                            }
                            if hidden_officers > 0 {
                                button {
                                    r#type: "button",
                                    class: "officer-stack-more",
                                    title: "Show every case officer",
                                    aria_label: "{hidden_officers} more case officers",
                                    onclick: move |_| faces_open.set(true),
                                    "+{hidden_officers}"
                                }
                            }
                        }
                    }
                }
                {
                    let shown: Vec<_> = loaded
                        .iter()
                        .filter(|lead| selected_officer.is_empty() || lead.assigned_to == selected_officer)
                        .filter(|lead| lead_matches(lead, &needle))
                        .cloned()
                        .collect();
                    rsx! {
                        LeadBoard {
                            leads: shown,
                            on_open: move |id: String| {
                                nav.push(Route::SalesLead { id });
                            },
                            on_error: move |message: String| {
                                tone.set("error");
                                notice.set(message);
                            },
                        }
                    }
                }
            } else {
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
                    on_pick: move |value| mode.set(value),
                }
                RecordTable {
                    columns: vec!["Name".into(), "Score".into(), "Officer".into(), "Schedule".into(), "Engagements".into(), "Stage".into()],
                    rows,
                    on_open: move |id: String| { nav.push(Route::SalesLead { id }); },
                }
            }
            if can_add && !entry_open() && !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if can_add {
                button {
                    class: "lead-fab",
                    r#type: "button",
                    aria_label: "Add lead",
                    title: "Add lead",
                    onclick: move |_| {
                        notice.set(String::new());
                        force.set(false);
                        entry_open.set(true);
                    },
                    "+"
                }
            }
            if can_add && entry_open() {
                div {
                    class: "lead-modal-scrim",
                    onclick: move |_| {
                        entry_open.set(false);
                        force.set(false);
                        if tone() != "ok" {
                            notice.set(String::new());
                        }
                    },
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Escape {
                            event.prevent_default();
                            entry_open.set(false);
                            force.set(false);
                            if tone() != "ok" {
                                notice.set(String::new());
                            }
                        }
                    },
                    div {
                        class: "lead-modal",
                        role: "dialog",
                        aria_modal: "true",
                        aria_labelledby: "lead-entry-title",
                        tabindex: "-1",
                        autofocus: true,
                        onclick: move |event: MouseEvent| event.stop_propagation(),
                        div { class: "lead-modal-head",
                            h2 { id: "lead-entry-title", "New lead" }
                        }
                        if !notice().is_empty() {
                            Notice { tone: tone(), text: notice() }
                        }
                        div { class: "portal-form",
                            TextField { label: "First name".to_owned(), value: first(), on_input: move |value| first.set(value) }
                            TextField { label: "Last name".to_owned(), value: last(), on_input: move |value| last.set(value) }
                            TextField {
                                label: "Email".to_owned(),
                                value: email(),
                                on_input: move |value| {
                                    force.set(false);
                                    email.set(value);
                                },
                            }
                            TextField {
                                label: "Phone".to_owned(),
                                value: phone(),
                                on_input: move |value| {
                                    force.set(false);
                                    phone.set(value);
                                },
                            }
                            SelectField { label: "Source".to_owned(), value: source(), options: sources.clone(), on_input: move |value| source.set(value) }
                            SelectField { label: "Interest".to_owned(), value: interest(), options: interests.clone(), on_input: move |value| interest.set(value) }
                            SelectField { label: "Case officer".to_owned(), value: assignee(), options: entry_officers.clone(), on_input: move |value| assignee.set(value) }
                            SelectField { label: "Schedule".to_owned(), value: schedule(), options: slots.clone(), on_input: move |value| schedule.set(value) }
                            CheckField { label: "FSW lead".to_owned(), checked: fsw(), on_change: move |value| fsw.set(value) }
                        }
                        div { class: "portal-inline lead-modal-actions",
                            PrimaryButton {
                                disabled: saving(),
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    let dupes = local_duplicates(&board(), &email(), &phone());
                                    if !dupes.is_empty() && !force() {
                                        force.set(true);
                                        tone.set("warn");
                                        notice.set(format!(
                                            "Possible duplicate: {}. Press Create again to save it anyway.",
                                            dupes.join(", ")
                                        ));
                                        return;
                                    }
                                    if first().trim().is_empty() || last().trim().is_empty() || email().trim().is_empty() {
                                        tone.set("error");
                                        notice.set("First name, last name, and email are required.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        tone.set("error");
                                        notice.set("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    let assigned = assignee();
                                    let body = serde_json::json!({
                                        "first_name": first().trim(),
                                        "last_name": last().trim(),
                                        "email": email().trim(),
                                        "phone": phone().trim(),
                                        "source": source(),
                                        "is_fsw": fsw(),
                                        "assigned_to": if crate::leads_api::is_staff_id(&assigned) { assigned } else { String::new() },
                                        "confirm_duplicate": force(),
                                    });
                                    saving.set(true);
                                    spawn(async move {
                                        match crate::leads_api::create_lead(&token, body).await {
                                            Ok(_) => {
                                                entry_open.set(false);
                                                force.set(false);
                                                tone.set("ok");
                                                notice.set("Lead saved.".to_owned());
                                                first.set(String::new());
                                                last.set(String::new());
                                                email.set(String::new());
                                                phone.set(String::new());
                                                source.set("Website".to_owned());
                                                interest.set("Student Visa".to_owned());
                                                assignee.set(String::new());
                                                schedule.set(String::new());
                                                fsw.set(false);
                                                reload.with_mut(|tick| *tick += 1);
                                                counts.bump();
                                            }
                                            Err(error) => {
                                                if error.status == 409 {
                                                    force.set(true);
                                                    tone.set("warn");
                                                } else {
                                                    tone.set("error");
                                                }
                                                notice.set(error.message);
                                            }
                                        }
                                        saving.set(false);
                                    });
                                },
                                "Create lead"
                            }
                            SecondaryButton {
                                onclick: move |_| {
                                    entry_open.set(false);
                                    force.set(false);
                                    if tone() != "ok" {
                                        notice.set(String::new());
                                    }
                                },
                                "Cancel"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn SalesLead(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    use_audit_view(format!("sales lead {id}"));
    let mut remote = use_signal(|| None::<crate::leads_api::LeadRecord>);
    let mut missing = use_signal(|| false);
    let mut saving = use_signal(|| false);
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
        let ws = store.peek_clone();
        if let Some(lead) = ws.leads.iter().find(|lead| lead.id == id) {
            schedule.set(lead.schedule.clone());
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            missing.set(true);
            return;
        };
        let id = id.clone();
        spawn(async move {
            match crate::leads_api::get_lead(&token, &id).await {
                Ok(row) => {
                    let assigned = row.assigned_to.clone().unwrap_or_default();
                    officer.set(assigned.clone());
                    next_officer.set(assigned);
                    remote.set(Some(row));
                    missing.set(false);
                }
                Err(_) => missing.set(true),
            }
        });
    }));

    let ws = store.snapshot();
    let remote_lead = remote();
    let local = ws.leads.iter().find(|lead| lead.id == record_id()).cloned();
    if remote_lead.is_none() && local.is_none() {
        if missing() {
            return rsx! { p { class: "page-sub", "Lead not found." } };
        }
        return rsx! { p { class: "page-sub", "Loading lead." } };
    }
    let lead = local.clone().unwrap_or_else(|| Lead {
        id: record_id(),
        first_name: remote_lead.as_ref().map(|row| row.first_name.clone()).unwrap_or_default(),
        last_name: remote_lead.as_ref().map(|row| row.last_name.clone()).unwrap_or_default(),
        email: remote_lead.as_ref().map(|row| row.email.clone()).unwrap_or_default(),
        phone: remote_lead.as_ref().map(|row| row.phone.clone()).unwrap_or_default(),
        source: remote_lead.as_ref().map(|row| row.source.clone()).unwrap_or_default(),
        interest: String::new(),
        stage: remote_lead.as_ref().map(|row| row.stage.clone()).unwrap_or_else(|| "New".to_owned()),
        fsw: remote_lead.as_ref().is_some_and(|row| row.is_fsw),
        form_id: None,
        assigned_to: remote_lead.as_ref().and_then(|row| row.assigned_to.clone()).unwrap_or_default(),
        schedule: schedule(),
        score: remote_lead.as_ref().map(|row| row.score.max(0) as u32).unwrap_or(0),
        client_id: None,
        comments: Vec::new(),
        history: Vec::new(),
        engagements: Vec::new(),
        created_on: remote_lead.as_ref().map(|row| row.created_at.clone()).unwrap_or_default(),
    });
    let title = remote_lead.as_ref().map(|row| row.name()).unwrap_or_else(|| lead.name());
    let stage_label = remote_lead.as_ref().map(|row| row.stage.clone()).unwrap_or_else(|| lead.stage.clone());
    let score_label = remote_lead.as_ref().map(|row| row.score).unwrap_or(lead.score as i32);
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
            SecondaryButton {
                disabled: saving(),
                onclick: move |_| {
                    if saving() {
                        return;
                    }
                    let Some(token) = auth.session().map(|session| session.access_token) else {
                        tone.set("error");
                        notice.set("Sign in to continue.".to_owned());
                        return;
                    };
                    let id = record_id();
                    saving.set(true);
                    spawn(async move {
                        match crate::leads_api::delete_lead(&token, &id).await {
                            Ok(()) => {
                                counts.bump();
                                nav.push(Route::SalesLeads {});
                            }
                            Err(error) => {
                                tone.set("error");
                                notice.set(error.message);
                                saving.set(false);
                            }
                        }
                    });
                },
                "Delete lead"
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordDetail { title: title,
                p { class: "page-sub", "{stage_label} · score {score_label}" }
                if let Some(client_id) = lead.client_id.clone() {
                    p { "Client folio {client_id}" }
                }
                div { class: "portal-form",
                    SelectField { label: "Schedule".to_owned(), value: schedule(), options: slots, on_input: move |v| schedule.set(v) }
                    SelectField { label: "Officer".to_owned(), value: officer(), options: people.clone(), on_input: move |v| officer.set(v) }
                }
                SecondaryButton {
                    disabled: saving(),
                    onclick: move |_| {
                        if saving() {
                            return;
                        }
                        let id = record_id();
                        let chosen = officer();
                        store.update({
                            let id = id.clone();
                            move |ws| {
                                if let Some(row) = ws.leads.iter_mut().find(|lead| lead.id == id) {
                                    row.schedule = schedule();
                                }
                            }
                        });
                        if !chosen.is_empty() && !crate::leads_api::is_staff_id(&chosen) {
                            tone.set("error");
                            notice.set("That officer is not on this branch.".to_owned());
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let assigned = if chosen.is_empty() {
                            serde_json::Value::Null
                        } else {
                            serde_json::Value::String(chosen)
                        };
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::patch_lead(
                                &token,
                                &id,
                                serde_json::json!({ "assigned_to": assigned }),
                            )
                            .await
                            {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Officer saved.".to_owned());
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                }
                            }
                            saving.set(false);
                        });
                    },
                    "Save officer"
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
    let staff_id = use_auth()
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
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
        .filter(|item| item.officer == staff_id)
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
                officer: item.officer.clone(),
            }
        })
        .collect();

    rsx! {
        CalendarView {
            events,
            roster: Vec::new(),
            composer_open,
            notices: Vec::new(),
            officers: Vec::new(),
            on_mark_absent: move |_: (String, String)| {},
            on_clear_absent: move |_: (String, String)| {},
            on_focus: move |_| {},
            on_open: move |slot: Option<(String, String)>| {
                notice.set(String::new());
                if let Some((next_date, next_start)) = slot {
                    date.set(next_date);
                    start.set(next_start.clone());
                    end.set(hour_later(&next_start));
                }
            },
            div { class: "cal-form",
                p { class: "cal-hint", "A booking is refused when that officer already has an overlapping slot." }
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
    let staff_id = use_auth()
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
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
            .filter(|item| item.officer == staff_id)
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
