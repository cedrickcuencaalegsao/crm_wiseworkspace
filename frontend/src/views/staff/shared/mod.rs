use dioxus::prelude::*;

use crate::components::icons::{self, Icon};

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::calendar::{hour_later, CalEvent, CalNotice, CalendarView};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::hooks::use_auth::use_auth;
use crate::routes::Route;
use crate::state::{use_workspace, CalendarItem, TODAY};

#[component]
pub fn Notifications() -> Element {
    let nav = navigator();
    let auth = use_auth();
    let mut notes = crate::live::use_live_notes();
    let mut filter = use_signal(|| "all".to_owned());
    let all_rows = notes();
    let total = all_rows.len();
    let unread_count = all_rows.iter().filter(|note| !note.read).count();
    let unread_only = filter() == "unread";
    let rows: Vec<crate::live::LiveNote> = all_rows
        .iter()
        .filter(|note| !unread_only || !note.read)
        .cloned()
        .collect();
    let mark_all = {
        move |_: MouseEvent| {
            let ids: Vec<String> = notes
                .peek()
                .iter()
                .filter(|note| !note.read)
                .map(|note| note.id.clone())
                .collect();
            notes.with_mut(|rows| {
                for note in rows.iter_mut() {
                    note.read = true;
                }
            });
            if let Some(token) = auth.session().map(|session| session.access_token) {
                spawn(async move {
                    for id in ids {
                        let _ = crate::live::mark_read(&token, &id).await;
                    }
                });
            }
        }
    };
    rsx! {
        section { class: "portal-stack note-page",
            div { class: "page-header note-page-header",
                div { class: "note-page-heading",
                    h1 { class: "page-title", "Notifications" }
                    p { class: "page-sub",
                        if unread_count > 0 {
                            "{unread_count} unread of {total}. Open a notification to mark it read."
                        } else if total > 0 {
                            "You're all caught up. Open a notification to see its details."
                        } else {
                            "Updates for your departments."
                        }
                    }
                }
                if unread_count > 0 {
                    button {
                        r#type: "button",
                        class: "note-page-mark",
                        onclick: mark_all,
                        Icon { svg: icons::CHECK, size: 16 }
                        "Mark all read"
                    }
                }
            }
            div { class: "note-page-card",
                div { class: "note-page-toolbar",
                    div { class: "note-page-tabs", role: "group", "aria-label": "Filter notifications",
                        button {
                            r#type: "button",
                            class: if unread_only { "note-page-tab" } else { "note-page-tab is-active" },
                            "aria-pressed": if unread_only { "false" } else { "true" },
                            onclick: move |_: MouseEvent| filter.set("all".to_owned()),
                            "All"
                            span { class: "note-page-tab-count", "{total}" }
                        }
                        button {
                            r#type: "button",
                            class: if unread_only { "note-page-tab is-active" } else { "note-page-tab" },
                            "aria-pressed": if unread_only { "true" } else { "false" },
                            onclick: move |_: MouseEvent| filter.set("unread".to_owned()),
                            "Unread"
                            span { class: "note-page-tab-count", "{unread_count}" }
                        }
                    }
                }
                if rows.is_empty() {
                    div { class: "note-page-empty",
                        span { class: "note-page-empty-icon", "aria-hidden": "true",
                            Icon { svg: icons::BELL, size: 24 }
                        }
                        strong {
                            if unread_only && total > 0 { "No unread notifications" } else { "No notifications yet" }
                        }
                        span {
                            if unread_only && total > 0 {
                                "You've read everything. Switch to All to see older notifications."
                            } else {
                                "New lead updates and assignments will show up here."
                            }
                        }
                    }
                } else {
                    ul { class: "note-page-list", "aria-label": "Notifications",
                        for note in rows.iter() {
                            {
                                let id = note.id.clone();
                                let link = note.link.clone();
                                let age = crate::live::note_age(&note.created_at);
                                let has_link = crate::live::note_has_link(&link);
                                let icon = match note.kind.as_str() {
                                    "lead" => icons::USERS,
                                    "task" => icons::CHECK,
                                    _ => icons::BELL,
                                };
                                let item_class = if note.read {
                                    "note-page-item"
                                } else {
                                    "note-page-item is-unread"
                                };
                                rsx! {
                                    li { key: "{id}",
                                        button {
                                            r#type: "button",
                                            class: "{item_class}",
                                            title: "{note.created_at}",
                                            onclick: {
                                                let id = id.clone();
                                                let link = link.clone();
                                                move |_: MouseEvent| {
                                                    notes.with_mut(|rows| {
                                                        if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                                                            row.read = true;
                                                        }
                                                    });
                                                    if let Some(token) = auth.session().map(|session| session.access_token) {
                                                        let id = id.clone();
                                                        spawn(async move {
                                                            let _ = crate::live::mark_read(&token, &id).await;
                                                        });
                                                    }
                                                    if link == "/sales/leads" {
                                                        nav.push(Route::SalesLeads {});
                                                    } else if link == "/marketing/leads" {
                                                        nav.push(Route::MarketingLeads {});
                                                    } else if let Some(lead) = link.strip_prefix("/sales/leads/") {
                                                        nav.push(Route::SalesLead {
                                                            id: lead.to_owned(),
                                                        });
                                                    } else if let Some(lead) = link.strip_prefix("/marketing/leads/") {
                                                        nav.push(Route::MarketingLead {
                                                            id: lead.to_owned(),
                                                        });
                                                    }
                                                }
                                            },
                                            span { class: "note-page-icon", "aria-hidden": "true",
                                                Icon { svg: icon, size: 18 }
                                            }
                                            span { class: "note-page-text",
                                                span { class: "note-page-item-title",
                                                    "{note.title}"
                                                    if !note.read {
                                                        span { class: "visually-hidden", " (unread)" }
                                                    }
                                                }
                                                if !note.body.is_empty() {
                                                    span { class: "note-page-item-body", "{note.body}" }
                                                }
                                            }
                                            span { class: "note-page-meta",
                                                span { class: "note-page-time", "{age}" }
                                                if !note.read {
                                                    span { class: "note-page-unread-dot", "aria-hidden": "true" }
                                                }
                                            }
                                            if has_link {
                                                span { class: "note-page-chevron", "aria-hidden": "true",
                                                    Icon { svg: icons::CHEVRON_RIGHT, size: 16 }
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
    }
}

#[component]
pub fn Tasks() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut title = use_signal(String::new);
    let mut due = use_signal(|| TODAY.to_owned());
    let mut scope = use_signal(|| "personal".to_owned());
    let mut link_kind = use_signal(|| "lead".to_owned());
    let mut link_id = use_signal(|| ws.leads.first().map(|l| l.id.clone()).unwrap_or_default());
    let mut filter = use_signal(|| "All".to_owned());
    let rows: Vec<TableRow> = ws
        .tasks
        .iter()
        .filter(|t| filter() == "All" || t.scope.eq_ignore_ascii_case(&filter()))
        .map(|t| TableRow {
            id: t.id.clone(),
            cells: vec![
                Cell::text(t.title.clone()),
                Cell::text(t.due.clone()),
                Cell::text(t.scope.clone()),
                Cell::text(format!("{} {}", t.link_kind, t.link_id)),
                Cell::badge(if t.done { "completed" } else { "open" }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Tasks".to_owned(),
                subtitle: "Personal and team tasks linked to a lead, client, or proposal.".to_owned(),
                export_name: "tasks".to_owned(),
                export_headers: vec!["Task".into(), "Due".into(), "Scope".into(), "Link".into(), "Status".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            FilterBar {
                options: vec!["All".into(), "personal".into(), "team".into()],
                current: filter(),
                on_pick: move |v| filter.set(v),
            }
            div { class: "portal-form",
                TextField {
                    label: "Title".to_owned(),
                    value: title(),
                    on_input: move |v| title.set(v),
                }
                TextField {
                    label: "Due".to_owned(),
                    value: due(),
                    on_input: move |v| due.set(v),
                }
                SelectField {
                    label: "Scope".to_owned(),
                    value: scope(),
                    options: vec![("personal".into(), "Personal".into()), ("team".into(), "Team".into())],
                    on_input: move |v| scope.set(v),
                }
                SelectField {
                    label: "Link".to_owned(),
                    value: link_kind(),
                    options: vec![
                        ("lead".into(), "Lead".into()),
                        ("client".into(), "Client".into()),
                        ("proposal".into(), "Proposal".into()),
                    ],
                    on_input: move |v| link_kind.set(v),
                }
                TextField {
                    label: "Record id".to_owned(),
                    value: link_id(),
                    on_input: move |v| link_id.set(v),
                }
            }
            PrimaryButton {
                onclick: move |_| {
                    if title().trim().is_empty() {
                        return;
                    }
                    store
                        .update(|ws| {
                            ws.add_task(
                                title(),
                                &scope(),
                                &link_kind(),
                                &link_id(),
                                &due(),
                                "ST-0003",
                                "general",
                            );
                            ws.audit("changed", "created a task");
                        });
                    title.set(String::new());
                },
                "Add task"
            }
            RecordTable {
                columns: vec!["Task".into(), "Due".into(), "Scope".into(), "Link".into(), "Status".into()],
                rows,
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            if let Some(task) = ws.tasks.iter_mut().find(|t| t.id == id) {
                                task.done = !task.done;
                            }
                        });
                },
            }
        }
    }
}

fn lead_calendar_event(row: &crate::leads_api::CalendarLead, locked: bool) -> CalEvent {
    let detail = if row.officer_name.is_empty() {
        row.stage.clone()
    } else {
        format!("{} · {}", row.officer_name, row.stage)
    };
    CalEvent {
        id: row.id.clone(),
        title: row.title.clone(),
        date: row.date.clone(),
        start: row.start.clone(),
        end: row.end_at.clone(),
        detail,
        officer: row.officer.clone(),
        tone: crate::leads_api::stage_tone(&row.stage).to_owned(),
        lead_id: row.lead_id.clone(),
        locked,
    }
}

#[component]
pub fn StaffCalendar() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let staff_id = auth
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
    let manages = access.manages_leads();
    let mut title = use_signal(|| "Follow-up".to_owned());
    let mut date = use_signal(crate::leads_api::manila_today);
    let mut start = use_signal(|| "11:00".to_owned());
    let mut end = use_signal(|| "11:30".to_owned());
    let mut kind = use_signal(|| "personal".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut composer_open = use_signal(|| false);
    let mut loaded = use_signal(|| None::<crate::leads_api::CalendarPayload>);
    let mut extras = use_signal(Vec::<CalEvent>::new);
    let mut reload = use_signal(|| 0u32);
    let mut load_error = use_signal(String::new);

    use_effect(move || {
        let _tick = reload();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_calendar(&token).await {
                Ok(body) => {
                    load_error.set(String::new());
                    loaded.set(Some(body));
                }
                Err(message) => load_error.set(message),
            }
        });
    });

    let book = loaded();
    let lead_events: Vec<CalEvent> = book
        .as_ref()
        .map(|body| {
            body.events
                .iter()
                .map(|row| lead_calendar_event(row, row.converted && !manages))
                .collect()
        })
        .unwrap_or_default();
    let mut events = lead_events;
    events.extend(extras());
    let officers: Vec<(String, String)> = if manages {
        book.as_ref()
            .map(|body| {
                body.officers
                    .iter()
                    .map(|officer| (officer.id.clone(), officer.name.clone()))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let notices: Vec<CalNotice> = book
        .as_ref()
        .map(|body| {
            body.absences
                .iter()
                .map(|row| CalNotice {
                    date: row.date.clone(),
                    officer: row.officer.clone(),
                    name: row.name.clone(),
                    kind: "absent".into(),
                })
                .collect()
        })
        .unwrap_or_default();
    let roster = if manages { events.clone() } else { Vec::new() };
    rsx! {
        div { class: "cal-page",
            if !load_error().is_empty() {
                Notice { tone: "error", text: load_error() }
            }
            CalendarView {
                events,
                roster,
                composer_open,
                notices,
                officers,
                viewer: staff_id.clone(),
                on_mark_absent: move |(officer, date): (String, String)| {
                    let Some(token) = auth.session().map(|session| session.access_token) else {
                        tone.set("error");
                        notice.set("Sign in to continue.".into());
                        return;
                    };
                    spawn(async move {
                        match crate::leads_api::mark_absent(&token, &officer, &date).await {
                            Ok(()) => reload.with_mut(|tick| *tick += 1),
                            Err(message) => {
                                tone.set("error");
                                notice.set(message);
                            }
                        }
                    });
                },
                on_clear_absent: move |(officer, date): (String, String)| {
                    let Some(token) = auth.session().map(|session| session.access_token) else {
                        tone.set("error");
                        notice.set("Sign in to continue.".into());
                        return;
                    };
                    spawn(async move {
                        match crate::leads_api::clear_absent(&token, &officer, &date).await {
                            Ok(()) => reload.with_mut(|tick| *tick += 1),
                            Err(message) => {
                                tone.set("error");
                                notice.set(message);
                            }
                        }
                    });
                },
                on_open_lead: move |id: String| {
                    if access.marketing && !access.sales {
                        nav.push(Route::MarketingLead { id });
                    } else {
                        nav.push(Route::SalesLead { id });
                    }
                },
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
                    if !notice().is_empty() {
                        Notice { tone: tone(), text: notice() }
                    }
                    div { class: "portal-form",
                        TextField {
                            label: "Title".to_owned(),
                            value: title(),
                            on_input: move |v| title.set(v),
                        }
                        TextField {
                            label: "Date".to_owned(),
                            value: date(),
                            on_input: move |v| date.set(v),
                        }
                        TextField {
                            label: "Start".to_owned(),
                            value: start(),
                            on_input: move |v| start.set(v),
                        }
                        TextField {
                            label: "End".to_owned(),
                            value: end(),
                            on_input: move |v| end.set(v),
                        }
                        SelectField {
                            label: "Kind".to_owned(),
                            value: kind(),
                            options: vec![
                                ("personal".into(), "Personal".into()),
                                ("team".into(), "Team".into()),
                                ("reminder".into(), "Reminder".into()),
                            ],
                            on_input: move |v| kind.set(v),
                        }
                    }
                    PrimaryButton {
                        onclick: move |_| {
                            let item = CalendarItem {
                                id: String::new(),
                                title: title(),
                                date: date(),
                                start: start(),
                                end: end(),
                                officer: staff_id.clone(),
                                client_id: String::new(),
                                kind: kind(),
                            };
                            match store
                                .update(|ws| {
                                    let id = ws.alloc("CA");
                                    let mut item = item;
                                    item.id = id;
                                    if item.kind == "reminder" {
                                        ws.add_task(
                                            item.title.clone(),
                                            "personal",
                                            "client",
                                            "",
                                            &item.date,
                                            "",
                                            "follow_up",
                                        );
                                    }
                                    ws.book_appointment(item.clone())?;
                                    Ok(item)
                                })
                            {
                                Ok(saved) => {
                                    extras
                                        .write()
                                        .push(CalEvent {
                                            id: saved.id,
                                            title: saved.title,
                                            date: saved.date,
                                            start: saved.start.clone(),
                                            end: saved.end,
                                            detail: saved.kind,
                                            officer: saved.officer,
                                            tone: String::new(),
                                            lead_id: String::new(),
                                            locked: false,
                                        });
                                    tone.set("ok");
                                    notice.set("Saved on the calendar.".into());
                                    composer_open.set(false);
                                }
                                Err(err) => {
                                    tone.set("error");
                                    notice.set(err);
                                }
                            }
                        },
                        "Add to calendar"
                    }
                }
            }
        }
    }
}

#[component]
pub fn Chats() -> Element {
    let lookups = crate::lookups::use_lookups();
    let store = use_workspace();
    let ws = store.snapshot();
    let mut channel = use_signal(|| "all".to_owned());
    let mut thread_id = use_signal(|| ws.threads.first().map(|t| t.id.clone()).unwrap_or_default());
    let mut body = use_signal(String::new);
    let mut new_client =
        use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut new_channel = use_signal(|| "whatsapp".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let channels: Vec<(String, String)> = std::iter::once(("all".into(), "All channels".into()))
        .chain(lookups.read().choices("message_channel"))
        .collect();
    let rows: Vec<TableRow> = ws
        .threads
        .iter()
        .filter(|t| channel() == "all" || t.channel == channel())
        .map(|t| TableRow {
            id: t.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&t.client_id)),
                Cell::badge(t.channel.clone()),
                Cell::text(
                    t.messages
                        .last()
                        .map(|m| m.body.clone())
                        .unwrap_or_default(),
                ),
            ],
        })
        .collect();
    let messages = ws
        .threads
        .iter()
        .find(|t| t.id == thread_id())
        .map(|t| t.messages.clone())
        .unwrap_or_default();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Chats" }
                p { class: "page-sub", "WhatsApp, Messenger, email, and SMS on the client record." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            SelectField {
                label: "Channel".to_owned(),
                value: channel(),
                options: channels.clone(),
                on_input: move |v| channel.set(v),
            }
            div { class: "portal-form",
                SelectField {
                    label: "Client".to_owned(),
                    value: new_client(),
                    options: ws.clients.iter().map(|c| (c.id.clone(), c.name.clone())).collect::<Vec<_>>(),
                    on_input: move |v| new_client.set(v),
                }
                SelectField {
                    label: "New thread channel".to_owned(),
                    value: new_channel(),
                    options: channels.into_iter().filter(|c| c.0 != "all").collect::<Vec<_>>(),
                    on_input: move |v| new_channel.set(v),
                }
            }
            SecondaryButton {
                onclick: move |_| {
                    let id = store.update(|ws| ws.ensure_thread(&new_client(), &new_channel()));
                    thread_id.set(id);
                    tone.set("ok");
                    notice.set("Conversation ready.".into());
                },
                "Open conversation"
            }
            RecordTable {
                columns: vec!["Client".into(), "Channel".into(), "Latest".into()],
                rows,
                on_open: move |id: String| thread_id.set(id),
            }
            article { class: "card",
                h3 { class: "card-title", "Thread" }
                ul {
                    for message in messages.iter() {
                        li { key: "{message.id}",
                            if message.from_client {
                                "Client"
                            } else {
                                "You"
                            }
                            " · {message.channel}: {message.body}"
                        }
                    }
                }
                AreaField {
                    label: "Reply".to_owned(),
                    value: body(),
                    on_input: move |v| body.set(v),
                }
                PrimaryButton {
                    onclick: move |_| {
                        match store.update(|ws| ws.send_message(&thread_id(), &body())) {
                            Ok(()) => {
                                body.set(String::new());
                                tone.set("ok");
                                notice.set("Sent.".into());
                            }
                            Err(err) => {
                                tone.set("error");
                                notice.set(err);
                            }
                        }
                    },
                    "Send"
                }
            }
        }
    }
}

#[component]
pub fn Security() -> Element {
    let store = use_workspace();
    let enrolled = store.map(|ws| ws.mfa_enrolled);
    let mut code = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Security" }
                p { class: "page-sub",
                    "Multi-factor authentication for this staff session. The sample code is 482913."
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            p { class: "page-sub",
                if enrolled {
                    "This session is enrolled."
                } else {
                    "This session is not enrolled yet."
                }
            }
            TextField {
                label: "6-digit code".to_owned(),
                value: code(),
                on_input: move |v| code.set(v),
            }
            PrimaryButton {
                onclick: move |_| {
                    if code().trim() == "482913" {
                        store
                            .update(|ws| {
                                ws.mfa_enrolled = true;
                                ws.audit("changed", "enrolled MFA");
                            });
                        tone.set("ok");
                        notice.set("Enrolled. This stays in the browser session only.".into());
                    } else {
                        tone.set("error");
                        notice.set("That code does not match. Use 482913.".into());
                    }
                },
                "Enroll"
            }
            SecondaryButton {
                disabled: !enrolled,
                onclick: move |_| {
                    store
                        .update(|ws| {
                            ws.mfa_enrolled = false;
                            ws.audit("changed", "removed MFA");
                        });
                    notice.set("Enrollment removed for this session.".into());
                },
                "Remove"
            }
        }
    }
}
