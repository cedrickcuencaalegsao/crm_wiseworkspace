use dioxus::prelude::*;

use crate::components::icons::{self, Icon};

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::calendar::{hour_later, CalEvent, CalNotice, CalendarView};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{Notice, SelectField, TextField};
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
                                                    } else if link == "/chats" || link.starts_with("/chats?") {
                                                        nav.push(Route::Chats {
                                                            conversation: link
                                                                .strip_prefix("/chats?conversation=")
                                                                .map(str::to_owned),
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
pub fn Chats(conversation: Option<String>) -> Element {
    let _ = &conversation;
    let auth = use_auth();
    let chat = crate::live::use_chat_live();
    let mut conversations = use_signal(Vec::<crate::messages_api::ConversationItem>::new);
    let mut selected = use_signal(String::new);
    let mut thread = use_signal(|| None::<crate::messages_api::StaffThread>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut draft = use_signal(String::new);
    let mut sending = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);
    // Counts thread loads. A load applies its result only if no newer load
    // started meanwhile, so a slow older response cannot hide a new message.
    let mut thread_loads = use_signal(|| 0u64);

    // A message notification links to /chats?conversation=<id>; open that thread.
    let route = use_route::<Route>();
    use_effect(move || {
        if let Route::Chats { conversation: Some(id) } = route.clone() {
            if !id.is_empty() && *selected.peek() != id {
                selected.set(id);
            }
        }
    });

    // Fallback refresh every 5 seconds. Live events normally update the chat
    // at once; this catches a message whose live event was missed (socket
    // dropped without closing, laptop waking up), so no page refresh is needed.
    // It also lets a client whose connection dropped without closing stop
    // showing as online.
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(5_000).await;
            reload += 1;
        }
    });

    // Conversation list. Reloads when the WebSocket reports a chat change
    // or a client going online or offline.
    use_effect(move || {
        let _tick = (chat.tick)();
        let _presence = (chat.presence)();
        let _manual = reload();
        if auth.status() != crate::hooks::use_auth::AuthStatus::SignedIn {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::messages_api::fetch_conversations(&token).await {
                Ok(list) => {
                    let mut unread = chat.unread;
                    unread.set(list.unread_count);
                    conversations.set(list.items);
                    error.set(None);
                }
                Err(message) => error.set(Some(message)),
            }
            loading.set(false);
        });
    });

    // Keep the newest message in view when a thread opens or a new message arrives.
    let mut seen_last = use_signal(String::new);
    use_effect(move || {
        let current = thread();
        let Some(open) = current else {
            return;
        };
        let Some(last) = open.messages.last().map(|message| message.id.clone()) else {
            return;
        };
        if *seen_last.peek() == last {
            return;
        }
        seen_last.set(last);
        spawn(async move {
            gloo_timers::future::TimeoutFuture::new(40).await;
            if let Some(document) = web_sys::window().and_then(|window| window.document()) {
                if let Some(end) = document.get_element_by_id("staff-chat-end") {
                    end.scroll_into_view();
                }
            }
        });
    });

    // Open thread. Opening marks the client's messages as read on the server.
    // Also reloads on the fallback refresh.
    use_effect(move || {
        let _tick = (chat.tick)();
        let _fallback = reload();
        let id = selected();
        if id.is_empty() {
            thread.set(None);
            return;
        }
        if auth.status() != crate::hooks::use_auth::AuthStatus::SignedIn {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        let load = thread_loads.peek().saturating_add(1);
        thread_loads.set(load);
        spawn(async move {
            match crate::messages_api::open_thread(&token, &id).await {
                Ok(opened) => {
                    if *thread_loads.peek() != load {
                        return;
                    }
                    let mut unread = chat.unread;
                    unread.set(opened.unread_count);
                    if selected.peek().as_str() == id && thread.peek().as_ref() != Some(&opened) {
                        thread.set(Some(opened));
                    }
                    error.set(None);
                }
                Err(message) => error.set(Some(message)),
            }
        });
    });

    let on_send = move |evt: Event<FormData>| {
        evt.prevent_default();
        let body = draft().trim().to_owned();
        let id = selected();
        if body.is_empty() || sending() || id.is_empty() {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        sending.set(true);
        spawn(async move {
            match crate::messages_api::reply(&token, &id, &body).await {
                Ok(message) => {
                    draft.set(String::new());
                    let snapshot = thread.peek().clone();
                    if let Some(mut current) = snapshot {
                        if current.id == id
                            && !current.messages.iter().any(|existing| existing.id == message.id)
                        {
                            // The live reload may already have added this reply.
                            current.messages.push(message);
                            thread.set(Some(current));
                        }
                    }
                    reload += 1;
                }
                Err(message) => error.set(Some(message)),
            }
            sending.set(false);
        });
    };

    let rows = conversations();
    let open = thread();
    // The open thread's client status comes from the list, which reloads on presence changes.
    let open_online = open
        .as_ref()
        .map(|open| {
            rows.iter()
                .find(|item| item.id == open.id)
                .map(|item| item.client_online)
                .unwrap_or(open.client_online)
        })
        .unwrap_or(false);
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Messages" }
                p { class: "page-sub", "Portal conversations with your clients. New messages arrive live." }
            }
            if let Some(message) = error() {
                Notice { tone: "error", text: message }
            }
            div { class: "staff-chat",
                aside { class: "card staff-chat-list", "aria-label": "Conversations",
                    if loading() {
                        p { class: "page-sub", "Loading conversations…" }
                    } else if rows.is_empty() {
                        p { class: "page-sub", "No client conversations yet. When a client writes from the portal, the conversation appears here." }
                    }
                    for item in rows.iter() {
                        button {
                            key: "{item.id}",
                            r#type: "button",
                            class: if selected() == item.id { "staff-chat-item is-active" } else { "staff-chat-item" },
                            onclick: {
                                let id = item.id.clone();
                                move |_| selected.set(id.clone())
                            },
                            span { class: "chat-person",
                                ChatAvatar { name: item.client_name.clone(), online: item.client_online }
                                span { class: "chat-person-text",
                                    span { class: "staff-chat-item-top",
                                        strong { "{item.client_name}" }
                                        if item.unread_count > 0 {
                                            span { class: "staff-chat-count", "{item.unread_count}" }
                                        }
                                    }
                                    span { class: "staff-chat-preview",
                                        if item.last_direction == "outbound" { "You: " }
                                        "{item.last_message}"
                                    }
                                    span { class: "staff-chat-time",
                                        "{item.last_message_at}"
                                        span {
                                            class: if item.client_online { "chat-presence is-online" } else { "chat-presence" },
                                            if item.client_online { " · Online" } else { " · Offline" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                article { class: "card staff-chat-thread",
                    if let Some(open) = open {
                        div { class: "portal-chat-head",
                            div { class: "chat-person",
                                ChatAvatar { name: open.client_name.clone(), online: open_online }
                                div {
                                    strong { "{open.client_name}" }
                                    p { class: "page-sub chat-presence-line",
                                        span {
                                            class: if open_online { "chat-presence is-online" } else { "chat-presence" },
                                            if open_online { "Online" } else { "Offline" }
                                        }
                                        if open.consultant_name.is_empty() { " · Portal chat" } else { " · Consultant: {open.consultant_name}" }
                                    }
                                }
                            }
                        }
                        div { class: "portal-chat-list",
                            if open.messages.is_empty() {
                                p { class: "page-sub", "No messages in this conversation yet." }
                            }
                            for m in open.messages.iter() {
                                div {
                                    key: "{m.id}",
                                    class: if m.direction == "outbound" { "portal-chat-bubble is-mine" } else { "portal-chat-bubble is-theirs" },
                                    div { class: "portal-chat-meta",
                                        strong { "{m.sender_name}" }
                                        span { "{m.created_at}" }
                                    }
                                    p { "{m.body}" }
                                }
                            }
                            div { id: "staff-chat-end", class: "chat-end" }
                        }
                        form { class: "portal-chat-form", onsubmit: on_send,
                            input {
                                class: "portal-chat-input",
                                r#type: "text",
                                placeholder: "Write a reply to the client…",
                                "aria-label": "Reply to the client",
                                value: "{draft}",
                                oninput: move |evt: Event<FormData>| draft.set(evt.value()),
                            }
                            PrimaryButton {
                                kind: "submit",
                                disabled: sending() || draft().trim().is_empty(),
                                if sending() { "Sending…" } else { "Send" }
                            }
                        }
                    } else {
                        p { class: "page-sub", "Choose a conversation to read and reply." }
                    }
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

/// Circular profile picture for messaging. The app stores no profile photos,
/// so this shows the person's initials, with a status dot: green when online.
#[component]
fn ChatAvatar(name: String, online: bool) -> Element {
    let mut initials = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(c) = word.chars().next() {
            initials.extend(c.to_uppercase());
        }
    }
    if initials.is_empty() {
        initials.push('?');
    }
    let label = if online { "Online" } else { "Offline" };
    rsx! {
        span { class: "chat-avatar-wrap", title: "{label}",
            span { class: "avatar chat-avatar", "aria-hidden": "true", "{initials}" }
            span {
                class: if online { "chat-presence-dot is-online" } else { "chat-presence-dot" },
                "aria-label": "{label}",
            }
        }
    }
}
