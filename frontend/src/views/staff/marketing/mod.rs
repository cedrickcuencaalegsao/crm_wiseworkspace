use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, CheckField, Notice, SelectField, TextField};
use crate::components::record_detail::RecordDetail;
use crate::components::record_table::{Cell, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{use_audit_view, use_workspace, Lead, SCHEDULES, TODAY};

fn case_officers(ws: &crate::state::Workspace) -> Vec<(String, String)> {
    let mut people = vec![("".to_owned(), "Unassigned".to_owned())];
    people.extend(ws.people("case_officer"));
    people
}

fn schedules() -> Vec<(String, String)> {
    let mut rows = vec![("".to_owned(), "No schedule".to_owned())];
    rows.extend(SCHEDULES.iter().map(|s| (s.to_string(), s.to_string())));
    rows
}

fn lead_rows(ws: &crate::state::Workspace, leads: &[Lead]) -> Vec<TableRow> {
    leads
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.email.clone()),
                Cell::text(lead.phone.clone()),
                Cell::text(lead.source.clone()),
                Cell::text(lead.interest.clone()),
                Cell::text(ws.staff_name(&lead.assigned_to)),
                Cell::text(lead.schedule.clone()),
                Cell::badge(lead.stage.clone()),
                Cell::text(if lead.fsw { "FSW" } else { "—" }),
            ],
        })
        .collect()
}

fn lead_export(leads: &[Lead]) -> Vec<Vec<String>> {
    leads
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.email.clone(),
                lead.phone.clone(),
                lead.source.clone(),
                lead.interest.clone(),
                lead.stage.clone(),
                lead.schedule.clone(),
            ]
        })
        .collect()
}

const LEAD_HEADERS: &[&str] = &[
    "Name", "Email", "Phone", "Source", "Interest", "Officer", "Schedule", "Stage", "FSW",
];

#[component]
pub fn MarketingLeads() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let mut open = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(|| "Website".to_owned());
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut officer = use_signal(String::new);
    let mut schedule = use_signal(|| "Mon 09:00".to_owned());
    let mut fsw = use_signal(|| false);
    let mut csv = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);

    let headers: Vec<String> = LEAD_HEADERS.iter().map(|h| h.to_string()).collect();
    let export_rows = lead_export(&ws.leads);
    let table_rows = lead_rows(&ws, &ws.leads);
    let officers = case_officers(&ws);
    let sources: Vec<(String, String)> = [
        "Facebook", "Website", "Walk-in", "Referral", "Event", "Web form",
    ]
    .into_iter()
    .map(|s| (s.to_owned(), s.to_owned()))
    .collect();
    let interests: Vec<(String, String)> = [
        "Student Visa",
        "Tourist Visa",
        "Work Permit",
        "Study Program",
        "Permanent Residence",
    ]
    .into_iter()
    .map(|s| (s.to_owned(), s.to_owned()))
    .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Leads".to_owned(),
                subtitle: "Add, update, assign, and import leads. Tables show 50 rows at a time.".to_owned(),
                export_name: "marketing-leads".to_owned(),
                export_headers: headers,
                export_rows,
                action_label: "Add lead".to_owned(),
                on_action: move |_| open.set(true),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if open() {
                div { class: "card",
                    h3 { class: "card-title", "New lead" }
                    div { class: "portal-form",
                        TextField { label: "First name".to_owned(), value: first(), on_input: move |v| first.set(v) }
                        TextField { label: "Last name".to_owned(), value: last(), on_input: move |v| last.set(v) }
                        TextField { label: "Email".to_owned(), value: email(), on_input: move |v| { force.set(false); email.set(v); } }
                        TextField { label: "Phone".to_owned(), value: phone(), on_input: move |v| { force.set(false); phone.set(v); } }
                        SelectField { label: "Source".to_owned(), value: source(), options: sources.clone(), on_input: move |v| source.set(v) }
                        SelectField { label: "Interest".to_owned(), value: interest(), options: interests.clone(), on_input: move |v| interest.set(v) }
                        SelectField { label: "Case officer".to_owned(), value: officer(), options: officers.clone(), on_input: move |v| officer.set(v) }
                        SelectField { label: "Schedule".to_owned(), value: schedule(), options: schedules(), on_input: move |v| schedule.set(v) }
                        CheckField { label: "FSW lead".to_owned(), checked: fsw(), on_change: move |v| fsw.set(v) }
                    }
                    div { class: "portal-inline",
                        PrimaryButton {
                            onclick: move |_| {
                                let dupes = store.map(|ws| ws.find_lead_dupes(&email(), &phone(), None));
                                if !dupes.is_empty() && !force() {
                                    force.set(true);
                                    tone.set("warn");
                                    notice.set(format!("Possible duplicate: {}. Press Create again to save it anyway.", dupes.join(", ")));
                                    return;
                                }
                                if first().trim().is_empty() || email().trim().is_empty() {
                                    tone.set("error");
                                    notice.set("First name and email are required.".to_owned());
                                    return;
                                }
                                store.update(|ws| {
                                    let id = ws.alloc("LD");
                                    ws.leads.insert(0, Lead {
                                        id,
                                        first_name: first().trim().to_owned(),
                                        last_name: last().trim().to_owned(),
                                        email: email().trim().to_owned(),
                                        phone: phone().trim().to_owned(),
                                        source: source(),
                                        interest: interest(),
                                        stage: "New".into(),
                                        fsw: fsw(),
                                        form_id: None,
                                        assigned_to: officer(),
                                        schedule: schedule(),
                                        score: 50,
                                        client_id: None,
                                        comments: Vec::new(),
                                        history: Vec::new(),
                                        engagements: Vec::new(),
                                        created_on: TODAY.into(),
                                    });
                                    ws.audit("changed", "created a lead");
                                });
                                open.set(false);
                                force.set(false);
                                tone.set("ok");
                                notice.set("Lead saved.".to_owned());
                                first.set(String::new());
                                last.set(String::new());
                                email.set(String::new());
                                phone.set(String::new());
                            },
                            "Create lead"
                        }
                        SecondaryButton { onclick: move |_| open.set(false), "Cancel" }
                    }
                }
            }
            div { class: "card",
                h3 { class: "card-title", "Import" }
                p { class: "card-desc", "CSV columns: first, last, email, phone, source, interest. Rows that match an email or phone are skipped." }
                AreaField { label: "CSV".to_owned(), value: csv(), on_input: move |v| csv.set(v) }
                PrimaryButton {
                    onclick: move |_| {
                        let (added, skipped) = store.update(|ws| ws.import_leads_csv(&csv()));
                        tone.set("ok");
                        notice.set(format!("Imported {added} leads. Skipped {skipped}."));
                    },
                    "Import CSV"
                }
            }
            RecordTable {
                columns: headers_owned(),
                rows: table_rows,
                empty: "No leads yet.".to_owned(),
                on_open: move |id: String| { nav.push(Route::MarketingLead { id }); },
            }
        }
    }
}

fn headers_owned() -> Vec<String> {
    LEAD_HEADERS.iter().map(|h| h.to_string()).collect()
}

#[component]
pub fn MarketingLead(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    use_audit_view(format!("lead {id}"));
    let mut loaded = use_signal(String::new);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(String::new);
    let mut interest = use_signal(String::new);
    let mut stage = use_signal(String::new);
    let mut officer = use_signal(String::new);
    let mut schedule = use_signal(String::new);
    let mut fsw = use_signal(|| false);
    let mut comment = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut next_officer = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let record_id = use_signal(|| id.clone());

    use_effect(use_reactive!(|id| {
        if loaded.peek().as_str() == id.as_str() {
            return;
        }
        let ws = store.peek_clone();
        if let Some(lead) = ws.leads.iter().find(|l| l.id == id) {
            first.set(lead.first_name.clone());
            last.set(lead.last_name.clone());
            email.set(lead.email.clone());
            phone.set(lead.phone.clone());
            source.set(lead.source.clone());
            interest.set(lead.interest.clone());
            stage.set(lead.stage.clone());
            officer.set(lead.assigned_to.clone());
            schedule.set(lead.schedule.clone());
            fsw.set(lead.fsw);
            next_officer.set(lead.assigned_to.clone());
        }
        loaded.set(id.clone());
    }));

    let ws = store.snapshot();
    let Some(lead) = ws.leads.iter().find(|l| l.id == id).cloned() else {
        return rsx! {
            section { class: "portal-stack",
                h1 { class: "page-title", "Lead not found" }
                button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::MarketingLeads {}); }, "Back to leads" }
            }
        };
    };
    let officers = case_officers(&ws);
    let stages: Vec<(String, String)> = crate::state::LEAD_STAGES
        .iter()
        .map(|s| (s.to_string(), s.to_string()))
        .collect();
    let sources: Vec<(String, String)> = [
        "Facebook", "Website", "Walk-in", "Referral", "Event", "Web form",
    ]
    .into_iter()
    .map(|s| (s.to_owned(), s.to_owned()))
    .collect();

    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::MarketingLeads {}); }, "Back to leads" }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordDetail { title: lead.name(),
                div { class: "portal-form",
                    TextField { label: "First name".to_owned(), value: first(), on_input: move |v| first.set(v) }
                    TextField { label: "Last name".to_owned(), value: last(), on_input: move |v| last.set(v) }
                    TextField { label: "Email".to_owned(), value: email(), on_input: move |v| { force.set(false); email.set(v); } }
                    TextField { label: "Phone".to_owned(), value: phone(), on_input: move |v| { force.set(false); phone.set(v); } }
                    SelectField { label: "Source".to_owned(), value: source(), options: sources, on_input: move |v| source.set(v) }
                    TextField { label: "Interest".to_owned(), value: interest(), on_input: move |v| interest.set(v) }
                    SelectField { label: "Stage".to_owned(), value: stage(), options: stages, on_input: move |v| stage.set(v) }
                    SelectField { label: "Case officer schedule".to_owned(), value: schedule(), options: schedules(), on_input: move |v| schedule.set(v) }
                    CheckField { label: "FSW lead".to_owned(), checked: fsw(), on_change: move |v| fsw.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let current = record_id();
                        let dupes = store.map(|ws| ws.find_lead_dupes(&email(), &phone(), Some(&current)));
                        if !dupes.is_empty() && !force() {
                            force.set(true);
                            tone.set("warn");
                            notice.set(format!("Possible duplicate: {}. Press Save again to keep this record.", dupes.join(", ")));
                            return;
                        }
                        let id = record_id();
                        store.update(move |ws| {
                            if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                row.first_name = first().trim().to_owned();
                                row.last_name = last().trim().to_owned();
                                row.email = email().trim().to_owned();
                                row.phone = phone().trim().to_owned();
                                row.source = source();
                                row.interest = interest();
                                row.stage = stage();
                                row.schedule = schedule();
                                row.fsw = fsw();
                            }
                            ws.audit("changed", &format!("updated lead {id}"));
                        });
                        tone.set("ok");
                        notice.set("Lead updated.".to_owned());
                    },
                    "Save"
                }
                h3 { class: "card-title", "Assign" }
                div { class: "portal-form",
                    SelectField { label: "Case officer".to_owned(), value: officer(), options: officers.clone(), on_input: move |v| officer.set(v) }
                }
                SecondaryButton {
                    onclick: move |_| {
                        let id = record_id();
                        store.update(move |ws| {
                            if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                row.assigned_to = officer();
                            }
                            ws.audit("changed", &format!("assigned lead {id}"));
                        });
                        tone.set("ok");
                        notice.set("Assignment saved.".to_owned());
                    },
                    "Save assignment"
                }
                h3 { class: "card-title", "Reassign" }
                div { class: "portal-form",
                    SelectField { label: "New officer".to_owned(), value: next_officer(), options: officers, on_input: move |v| next_officer.set(v) }
                    TextField { label: "Reason".to_owned(), value: reason(), on_input: move |v| reason.set(v) }
                }
                SecondaryButton {
                    onclick: move |_| {
                        if reason().trim().is_empty() {
                            tone.set("error");
                            notice.set("Add a reason for the reassignment.".to_owned());
                            return;
                        }
                        let id = record_id();
                        store.update(move |ws| {
                            let from = ws.leads.iter().find(|l| l.id == id).map(|l| l.assigned_to.clone()).unwrap_or_default();
                            let hist_id = ws.alloc("RH");
                            if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                row.history.insert(0, crate::state::Reassignment {
                                    id: hist_id,
                                    from_officer: from,
                                    to_officer: next_officer(),
                                    reason: reason().trim().to_owned(),
                                    at: TODAY.into(),
                                });
                                row.assigned_to = next_officer();
                            }
                            ws.audit("changed", &format!("reassigned lead {id}"));
                        });
                        reason.set(String::new());
                        tone.set("ok");
                        notice.set("Lead reassigned.".to_owned());
                    },
                    "Reassign"
                }
                if !lead.history.is_empty() {
                    ul {
                        for item in lead.history.iter() {
                            li { key: "{item.id}",
                                "{item.at}: {ws.staff_name(&item.from_officer)} → {ws.staff_name(&item.to_officer)}. {item.reason}"
                            }
                        }
                    }
                }
                h3 { class: "card-title", "Comments" }
                ul {
                    for note in lead.comments.iter() {
                        li { key: "{note.id}", "{note.at} · {note.author}: {note.body}" }
                    }
                }
                AreaField { label: "New comment".to_owned(), value: comment(), on_input: move |v| comment.set(v) }
                SecondaryButton {
                    onclick: move |_| {
                        if comment().trim().is_empty() {
                            return;
                        }
                        let id = record_id();
                        store.update(move |ws| {
                            let cid = ws.alloc("CM");
                            if let Some(row) = ws.leads.iter_mut().find(|l| l.id == id) {
                                row.comments.insert(0, crate::state::Comment {
                                    id: cid,
                                    author: "You".into(),
                                    body: comment().trim().to_owned(),
                                    at: TODAY.into(),
                                });
                            }
                            ws.audit("changed", &format!("comment on lead {id}"));
                        });
                        comment.set(String::new());
                    },
                    "Add comment"
                }
            }
        }
    }
}

#[component]
pub fn MarketingEvents() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let mut name = use_signal(String::new);
    let mut when = use_signal(|| TODAY.to_owned());
    let mut place = use_signal(|| "Manila".to_owned());
    let mut notice = use_signal(String::new);
    let rows: Vec<TableRow> = ws
        .events
        .iter()
        .map(|event| TableRow {
            id: event.id.clone(),
            cells: vec![
                Cell::text(event.name.clone()),
                Cell::text(event.when.clone()),
                Cell::text(event.place.clone()),
                Cell::text(event.registrations.len().to_string()),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = ws
        .events
        .iter()
        .map(|event| {
            vec![
                event.name.clone(),
                event.when.clone(),
                event.place.clone(),
                event.registrations.len().to_string(),
            ]
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Events".to_owned(),
                subtitle: "Marketing events and the leads registered for them.".to_owned(),
                export_name: "marketing-events".to_owned(),
                export_headers: vec!["Name".into(), "When".into(), "Place".into(), "Registrations".into()],
                export_rows,
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "card",
                h3 { class: "card-title", "New event" }
                div { class: "portal-form",
                    TextField { label: "Name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                    TextField { label: "Date".to_owned(), value: when(), on_input: move |v| when.set(v) }
                    TextField { label: "Place".to_owned(), value: place(), on_input: move |v| place.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        if name().trim().is_empty() {
                            notice.set("Name the event.".to_owned());
                            return;
                        }
                        store.update(|ws| {
                            let id = ws.alloc("EV");
                            ws.events.insert(0, crate::state::MarketingEvent {
                                id,
                                name: name().trim().to_owned(),
                                when: when(),
                                place: place().trim().to_owned(),
                                registrations: Vec::new(),
                            });
                            ws.audit("changed", "created an event");
                        });
                        name.set(String::new());
                        notice.set("Event saved.".to_owned());
                    },
                    "Create event"
                }
            }
            RecordTable {
                columns: vec!["Name".into(), "When".into(), "Place".into(), "Registrations".into()],
                rows,
                on_open: move |id: String| { nav.push(Route::MarketingEvent { id }); },
            }
        }
    }
}

#[component]
pub fn MarketingEvent(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    use_audit_view(format!("event {id}"));
    let ws = store.snapshot();
    let mut lead_id = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let Some(event) = ws.events.iter().find(|e| e.id == id).cloned() else {
        return rsx! { p { class: "page-sub", "Event not found." } };
    };
    let mut options: Vec<(String, String)> = ws
        .leads
        .iter()
        .map(|l| (l.id.clone(), format!("{} ({})", l.name(), l.id)))
        .collect();
    if lead_id().is_empty() {
        if let Some((first, _)) = options.first() {
            lead_id.set(first.clone());
        }
    }
    if options.is_empty() {
        options.push(("".into(), "No leads".into()));
    }
    let registered: Vec<String> = event
        .registrations
        .iter()
        .map(|lid| {
            ws.leads
                .iter()
                .find(|l| l.id == *lid)
                .map(|l| format!("{} ({})", l.name(), l.id))
                .unwrap_or_else(|| lid.clone())
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            button { class: "card-link", r#type: "button", onclick: move |_| { nav.push(Route::MarketingEvents {}); }, "Back to events" }
            h1 { class: "page-title", "{event.name}" }
            p { class: "page-sub", "{event.when} · {event.place}" }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "portal-form",
                SelectField { label: "Lead".to_owned(), value: lead_id(), options, on_input: move |v| lead_id.set(v) }
            }
            PrimaryButton {
                onclick: move |_| {
                    let id = id.clone();
                    let result = store.update(|ws| ws.register_lead(&id, &lead_id()));
                    match result {
                        Ok(()) => { tone.set("ok"); notice.set("Lead registered.".to_owned()); }
                        Err(err) => { tone.set("error"); notice.set(err); }
                    }
                },
                "Register lead"
            }
            ul {
                for name in registered.iter() {
                    li { key: "{name}", "{name}" }
                }
            }
        }
    }
}

#[component]
pub fn MarketingFsw() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let leads: Vec<Lead> = ws.leads.iter().filter(|l| l.fsw).cloned().collect();
    let rows = lead_rows(&ws, &leads);
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "FSW leads".to_owned(),
                subtitle: "Federal Skilled Worker leads. Open a row to update the FSW flag.".to_owned(),
                export_name: "fsw-leads".to_owned(),
                export_headers: headers_owned(),
                export_rows: lead_export(&leads),
            }
            RecordTable {
                columns: headers_owned(),
                rows,
                empty: "No FSW leads.".to_owned(),
                on_open: move |id: String| { nav.push(Route::MarketingLead { id }); },
            }
        }
    }
}

#[component]
pub fn MarketingForms() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut form_id = use_signal(|| ws.forms.first().map(|f| f.id.clone()).unwrap_or_default());
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let options: Vec<(String, String)> = ws
        .forms
        .iter()
        .map(|f| (f.id.clone(), f.name.clone()))
        .collect();
    let rows: Vec<TableRow> = ws
        .forms
        .iter()
        .map(|form| TableRow {
            id: form.id.clone(),
            cells: vec![
                Cell::text(form.name.clone()),
                Cell::text(form.source.clone()),
                Cell::text(form.captures.to_string()),
            ],
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Web forms".to_owned(),
                subtitle: "Capture a lead from a form. It lands in the same lead list.".to_owned(),
                export_name: "web-forms".to_owned(),
                export_headers: vec!["Form".into(), "Source".into(), "Captures".into()],
                export_rows: ws.forms.iter().map(|f| vec![f.name.clone(), f.source.clone(), f.captures.to_string()]).collect(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordTable {
                columns: vec!["Form".into(), "Source".into(), "Captures".into()],
                rows,
                on_open: move |id: String| form_id.set(id),
            }
            div { class: "card",
                h3 { class: "card-title", "Capture" }
                div { class: "portal-form",
                    SelectField { label: "Form".to_owned(), value: form_id(), options, on_input: move |v| form_id.set(v) }
                    TextField { label: "First name".to_owned(), value: first(), on_input: move |v| first.set(v) }
                    TextField { label: "Last name".to_owned(), value: last(), on_input: move |v| last.set(v) }
                    TextField { label: "Email".to_owned(), value: email(), on_input: move |v| { force.set(false); email.set(v); } }
                    TextField { label: "Phone".to_owned(), value: phone(), on_input: move |v| { force.set(false); phone.set(v); } }
                    TextField { label: "Interest".to_owned(), value: interest(), on_input: move |v| interest.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let dupes = store.map(|ws| ws.find_lead_dupes(&email(), &phone(), None));
                        if !dupes.is_empty() && !force() {
                            force.set(true);
                            tone.set("warn");
                            notice.set(format!("Possible duplicate: {}. Press Capture again to save it anyway.", dupes.join(", ")));
                            return;
                        }
                        if email().trim().is_empty() {
                            tone.set("error");
                            notice.set("Email is required.".to_owned());
                            return;
                        }
                        store.update(|ws| {
                            let source = ws.forms.iter().find(|f| f.id == form_id()).map(|f| f.source.clone()).unwrap_or_else(|| "Web form".into());
                            let id = ws.alloc("LD");
                            ws.leads.insert(0, Lead {
                                id,
                                first_name: first().trim().to_owned(),
                                last_name: last().trim().to_owned(),
                                email: email().trim().to_owned(),
                                phone: phone().trim().to_owned(),
                                source,
                                interest: interest(),
                                stage: "New".into(),
                                fsw: false,
                                form_id: Some(form_id()),
                                assigned_to: String::new(),
                                schedule: String::new(),
                                score: 40,
                                client_id: None,
                                comments: Vec::new(),
                                history: Vec::new(),
                                engagements: Vec::new(),
                                created_on: TODAY.into(),
                            });
                            if let Some(form) = ws.forms.iter_mut().find(|f| f.id == form_id()) {
                                form.captures += 1;
                            }
                            ws.audit("changed", "captured a lead from a web form");
                        });
                        tone.set("ok");
                        notice.set("Lead captured.".to_owned());
                        first.set(String::new());
                        last.set(String::new());
                        email.set(String::new());
                        phone.set(String::new());
                        force.set(false);
                    },
                    "Capture lead"
                }
            }
        }
    }
}
