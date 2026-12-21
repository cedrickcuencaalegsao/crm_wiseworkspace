//! Server-sent lead refresh and the notification socket.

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
