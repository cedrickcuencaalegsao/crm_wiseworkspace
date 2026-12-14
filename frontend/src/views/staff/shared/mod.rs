use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::state::{use_workspace, CalendarItem, CHANNELS, TODAY};

#[component]
pub fn Notifications() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .notifications
        .iter()
        .map(|n| TableRow {
            id: n.id.clone(),
            cells: vec![
                Cell::text(n.title.clone()),
                Cell::text(n.body.clone()),
                Cell::text(n.at.clone()),
                Cell::badge(if n.read { "read" } else { "new" }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Notifications" }
                p { class: "page-sub", "Open a row to mark it read." }
            }
            RecordTable {
                columns: vec!["Title".into(), "Detail".into(), "When".into(), "State".into()],
                rows,
                on_open: move |id: String| {
                    store.update(move |ws| {
                        if let Some(note) = ws.notifications.iter_mut().find(|n| n.id == id) {
                            note.read = true;
                        }
                    });
                },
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
                TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                TextField { label: "Due".to_owned(), value: due(), on_input: move |v| due.set(v) }
                SelectField {
                    label: "Scope".to_owned(),
                    value: scope(),
                    options: vec![("personal".into(), "Personal".into()), ("team".into(), "Team".into())],
                    on_input: move |v| scope.set(v),
                }
                SelectField {
                    label: "Link".to_owned(),
                    value: link_kind(),
                    options: vec![("lead".into(), "Lead".into()), ("client".into(), "Client".into()), ("proposal".into(), "Proposal".into())],
                    on_input: move |v| link_kind.set(v),
                }
                TextField { label: "Record id".to_owned(), value: link_id(), on_input: move |v| link_id.set(v) }
            }
            PrimaryButton {
                onclick: move |_| {
                    if title().trim().is_empty() { return; }
                    store.update(|ws| {
                        ws.add_task(title(), &scope(), &link_kind(), &link_id(), &due(), "ST-0003", "general");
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
pub fn StaffCalendar() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut title = use_signal(|| "Follow-up".to_owned());
    let mut date = use_signal(|| TODAY.to_owned());
    let mut start = use_signal(|| "11:00".to_owned());
    let mut end = use_signal(|| "11:30".to_owned());
    let mut kind = use_signal(|| "personal".to_owned());
    let mut filter = use_signal(|| "All".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let rows: Vec<TableRow> = ws
        .calendar
        .iter()
        .filter(|item| filter() == "All" || item.kind == filter())
        .map(|item| TableRow {
            id: item.id.clone(),
            cells: vec![
                Cell::text(item.date.clone()),
                Cell::text(format!("{}–{}", item.start, item.end)),
                Cell::text(item.title.clone()),
                Cell::badge(item.kind.clone()),
                Cell::text(ws.client_name(&item.client_id)),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Calendar" }
                p { class: "page-sub", "Personal and team items, including follow-up reminders." }
            }
            if !notice().is_empty() { Notice { tone: tone(), text: notice() } }
            FilterBar {
                options: vec!["All".into(), "personal".into(), "team".into(), "reminder".into()],
                current: filter(),
                on_pick: move |v| filter.set(v),
            }
            div { class: "portal-form",
                TextField { label: "Title".to_owned(), value: title(), on_input: move |v| title.set(v) }
                TextField { label: "Date".to_owned(), value: date(), on_input: move |v| date.set(v) }
                TextField { label: "Start".to_owned(), value: start(), on_input: move |v| start.set(v) }
                TextField { label: "End".to_owned(), value: end(), on_input: move |v| end.set(v) }
                SelectField {
                    label: "Kind".to_owned(),
                    value: kind(),
                    options: vec![("personal".into(), "Personal".into()), ("team".into(), "Team".into()), ("reminder".into(), "Reminder".into())],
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
                        officer: String::new(),
                        client_id: String::new(),
                        kind: kind(),
                    };
                    match store.update(|ws| {
                        let id = ws.alloc("CA");
                        let mut item = item;
                        item.id = id;
                        if item.kind == "reminder" {
                            ws.add_task(item.title.clone(), "personal", "client", "", &item.date, "", "follow_up");
                        }
                        ws.book_appointment(item)
                    }) {
                        Ok(()) => { tone.set("ok"); notice.set("Saved on the calendar.".into()); }
                        Err(err) => { tone.set("error"); notice.set(err); }
                    }
                },
                "Add to calendar"
            }
            RecordTable {
                columns: vec!["Date".into(), "Time".into(), "Title".into(), "Kind".into(), "Client".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn Chats() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut channel = use_signal(|| "all".to_owned());
    let mut thread_id = use_signal(|| ws.threads.first().map(|t| t.id.clone()).unwrap_or_default());
    let mut body = use_signal(String::new);
    let mut new_client = use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut new_channel = use_signal(|| "whatsapp".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let channels: Vec<(String, String)> = std::iter::once(("all".into(), "All channels".into()))
        .chain(CHANNELS.iter().map(|c| (c.to_string(), c.to_string())))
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
                Cell::text(t.messages.last().map(|m| m.body.clone()).unwrap_or_default()),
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
            if !notice().is_empty() { Notice { tone: tone(), text: notice() } }
            SelectField { label: "Channel".to_owned(), value: channel(), options: channels.clone(), on_input: move |v| channel.set(v) }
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
                            if message.from_client { "Client" } else { "You" }
                            " · {message.channel}: {message.body}"
                        }
                    }
                }
                AreaField { label: "Reply".to_owned(), value: body(), on_input: move |v| body.set(v) }
                PrimaryButton {
                    onclick: move |_| {
                        match store.update(|ws| ws.send_message(&thread_id(), &body())) {
                            Ok(()) => { body.set(String::new()); tone.set("ok"); notice.set("Sent.".into()); }
                            Err(err) => { tone.set("error"); notice.set(err); }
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
                p { class: "page-sub", "Multi-factor authentication for this staff session. The sample code is 482913." }
            }
            if !notice().is_empty() { Notice { tone: tone(), text: notice() } }
            p { class: "page-sub", if enrolled { "This session is enrolled." } else { "This session is not enrolled yet." } }
            TextField { label: "6-digit code".to_owned(), value: code(), on_input: move |v| code.set(v) }
            PrimaryButton {
                onclick: move |_| {
                    if code().trim() == "482913" {
                        store.update(|ws| {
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
                    store.update(|ws| {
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
