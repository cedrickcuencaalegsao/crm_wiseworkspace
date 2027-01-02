//! Server-sent lead refresh and the notification socket.
//! Also watches for deploy/maintenance signals and sends open tabs to the
//! real Nginx maintenance page (maintenance.html).

use std::cell::RefCell;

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
    BroadcastChannel, Headers, MessageEvent, ReadableStreamDefaultReader, Request, RequestInit,
    Response, Storage, WebSocket,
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

/// Live chat state shared by the staff shell: tick grows whenever the
/// notification WebSocket reports a portal chat change, and unread is the
/// number of unread client messages for the signed-in staff member.
#[derive(Clone, Copy)]
pub struct ChatLive {
    pub tick: Signal<u32>,
    pub unread: Signal<i64>,
    /// Grows whenever the WebSocket reports a client going online or offline.
    pub presence: Signal<u32>,
}

pub fn provide_chat_live() -> ChatLive {
    let live = ChatLive {
        tick: Signal::new(0),
        unread: Signal::new(0),
        presence: Signal::new(0),
    };
    use_context_provider(|| live);
    live
}

pub fn use_chat_live() -> ChatLive {
    use_context::<ChatLive>()
}

fn bump_chat(mut chat: Signal<u32>) {
    chat.with_mut(|tick| *tick = tick.saturating_add(1));
}

pub fn provide_toasts(toasts: Signal<Vec<LiveToast>>) {
    use_context_provider(|| toasts);
}

#[allow(dead_code)]
pub fn use_toasts() -> Signal<Vec<LiveToast>> {
    use_context()
}

/// Holds the notification socket open until `generation` changes.
/// The live event stream is shared by every tab in this browser, so opening
/// more tabs on http://localhost:8080 does not use up the browser's 6
/// HTTP/1.1 connections. The notification socket is a WebSocket and does not
/// count against that limit, so each signed-in tab keeps its own.
pub async fn run(
    token: String,
    mine: u64,
    generation: Signal<u64>,
    refresh: Signal<u32>,
    notes: Signal<Vec<LiveNote>>,
    toasts: Signal<Vec<LiveToast>>,
    chat: Signal<u32>,
    presence: Signal<u32>,
) {
    let token_for_socket = token.clone();
    let generation_for_socket = generation;
    spawn(async move {
        socket_loop(token_for_socket, mine, generation_for_socket, notes, toasts, chat, presence).await;
    });
    if ensure_shared() {
        register_signed(token, mine, generation, refresh);
        loop {
            if *generation.peek() != mine {
                unregister_signed(mine);
                return;
            }
            TimeoutFuture::new(500).await;
        }
    }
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
    chat: Signal<u32>,
    presence: Signal<u32>,
) {
    let mut delay = 1_000u32;
    loop {
        if *generation.peek() != mine {
            return;
        }
        let stayed = read_socket(&token, notes, toasts, chat, presence, mine, generation).await;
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
    chat: Signal<u32>,
    presence: Signal<u32>,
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
                apply_message(&text, notes, toasts, chat, presence);
            }
            Either::Right((None, _)) => break,
        }
    }
    socket.set_onmessage(None);
    socket.set_onclose(None);
    let _ = socket.close();
    true
}

fn apply_message(
    text: &str,
    mut notes: Signal<Vec<LiveNote>>,
    mut toasts: Signal<Vec<LiveToast>>,
    chat: Signal<u32>,
    presence: Signal<u32>,
) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let kind = value
        .get("type")
        .and_then(|item| item.as_str())
        .unwrap_or("");
    if kind == "chat" {
        bump_chat(chat);
        return;
    }
    if kind == "presence" {
        // A client went online or offline. Only the conversation list needs this.
        bump_chat(presence);
        return;
    }
    if kind == "snapshot" {
        let Some(items) = value.get("items").cloned() else {
            return;
        };
        if let Ok(rows) = serde_json::from_value::<Vec<LiveNote>>(items) {
            notes.set(rows);
        }
        // The snapshot is the first frame after the socket opens, also after a
        // reconnect. Chat changes sent while the socket was down are not
        // replayed, so reload chats now to catch up.
        bump_chat(chat);
        return;
    }
    if kind == "notification" {
        let Ok(note) = serde_json::from_value::<LiveNote>(value) else {
            return;
        };
        let mut is_new = false;
        notes.with_mut(|rows| {
            if let Some(existing) = rows.iter_mut().find(|row| row.id == note.id) {
                *existing = note.clone();
            } else {
                rows.insert(0, note.clone());
                is_new = true;
            }
        });
        if is_new {
            play_notification_sound(&note.id);
        }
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
// One live event stream per browser, shared across tabs on plain HTTP :8080.
// Chromium allows 6 HTTP/1.1 connections per origin, shared by all tabs.
// A leader tab holds the single SSE connection and forwards events through
// BroadcastChannel. Followers never open /api/events or /api/events/public.
// ---------------------------------------------------------------------------

const LIVE_CHANNEL: &str = "wise.live";
const LEADER_KEY: &str = "wise.live.leader";
const PEER_STALE_MS: f64 = 3_500.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamMode {
    None,
    Public,
    Signed,
}

struct Peer {
    id: String,
    token: Option<String>,
    seen: f64,
}

struct SignedTab {
    token: String,
    mine: u64,
    generation: Signal<u64>,
    refresh: Signal<u32>,
}

struct SharedLive {
    tab_id: String,
    started: bool,
    available: bool,
    channel: Option<BroadcastChannel>,
    _on_message: Option<Closure<dyn FnMut(MessageEvent)>>,
    leader: bool,
    peers: Vec<Peer>,
    signed: Option<SignedTab>,
    epoch: u64,
    mode: StreamMode,
    stream_token: Option<String>,
}

impl SharedLive {
    fn new() -> Self {
        Self {
            tab_id: String::new(),
            started: false,
            available: false,
            channel: None,
            _on_message: None,
            leader: false,
            peers: Vec::new(),
            signed: None,
            epoch: 0,
            mode: StreamMode::None,
            stream_token: None,
        }
    }
}

thread_local! {
    static SHARED: RefCell<SharedLive> = RefCell::new(SharedLive::new());
}

fn new_tab_id() -> String {
    format!(
        "{:x}-{:x}",
        (js_sys::Math::random() * 1_000_000_000_000_000.0) as u64,
        js_sys::Date::now() as u64
    )
}

fn local_store() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn read_lease() -> Option<(String, f64)> {
    let raw = local_store()?.get_item(LEADER_KEY).ok().flatten()?;
    let value = serde_json::from_str::<serde_json::Value>(&raw).ok()?;
    let id = value.get("id")?.as_str()?.to_owned();
    let at = value.get("at")?.as_f64()?;
    Some((id, at))
}

fn write_lease(id: &str, at: f64) {
    let Some(store) = local_store() else {
        return;
    };
    let body = serde_json::json!({ "id": id, "at": at }).to_string();
    let _ = store.set_item(LEADER_KEY, &body);
}

fn clear_lease_if_mine(id: &str) {
    let Some(store) = local_store() else {
        return;
    };
    if read_lease().is_some_and(|(owner, _)| owner == id) {
        let _ = store.remove_item(LEADER_KEY);
    }
}

fn post_bus(value: serde_json::Value) {
    SHARED.with(|shared| {
        if let Some(channel) = shared.borrow().channel.as_ref() {
            let _ = channel.post_message(&JsValue::from_str(&value.to_string()));
        }
    });
}

fn ensure_shared() -> bool {
    let already = SHARED.with(|shared| shared.borrow().started);
    if already {
        return SHARED.with(|shared| shared.borrow().available);
    }
    // Leader election needs localStorage. Without it, keep the old per-tab streams.
    if local_store().is_none() {
        SHARED.with(|shared| {
            let mut shared = shared.borrow_mut();
            shared.started = true;
            shared.available = false;
        });
        return false;
    }
    let Ok(channel) = BroadcastChannel::new(LIVE_CHANNEL) else {
        SHARED.with(|shared| {
            let mut shared = shared.borrow_mut();
            shared.started = true;
            shared.available = false;
        });
        return false;
    };
    let on_message = Closure::wrap(Box::new(move |event: MessageEvent| {
        if let Some(text) = event.data().as_string() {
            on_bus_message(&text);
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    channel.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    SHARED.with(|shared| {
        let mut shared = shared.borrow_mut();
        shared.tab_id = new_tab_id();
        shared.started = true;
        shared.available = true;
        shared.channel = Some(channel);
        shared._on_message = Some(on_message);
    });
    listen_pagehide();
    spawn(coordinator());
    true
}

fn listen_pagehide() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = Closure::wrap(Box::new(move || {
        leave_tab();
    }) as Box<dyn FnMut()>);
    let _ = window.add_event_listener_with_callback("pagehide", callback.as_ref().unchecked_ref());
    callback.forget();
}

fn leave_tab() {
    let (id, leader) = SHARED.with(|shared| {
        let shared = shared.borrow();
        (shared.tab_id.clone(), shared.leader)
    });
    if leader {
        clear_lease_if_mine(&id);
    }
    post_bus(serde_json::json!({ "k": "bye", "id": id }));
}

fn register_signed(token: String, mine: u64, generation: Signal<u64>, refresh: Signal<u32>) {
    SHARED.with(|shared| {
        shared.borrow_mut().signed = Some(SignedTab {
            token,
            mine,
            generation,
            refresh,
        });
    });
    announce();
}

fn unregister_signed(mine: u64) {
    SHARED.with(|shared| {
        let mut shared = shared.borrow_mut();
        if shared
            .signed
            .as_ref()
            .is_some_and(|signed| signed.mine == mine)
        {
            shared.signed = None;
        }
    });
    announce();
}

fn own_token() -> Option<String> {
    SHARED.with(|shared| {
        let shared = shared.borrow();
        let signed = shared.signed.as_ref()?;
        if *signed.generation.peek() != signed.mine {
            return None;
        }
        Some(signed.token.clone())
    })
}

fn announce() {
    let (id, token) = SHARED.with(|shared| {
        let shared = shared.borrow();
        (shared.tab_id.clone(), own_token())
    });
    post_bus(serde_json::json!({ "k": "here", "id": id, "token": token }));
}

fn on_bus_message(text: &str) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let kind = value.get("k").and_then(|item| item.as_str()).unwrap_or("");
    let id = value
        .get("id")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .to_owned();
    match kind {
        "here" => {
            if id.is_empty() {
                return;
            }
            let token = value
                .get("token")
                .and_then(|item| item.as_str())
                .filter(|token| !token.is_empty())
                .map(str::to_owned);
            let now = js_sys::Date::now();
            SHARED.with(|shared| {
                let mut shared = shared.borrow_mut();
                if let Some(peer) = shared.peers.iter_mut().find(|peer| peer.id == id) {
                    peer.token = token;
                    peer.seen = now;
                } else {
                    shared.peers.push(Peer {
                        id,
                        token,
                        seen: now,
                    });
                }
            });
        }
        "bye" => {
            SHARED.with(|shared| {
                shared.borrow_mut().peers.retain(|peer| peer.id != id);
            });
        }
        "sse" => {
            let event = value
                .get("event")
                .and_then(|item| item.as_str())
                .unwrap_or("");
            let data = value
                .get("data")
                .and_then(|item| item.as_str())
                .unwrap_or("");
            handle_sse_locally(event, data);
        }
        "ask" => announce(),
        _ => {}
    }
}

fn handle_sse_locally(event: &str, data: &str) {
    if event != "refresh" {
        return;
    }
    if resource_is_leads(data) {
        SHARED.with(|shared| {
            let shared = shared.borrow();
            let Some(signed) = shared.signed.as_ref() else {
                return;
            };
            if *signed.generation.peek() != signed.mine {
                return;
            }
            let mut refresh = signed.refresh;
            refresh.with_mut(|tick| *tick = tick.saturating_add(1));
        });
    }
    match deploy_signal(data) {
        Some(DeploySignal::Maintenance) => {
            spawn(async move {
                check_maintenance().await;
            });
        }
        Some(DeploySignal::Updated) => {
            spawn(async move {
                reload_if_live().await;
            });
        }
        None => {}
    }
}

fn deliver_sse(event: &str, data: &str) {
    handle_sse_locally(event, data);
    post_bus(serde_json::json!({ "k": "sse", "event": event, "data": data }));
}

fn chosen_token() -> Option<String> {
    if let Some(token) = own_token() {
        return Some(token);
    }
    SHARED.with(|shared| {
        shared
            .borrow()
            .peers
            .iter()
            .find_map(|peer| peer.token.clone())
    })
}

fn elect(now: f64) {
    let id = SHARED.with(|shared| shared.borrow().tab_id.clone());
    let claim = match read_lease() {
        None => true,
        Some((owner, _)) if owner == id => true,
        Some((_, at)) if now - at > PEER_STALE_MS => true,
        Some(_) => false,
    };
    if claim {
        write_lease(&id, now);
    }
    let leader = read_lease().is_some_and(|(owner, _)| owner == id);
    SHARED.with(|shared| shared.borrow_mut().leader = leader);
}

fn stream_should_stop(epoch: u64) -> bool {
    SHARED.with(|shared| {
        let shared = shared.borrow();
        !shared.leader || shared.epoch != epoch
    })
}

async fn coordinator() {
    post_bus(serde_json::json!({ "k": "ask" }));
    loop {
        let now = js_sys::Date::now();
        SHARED.with(|shared| {
            shared
                .borrow_mut()
                .peers
                .retain(|peer| now - peer.seen <= PEER_STALE_MS);
        });
        elect(now);
        let leader = SHARED.with(|shared| shared.borrow().leader);
        let token = if leader { chosen_token() } else { None };
        let desired = if !leader {
            StreamMode::None
        } else if token.is_some() {
            StreamMode::Signed
        } else {
            StreamMode::Public
        };
        let restart = SHARED.with(|shared| {
            let shared = shared.borrow();
            shared.mode != desired || shared.stream_token != token
        });
        if restart {
            let epoch = SHARED.with(|shared| {
                let mut shared = shared.borrow_mut();
                shared.epoch = shared.epoch.saturating_add(1);
                shared.mode = desired;
                shared.stream_token = token.clone();
                shared.epoch
            });
            if desired != StreamMode::None {
                spawn(leader_stream(epoch, desired, token));
            }
        }
        announce();
        TimeoutFuture::new(1_000).await;
    }
}

async fn leader_stream(epoch: u64, mode: StreamMode, token: Option<String>) {
    let mut delay = 1_000u32;
    let mut failures = 0u32;
    loop {
        if stream_should_stop(epoch) {
            return;
        }
        let stayed = match mode {
            StreamMode::Public => read_public_shared(epoch).await,
            StreamMode::Signed => read_signed_shared(epoch, token.as_deref().unwrap_or("")).await,
            StreamMode::None => return,
        };
        if stream_should_stop(epoch) {
            return;
        }
        if stayed {
            delay = 1_000;
            failures = 0;
        } else {
            failures = failures.saturating_add(1);
            delay = (delay.saturating_mul(2)).min(15_000);
        }
        if failures >= 2 {
            check_maintenance().await;
        }
        TimeoutFuture::new(delay).await;
    }
}

async fn read_signed_shared(epoch: u64, token: &str) -> bool {
    let Some(reader) = open_event_stream(token).await else {
        return false;
    };
    check_maintenance().await;
    pump_sse(&reader, epoch, true).await
}

async fn read_public_shared(epoch: u64) -> bool {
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
    check_maintenance().await;
    pump_sse(&reader, epoch, false).await
}

/// Reads one SSE body. Keeps a single pending read while the stop check ticks,
/// so an idle stream is not restarted every second.
async fn pump_sse(reader: &ReadableStreamDefaultReader, epoch: u64, signed: bool) -> bool {
    let mut buf = String::new();
    loop {
        if stream_should_stop(epoch) {
            let _ = JsFuture::from(reader.cancel()).await;
            return false;
        }
        let read = JsFuture::from(reader.read());
        futures::pin_mut!(read);
        let chunk = loop {
            let tick = TimeoutFuture::new(500);
            futures::pin_mut!(tick);
            match select(read.as_mut(), tick).await {
                Either::Left((chunk, _)) => break chunk,
                Either::Right(_) => {
                    if stream_should_stop(epoch) {
                        let _ = JsFuture::from(reader.cancel()).await;
                        return false;
                    }
                }
            }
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
            if !signed && event != "refresh" {
                continue;
            }
            deliver_sse(&event, &data);
        }
    }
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
/// When tabs can talk to each other, only the leader tab opens the stream.
pub async fn watch_deploy() {
    // Catch maintenance that started before this tab loaded.
    check_maintenance().await;
    if ensure_shared() {
        loop {
            TimeoutFuture::new(60_000).await;
        }
    }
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
        || link == "/chats"
        || link.starts_with("/chats?")
}

/// Portal-wide live listener: plays the notification sound when a staff reply
/// creates a portal notification, and refreshes the updates list.
pub async fn watch_portal_notifications(token: String, mut tick: Signal<u32>) {
    install_sound_unlock();
    let mut delay = 1_000u32;
    loop {
        let stayed = read_portal_stream(&token, Some(&mut tick), true).await;
        delay = if stayed { 1_000 } else { (delay.saturating_mul(2)).min(15_000) };
        TimeoutFuture::new(delay).await;
    }
}

struct CancelReaderOnDrop(ReadableStreamDefaultReader);

impl Drop for CancelReaderOnDrop {
    fn drop(&mut self) {
        let _ = self.0.cancel();
    }
}

async fn read_portal_stream(
    token: &str,
    reload: Option<&mut Signal<u32>>,
    sound: bool,
) -> bool {
    let Ok(headers) = Headers::new() else {
        return false;
    };
    if headers
        .set("Authorization", &format!("Bearer {token}"))
        .is_err()
    {
        return false;
    }
    let _ = headers.set("Accept", "text/event-stream");
    let opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_headers(headers.as_ref());
    let Ok(request) =
        Request::new_with_str_and_init(&crate::api_url("/api/portal/events"), &opts)
    else {
        return false;
    };
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(response) = JsFuture::from(window.fetch_with_request(&request)).await else {
        return false;
    };
    let Ok(response) = response.dyn_into::<Response>() else {
        return false;
    };
    if !response.ok() {
        return false;
    }
    let Some(body) = response.body() else {
        return false;
    };
    let Ok(reader) = ReadableStreamDefaultReader::new(&body) else {
        return false;
    };
    // Close the stream when this task is dropped (logout, leaving the portal,
    // or the watcher being restarted). Dropping the reader alone leaves the
    // HTTP request open, and leaked streams use up the browser's 6 HTTP/1.1
    // connections, so later requests such as sending a message stall.
    let _close_on_drop = CancelReaderOnDrop(reader.clone());
    // Catch up on anything missed while disconnected.
    let mut reload = reload;
    if let Some(reload) = reload.as_deref_mut() {
        reload.with_mut(|tick| *tick = tick.saturating_add(1));
    }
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
            if event == "chat" || event == "presence" {
                if let Some(reload) = reload.as_deref_mut() {
                    reload.with_mut(|tick| *tick = tick.saturating_add(1));
                }
            } else if event == "notification" && sound {
                let id = serde_json::from_str::<serde_json::Value>(&data)
                    .ok()
                    .and_then(|value| value.get("id").and_then(|id| id.as_str()).map(str::to_owned))
                    .unwrap_or_default();
                play_notification_sound(&id);
                if let Some(reload) = reload.as_deref_mut() {
                    reload.with_mut(|tick| *tick = tick.saturating_add(1));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Notification sound
// ---------------------------------------------------------------------------
// A short two-tone chime generated with the Web Audio API, so no audio file is
// needed. Browsers only allow audio after the user interacts with the page, so
// the context is created or resumed on the first click or key press. Sounds
// requested before that are dropped quietly. Across tabs, each notification id
// plays once: the first tab to claim it records it in localStorage.

thread_local! {
    static AUDIO: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    static AUDIO_READY: RefCell<bool> = const { RefCell::new(false) };
    static UNLOCK_INSTALLED: RefCell<bool> = const { RefCell::new(false) };
/// A notification that arrived before the first click or key press.
static PENDING_SOUND: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn audio_context() -> Option<JsValue> {
    AUDIO.with(|slot| {
        if let Some(ctx) = slot.borrow().as_ref() {
            return Some(ctx.clone());
        }
        let window = web_sys::window()?;
        let ctor = js_sys::Reflect::get(&window, &JsValue::from_str("AudioContext")).ok()?;
        let ctor: js_sys::Function = ctor.dyn_into().ok()?;
        let ctx = js_sys::Reflect::construct(&ctor, &js_sys::Array::new()).ok()?;
        *slot.borrow_mut() = Some(ctx.clone());
        Some(ctx)
    })
}

fn call_method(target: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    let method: js_sys::Function = js_sys::Reflect::get(target, &JsValue::from_str(name))
        .ok()?
        .dyn_into()
        .ok()?;
    match args {
        [] => method.call0(target).ok(),
        [a] => method.call1(target, a).ok(),
        [a, b] => method.call2(target, a, b).ok(),
        [a, b, c] => method.call3(target, a, b, c).ok(),
        _ => None,
    }
}

fn context_running(ctx: &JsValue) -> bool {
    js_sys::Reflect::get(ctx, &JsValue::from_str("state"))
        .ok()
        .and_then(|state| state.as_string())
        .is_some_and(|state| state == "running")
}

fn play_pending_sound() {
    let pending = PENDING_SOUND.with(|slot| slot.borrow_mut().take());
    if let Some(id) = pending {
        play_notification_sound(&id);
    }
}

fn unlock_audio() {
    let Some(ctx) = audio_context() else {
        return;
    };
    if context_running(&ctx) {
        AUDIO_READY.with(|ready| *ready.borrow_mut() = true);
        play_pending_sound();
        return;
    }
    if let Some(promise) = call_method(&ctx, "resume", &[]) {
        if let Ok(promise) = promise.dyn_into::<js_sys::Promise>() {
            spawn(async move {
                if JsFuture::from(promise).await.is_ok() {
                    AUDIO_READY.with(|ready| *ready.borrow_mut() = true);
                    play_pending_sound();
                }
            });
        }
    }
}

/// Listens for the first user interaction so notification sounds may play.
pub fn install_sound_unlock() {
    let installed = UNLOCK_INSTALLED.with(|flag| {
        let was = *flag.borrow();
        *flag.borrow_mut() = true;
        was
    });
    if installed {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    for name in ["pointerdown", "keydown", "touchstart"] {
        let handler = Closure::wrap(Box::new(move || unlock_audio()) as Box<dyn FnMut()>);
        let _ = window.add_event_listener_with_callback(name, handler.as_ref().unchecked_ref());
        handler.forget();
    }
}

/// True when this tab is the first to play this notification.
fn claim_sound(id: &str) -> bool {
    if id.is_empty() {
        return true;
    }
    let Some(store) = local_store() else {
        return true;
    };
    let key = format!("wise.notification.sound.{id}");
    if store.get_item(&key).ok().flatten().is_some() {
        return false;
    }
    let _ = store.set_item(&key, &js_sys::Date::now().to_string());
    true
}

fn tone(ctx: &JsValue, frequency: f64, start: f64, duration: f64) {
    let Some(osc) = call_method(ctx, "createOscillator", &[]) else {
        return;
    };
    let Some(gain) = call_method(ctx, "createGain", &[]) else {
        return;
    };
    let _ = js_sys::Reflect::set(&osc, &JsValue::from_str("type"), &JsValue::from_str("sine"));
    if let Ok(freq) = js_sys::Reflect::get(&osc, &JsValue::from_str("frequency")) {
        let _ = js_sys::Reflect::set(&freq, &JsValue::from_str("value"), &JsValue::from_f64(frequency));
    }
    if let Ok(param) = js_sys::Reflect::get(&gain, &JsValue::from_str("gain")) {
        let _ = call_method(&param, "setValueAtTime", &[JsValue::from_f64(0.0001), JsValue::from_f64(start)]);
        let _ = call_method(
            &param,
            "exponentialRampToValueAtTime",
            &[JsValue::from_f64(0.18), JsValue::from_f64(start + 0.02)],
        );
        let _ = call_method(
            &param,
            "exponentialRampToValueAtTime",
            &[JsValue::from_f64(0.0001), JsValue::from_f64(start + duration)],
        );
    }
    let Some(destination) = js_sys::Reflect::get(ctx, &JsValue::from_str("destination")).ok() else {
        return;
    };
    let _ = call_method(&osc, "connect", std::slice::from_ref(&gain));
    let _ = call_method(&gain, "connect", &[destination]);
    let _ = call_method(&osc, "start", &[JsValue::from_f64(start)]);
    let _ = call_method(&osc, "stop", &[JsValue::from_f64(start + duration + 0.05)]);
}

/// Plays the notification chime for a notification that arrived live.
/// Does nothing when audio is still locked or another tab already played it.
pub fn play_notification_sound(id: &str) {
    install_sound_unlock();
    let Some(ctx) = audio_context() else {
        return;
    };
    if !context_running(&ctx) {
        // Audio is locked until the first click or key press. Remember the
        // latest notification and play it once audio is unlocked.
        PENDING_SOUND.with(|slot| *slot.borrow_mut() = Some(id.to_owned()));
        return;
    }
    if !claim_sound(id) {
        return;
    }
    let now = js_sys::Reflect::get(&ctx, &JsValue::from_str("currentTime"))
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);
    tone(&ctx, 880.0, now, 0.18);
    tone(&ctx, 1174.66, now + 0.16, 0.28);
}
