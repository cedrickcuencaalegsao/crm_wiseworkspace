//! Server-sent lead refresh and the notification socket.
//! Also watches for deploy/maintenance signals and sends open tabs to the
//! real Nginx maintenance page (maintenance.html).

use dioxus::prelude::*;
use futures::channel::{mpsc, oneshot};
use futures::future::{select, Either};
use futures::StreamExt;
use gloo_timers::future::TimeoutFuture;
use serde::Deserialize;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Headers, MessageEvent, ReadableStreamDefaultReader, Request, RequestInit, Response, WebSocket,
};

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveNote {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub link: String,
    pub created_at: String,
    #[serde(default)]
    pub read: bool,
}

pub fn provide_live_notes(notes: Signal<Vec<LiveNote>>) {
    use_context_provider(|| notes);
}

pub fn use_live_notes() -> Signal<Vec<LiveNote>> {
    use_context()
}

/// A notification that just arrived and should sit on screen for a few seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveToast {
    pub id: String,
    pub title: String,
    pub body: String,
    pub link: String,
}

pub fn provide_toasts(toasts: Signal<Vec<LiveToast>>) {
    use_context_provider(|| toasts);
}

#[allow(dead_code)]
pub fn use_toasts() -> Signal<Vec<LiveToast>> {
    use_context()
}

/// Holds the SSE and notification socket open until `generation` changes.
pub async fn run(
    token: String,
    mine: u64,
    generation: Signal<u64>,
    refresh: Signal<u32>,
    notes: Signal<Vec<LiveNote>>,
    toasts: Signal<Vec<LiveToast>>,
) {
    let token_for_socket = token.clone();
    let generation_for_socket = generation;
    spawn(async move {
        socket_loop(token_for_socket, mine, generation_for_socket, notes, toasts).await;
    });
    event_loop(token, mine, generation, refresh).await;
}

async fn event_loop(token: String, mine: u64, generation: Signal<u64>, mut refresh: Signal<u32>) {
    let mut delay = 1_000u32;
    loop {
        if *generation.peek() != mine {
            return;
        }
        let stayed = read_events(&token, &mut refresh, mine, generation).await;
        if *generation.peek() != mine {
            return;
        }
        delay = if stayed {
            1_000
        } else {
            (delay.saturating_mul(2)).min(15_000)
        };
        TimeoutFuture::new(delay).await;
    }
}

async fn socket_loop(
    token: String,
    mine: u64,
    generation: Signal<u64>,
    notes: Signal<Vec<LiveNote>>,
    toasts: Signal<Vec<LiveToast>>,
) {
    let mut delay = 1_000u32;
    loop {
        if *generation.peek() != mine {
            return;
        }
        let stayed = read_socket(&token, notes, toasts, mine, generation).await;
        if *generation.peek() != mine {
            return;
        }
        delay = if stayed {
            1_000
        } else {
            (delay.saturating_mul(2)).min(15_000)
        };
        TimeoutFuture::new(delay).await;
    }
}

async fn read_events(
    token: &str,
    refresh: &mut Signal<u32>,
    mine: u64,
    generation: Signal<u64>,
) -> bool {
    let Some(reader) = open_event_stream(token).await else {
        return false;
    };
    let mut buf = String::new();
    loop {
        if *generation.peek() != mine {
            let _ = JsFuture::from(reader.cancel()).await;
            return false;
        }
        let read = JsFuture::from(reader.read());
        let tick = TimeoutFuture::new(1_000);
        futures::pin_mut!(read);
        futures::pin_mut!(tick);
        let chunk = match select(read, tick).await {
            Either::Left((chunk, _)) => chunk,
            Either::Right(_) => continue,
        };
        let Ok(chunk) = chunk else {
            return false;
        };
        let done = js_sys::Reflect::get(&chunk, &JsValue::from_str("done"))
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(true);
        if done {
            return true;
        }
        let Some(value) = js_sys::Reflect::get(&chunk, &JsValue::from_str("value")).ok() else {
            return false;
        };
        let bytes = js_sys::Uint8Array::new(&value);
        let mut raw = vec![0u8; bytes.length() as usize];
        bytes.copy_to(&mut raw[..]);
        buf.push_str(&String::from_utf8_lossy(&raw));
        for (event, data) in take_events(&mut buf) {
            if event == "refresh" && resource_is_leads(&data) {
                refresh.with_mut(|tick| *tick = tick.saturating_add(1));
            }
        }
    }
}

async fn open_event_stream(token: &str) -> Option<ReadableStreamDefaultReader> {
    let headers = Headers::new().ok()?;
    headers
        .set("Authorization", &format!("Bearer {token}"))
        .ok()?;
    headers.set("Accept", "text/event-stream").ok()?;
    let opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_headers(headers.as_ref());
    let request = Request::new_with_str_and_init(&crate::api_url("/api/events"), &opts).ok()?;
    let window = web_sys::window()?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .ok()?;
    let response: Response = response.dyn_into().ok()?;
    if !response.ok() {
        // 503 from Nginx (deploy maintenance.flag) or from the app-level
        // maintenance gate: check whether the maintenance page should show.
        if response.status() == 503 {
            check_maintenance().await;
        }
        return None;
    }
    let body = response.body()?;
    ReadableStreamDefaultReader::new(&body).ok()
}

fn resource_is_leads(data: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(data)
        .ok()
        .and_then(|value| {
            value
                .get("resource")
                .and_then(|item| item.as_str())
                .map(str::to_owned)
        })
        .is_some_and(|resource| resource == "leads")
}

fn take_events(buf: &mut String) -> Vec<(String, String)> {
    let mut events = Vec::new();
    while let Some(split) = buf.find("\n\n") {
        let block: String = buf.drain(..split).collect();
        buf.drain(..2.min(buf.len()));
        let mut name = "message".to_owned();
        let mut data = String::new();
        for line in block.split('\n') {
            let line = line.trim_end_matches('\r');
            if let Some(rest) = line.strip_prefix("event:") {
                name = rest.trim().to_owned();
            } else if let Some(rest) = line.strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data.push_str(rest.trim());
            }
        }
        if !data.is_empty() {
            events.push((name, data));
        }
    }
    events
}

async fn read_socket(
    token: &str,
    notes: Signal<Vec<LiveNote>>,
    toasts: Signal<Vec<LiveToast>>,
    mine: u64,
    generation: Signal<u64>,
) -> bool {
    let encoded = js_sys::encode_uri_component(token);
    let encoded = encoded.as_string().unwrap_or_default();
    let url = format!(
        "{}?access_token={encoded}",
        socket_url("/api/notifications/ws")
    );
    let Ok(socket) = WebSocket::new(&url) else {
        return false;
    };
    let (sender, receiver) = oneshot::channel::<()>();
    let (messages, mut incoming) = mpsc::unbounded::<String>();
    let mut sender = Some(sender);
    let on_close = Closure::wrap(Box::new(move || {
        if let Some(sender) = sender.take() {
            let _ = sender.send(());
        }
    }) as Box<dyn FnMut()>);
    socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
    let on_message = Closure::wrap(Box::new(move |event: MessageEvent| {
        let Some(text) = event.data().as_string() else {
            return;
        };
        let _ = messages.unbounded_send(text);
    }) as Box<dyn FnMut(MessageEvent)>);
    socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    let mut close = receiver;
    loop {
        if *generation.peek() != mine {
            break;
        }
        let next = incoming.next();
        futures::pin_mut!(next);
        let tick = TimeoutFuture::new(1_000);
        futures::pin_mut!(tick);
        let message = match select(next, tick).await {
            Either::Left((message, _)) => message,
            Either::Right(_) => continue,
        };
        match select(close, std::future::ready(message)).await {
            Either::Left(_) => break,
            Either::Right((Some(text), pending_close)) => {
                close = pending_close;
                apply_message(&text, notes, toasts);
            }
            Either::Right((None, _)) => break,
        }
    }
    socket.set_onmessage(None);
    socket.set_onclose(None);
    let _ = socket.close();
    true
}

fn apply_message(text: &str, mut notes: Signal<Vec<LiveNote>>, mut toasts: Signal<Vec<LiveToast>>) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let kind = value
        .get("type")
        .and_then(|item| item.as_str())
        .unwrap_or("");
    if kind == "snapshot" {
        let Some(items) = value.get("items").cloned() else {
            return;
        };
        if let Ok(rows) = serde_json::from_value::<Vec<LiveNote>>(items) {
            notes.set(rows);
        }
        return;
    }
    if kind == "notification" {
        let Ok(note) = serde_json::from_value::<LiveNote>(value) else {
            return;
        };
        notes.with_mut(|rows| {
            if let Some(existing) = rows.iter_mut().find(|row| row.id == note.id) {
                *existing = note.clone();
            } else {
                rows.insert(0, note.clone());
            }
        });
        let toast = LiveToast {
            id: note.id.clone(),
            title: note.title.clone(),
            body: note.body.clone(),
            link: note.link.clone(),
        };
        let toast_id = toast.id.clone();
        toasts.with_mut(|rows| {
            if !rows.iter().any(|row| row.id == toast.id) {
                rows.insert(0, toast);
            }
        });
        spawn(async move {
            TimeoutFuture::new(6_000).await;
            toasts.with_mut(|rows| rows.retain(|row| row.id != toast_id));
        });
    }
}

fn socket_url(path: &str) -> String {
    let http = crate::api_url(path);
    if let Some(rest) = http.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = http.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        http
    }
}

pub async fn mark_read(token: &str, id: &str) -> Result<(), String> {
    let response = reqwest::Client::new()
        .post(crate::api_url(&format!("/api/notifications/{id}/read")))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().is_success() {
        return Ok(());
    }
    Err("The notification could not be marked read.".to_owned())
}

// ---------------------------------------------------------------------------
// Deploy / maintenance watch (every tab: login, portal, and signed-in staff)
// ---------------------------------------------------------------------------

const MAINTENANCE_PAGE: &str = "/maintenance/maintenance.html";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeploySignal {
    Maintenance,
    Updated,
}

fn deploy_signal(data: &str) -> Option<DeploySignal> {
    let value = serde_json::from_str::<serde_json::Value>(data).ok()?;
    if value.get("resource").and_then(|item| item.as_str()) != Some("deploy") {
        return None;
    }
    match value.get("state").and_then(|item| item.as_str()) {
        Some("maintenance") => Some(DeploySignal::Maintenance),
        Some("updated") => Some(DeploySignal::Updated),
        _ => None,
    }
}

/// GET path without using the browser cache. None when the server can't be reached.
async fn fetch_status(path: &str) -> Option<Response> {
    let opts = RequestInit::new();
    opts.set_method("GET");
    // Cache-busting query instead of RequestInit.cache, which needs the
    // web-sys "RequestCache" feature that this project does not enable.
    let sep = if path.contains('?') { '&' } else { '?' };
    let url = format!(
        "{}{sep}_={}",
        crate::api_url(path),
        js_sys::Date::now() as u64
    );
    let request = Request::new_with_str_and_init(&url, &opts).ok()?;
    let window = web_sys::window()?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .ok()?;
    response.dyn_into::<Response>().ok()
}

/// True when Nginx is serving the maintenance page for the app itself
/// (maintenance.flag during deploy/rebuild, or the app containers are down).
async fn nginx_maintenance_active() -> bool {
    matches!(fetch_status("/").await, Some(response) if response.status() == 503)
}

/// True when app-level maintenance (PUT /api/admin/maintenance) is on.
async fn app_maintenance_active() -> bool {
    let Some(response) = fetch_status("/api/maintenance").await else {
        return false;
    };
    if response.status() != 200 {
        return false;
    }
    let Ok(text) = JsFuture::from(match response.text() {
        Ok(promise) => promise,
        Err(_) => return false,
    })
    .await
    else {
        return false;
    };
    text.as_string()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .and_then(|value| value.get("enabled").and_then(|flag| flag.as_bool()))
        .unwrap_or(false)
}

/// Signed-in administrators are exempt from app-level maintenance on the API
/// (maintenance_gate), so they stay in the app and can turn it off again.
/// Deploy maintenance (Nginx maintenance.flag) applies to everyone.
fn is_admin_tab() -> bool {
    let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) else {
        return false;
    };
    let active = storage
        .get_item("wise.active")
        .ok()
        .flatten()
        .filter(|id| id.starts_with("staff:"));
    let raw = match active {
        Some(id) => storage
            .get_item(&format!("wise.session.{id}"))
            .ok()
            .flatten(),
        None => storage.get_item("wise.session").ok().flatten(),
    };
    raw.and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|value| {
            value
                .get("staff")
                .and_then(|staff| staff.get("audience"))
                .and_then(|audience| audience.as_str())
                .map(|audience| audience.eq_ignore_ascii_case("admin"))
        })
        .unwrap_or(false)
}

fn current_location() -> String {
    let Some(location) = web_sys::window().map(|w| w.location()) else {
        return "/".to_owned();
    };
    let path = location.pathname().unwrap_or_else(|_| "/".to_owned());
    let search = location.search().unwrap_or_default();
    let hash = location.hash().unwrap_or_default();
    format!("{path}{search}{hash}")
}

/// Sends this tab to the real maintenance page, remembering where it was.
fn open_maintenance_page() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let here = current_location();
    if here.starts_with(MAINTENANCE_PAGE) {
        return;
    }
    let encoded = js_sys::encode_uri_component(&here)
        .as_string()
        .unwrap_or_default();
    let _ = window
        .location()
        .replace(&format!("{MAINTENANCE_PAGE}?return={encoded}"));
}

/// Decides whether this tab must show the maintenance page.
/// - Deploy/rebuild (Nginx 503 on /): everyone goes.
/// - App-level maintenance: everyone except signed-in admins goes.
/// The maintenance page itself checks every few seconds and brings the tab
/// back to the saved page once the system is live, so there is no reload loop.
async fn check_maintenance() {
    if nginx_maintenance_active().await {
        open_maintenance_page();
        return;
    }
    if app_maintenance_active().await && !is_admin_tab() {
        open_maintenance_page();
    }
}

/// Reloads this tab when the update finished and the system is live again.
async fn reload_if_live() {
    if nginx_maintenance_active().await || app_maintenance_active().await {
        return;
    }
    if let Some(window) = web_sys::window() {
        let _ = window.location().reload();
    }
}

/// Keeps the public deploy stream open for the whole life of the tab.
pub async fn watch_deploy() {
    // Catch maintenance that started before this tab loaded.
    check_maintenance().await;
    let mut delay = 1_000u32;
    let mut failures = 0u32;
    loop {
        let stayed = read_public_events().await;
        if stayed {
            delay = 1_000;
            failures = 0;
        } else {
            failures = failures.saturating_add(1);
            delay = (delay.saturating_mul(2)).min(15_000);
        }
        // A dropped stream can mean the API was replaced. After a couple of
        // failed reconnects, check whether maintenance is on.
        if failures >= 2 {
            check_maintenance().await;
        }
        TimeoutFuture::new(delay).await;
    }
}

/// Returns true when the stream opened and later closed normally.
async fn read_public_events() -> bool {
    let Some(response) = fetch_status("/api/events/public").await else {
        return false;
    };
    if !response.ok() {
        if response.status() == 503 {
            check_maintenance().await;
        }
        return false;
    }
    let Some(body) = response.body() else {
        return false;
    };
    let Ok(reader) = ReadableStreamDefaultReader::new(&body) else {
        return false;
    };
    // Reconnected: if maintenance started while this tab was disconnected,
    // the signal was missed, so check the current state.
    check_maintenance().await;
    let mut buf = String::new();
    loop {
        let Ok(chunk) = JsFuture::from(reader.read()).await else {
            return false;
        };
        let done = js_sys::Reflect::get(&chunk, &JsValue::from_str("done"))
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(true);
        if done {
            return true;
        }
        let Some(value) = js_sys::Reflect::get(&chunk, &JsValue::from_str("value")).ok() else {
            return false;
        };
        let bytes = js_sys::Uint8Array::new(&value);
        let mut raw = vec![0u8; bytes.length() as usize];
        bytes.copy_to(&mut raw[..]);
        buf.push_str(&String::from_utf8_lossy(&raw));
        for (event, data) in take_events(&mut buf) {
            if event != "refresh" {
                continue;
            }
            match deploy_signal(&data) {
                Some(DeploySignal::Maintenance) => check_maintenance().await,
                // The maintenance page handles returning. A tab still on the
                // app just makes sure it is not stuck behind maintenance.
                // Tabs still on the app (for example signed-in admins during
                // app-level maintenance) reload once to pick up the new build.
                Some(DeploySignal::Updated) => reload_if_live().await,
                None => {}
            }
        }
    }
}

/// Starts watch_deploy once for the whole app, above every layout.
#[component]
pub fn DeployMaintenanceWatch() -> Element {
    use_hook(|| {
        spawn(watch_deploy());
    });
    rsx! {}
}


/// How a toast should look: "success", "error", "warning" or "info".
///
/// `LiveToast` has no tone field, and every existing caller builds it as a struct
/// literal, so the tone is read from the title the caller already sends
/// ("Lead captured", "Could not save", "Check form input", ...). Live
/// notifications from the server fall back to "info".
pub fn toast_tone(title: &str) -> &'static str {
    let text = title.trim().to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&[
        "could not",
        "not saved",
        "not loaded",
        "not signed in",
        "failed",
        "error",
        "unable",
    ]) {
        "error"
    } else if has(&[
        "check",
        "required",
        "invalid",
        "already",
        "duplicate",
        "warning",
    ]) {
        "warning"
    } else if has(&[
        "saved",
        "captured",
        "submitted",
        "created",
        "updated",
        "sent",
        "success",
    ]) {
        "success"
    } else {
        "info"
    }
}

/// Short label shown above a toast title for its tone.
pub fn toast_tone_label(tone: &str) -> &'static str {
    match tone {
        "success" => "Success",
        "error" => "Something went wrong",
        "warning" => "Please check",
        _ => "Notification",
    }
}

/// Friendly age of a notification from its UTC stamp ("2026-12-23T08:10:00Z").
/// Returns the raw stamp when it cannot be read.
pub fn note_age(created_at: &str) -> String {
    let stamp = js_sys::Date::parse(created_at);
    if stamp.is_nan() {
        return created_at.to_owned();
    }
    let seconds = ((js_sys::Date::now() - stamp) / 1000.0).floor() as i64;
    if seconds < 60 {
        "Just now".to_owned()
    } else if seconds < 3_600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86_400 {
        let hours = seconds / 3_600;
        if hours == 1 {
            "1 hour ago".to_owned()
        } else {
            format!("{hours} hours ago")
        }
    } else if seconds < 7 * 86_400 {
        let days = seconds / 86_400;
        if days == 1 {
            "Yesterday".to_owned()
        } else {
            format!("{days} days ago")
        }
    } else {
        created_at.get(..10).unwrap_or(created_at).to_owned()
    }
}

/// True when a notification link opens a lead page in the app.
pub fn note_has_link(link: &str) -> bool {
    link == "/sales/leads"
        || link == "/marketing/leads"
        || link.starts_with("/sales/leads/")
        || link.starts_with("/marketing/leads/")
}