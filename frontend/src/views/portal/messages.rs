use dioxus::prelude::*;

use crate::components::buttons::PrimaryButton;
use crate::components::icons;
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{fetch_messages, send_message, MessagesThread, PortalApiError};
use crate::routes::Route;

use super::locale::use_portal_locale;
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

/// Up to two initials from a name: "Maria Santos" -> "MS".
fn consultant_initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(c) = word.chars().next() {
            out.extend(c.to_uppercase());
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

/// C.9 — Direct chat with assigned consultant, persisted in PostgreSQL with live polling.
#[component]
pub fn ClientMessages() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut thread = use_signal(|| None::<MessagesThread>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut draft = use_signal(String::new);
    let mut sending = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);
    let mut seen_last = use_signal(String::new);
    // Counts thread loads, so a slow older response cannot overwrite a newer one.
    let mut thread_loads = use_signal(|| 0u64);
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
                if let Some(end) = document.get_element_by_id("portal-chat-end") {
                    end.scroll_into_view();
                }
            }
        });
    });

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        let load = thread_loads.peek().saturating_add(1);
        thread_loads.set(load);
        spawn(async move {
            match fetch_messages(&session.access_token).await {
                Ok(t) => {
                    if *thread_loads.peek() != load {
                        return;
                    }
                    if thread.peek().as_ref() != Some(&t) {
                        thread.set(Some(t));
                    }
                    loading.set(false);
                    error.set(None);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    if thread().is_none() {
                        error.set(Some(msg));
                    }
                    loading.set(false);
                }
            }
        });
    });

    // Fallback refresh every 5 seconds. Live events over SSE normally show a
    // consultant's reply at once; this catches a reply whose live event was
    // missed, so no page refresh is needed. It also lets a consultant whose
    // connection dropped without closing stop showing as online.
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(5_000).await;
            reload += 1;
        }
    });

    // Live updates over SSE (/api/portal/events): the portal chrome keeps one
    // stream open for the whole portal and bumps its tick on chat and presence
    // events. Reuse that tick instead of opening a second stream, so a tab
    // does not hold two of the browser's 6 HTTP/1.1 connections.
    let notice_tick = super::chrome::use_portal_notice_tick();
    let seen_notice = use_hook(|| CopyValue::new(None::<u32>));
    use_effect(move || {
        let Some(tick) = notice_tick else {
            return;
        };
        let current = tick();
        let mut seen_notice = seen_notice;
        let previous = *seen_notice.peek();
        seen_notice.set(Some(current));
        // The first run only records the tick; the load effect already fetched.
        if previous.is_some_and(|previous| previous != current) {
            reload += 1;
        }
    });

    let on_send = move |evt: Event<FormData>| {
        evt.prevent_default();
        let body = draft().trim().to_owned();
        if body.is_empty() || sending() {
            return;
        }
        let Some(session) = auth.client() else {
            return;
        };
        sending.set(true);
        spawn(async move {
            match send_message(&session.access_token, &body).await {
                Ok(msg) => {
                    draft.set(String::new());
                    if let Some(mut cur) = thread() {
                        // The live reload may already have added this message.
                        if !cur.messages.iter().any(|existing| existing.id == msg.id) {
                            cur.messages.push(msg);
                            thread.set(Some(cur));
                        }
                    } else {
                        reload += 1;
                    }
                    sending.set(false);
                }
                Err(err) => {
                    error.set(Some(err.message().to_owned()));
                    sending.set(false);
                }
            }
        });
    };

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.messages}" }
                p { class: "page-sub", "{text.messages_sub}" }
            }

            if loading() && thread().is_none() {
                PortalSkeleton { kind: SkeletonKind::Chat, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button { class: "portal-profile-retry", r#type: "button", onclick: move |_| reload += 1, "{text.retry}" }
                }
            } else if let Some(t) = thread() {
                div { class: "card portal-chat-card",
                    div { class: "portal-chat-head",
                        div { class: "chat-person",
                            span { class: "chat-avatar-wrap", title: if t.consultant_online { "Online" } else { "Offline" },
                                span { class: "avatar chat-avatar", "aria-hidden": "true", "{consultant_initials(&t.consultant_name)}" }
                                span {
                                    class: if t.consultant_online { "chat-presence-dot is-online" } else { "chat-presence-dot" },
                                    "aria-label": if t.consultant_online { "Online" } else { "Offline" },
                                }
                            }
                            div {
                                strong { "{t.consultant_name}" }
                                p { class: "portal-profile-meta chat-presence-line",
                                    span {
                                        class: if t.consultant_online { "chat-presence is-online" } else { "chat-presence" },
                                        if t.consultant_online { "Online" } else { "Offline" }
                                    }
                                    " · {t.consultant_role}"
                                }
                            }
                        }
                    }

                    div { class: "portal-chat-list",
                        if t.messages.is_empty() {
                            PortalEmptyState {
                                icon: icons::MESSAGE_SQUARE,
                                title: "No Messages Yet",
                                text: "Say hello to start a conversation with your consultant. Ask a question, share an update, or request help with your case.",
                            }
                        } else {
                            for m in t.messages.iter() {
                                div {
                                    key: "{m.id}",
                                    class: if m.direction == "inbound" {
                                        "portal-chat-bubble is-mine"
                                    } else {
                                        "portal-chat-bubble is-theirs"
                                    },
                                    div { class: "portal-chat-meta",
                                        strong { "{m.sender_name}" }
                                        span { "{locale.fmt_date(&m.created_at)}" }
                                    }
                                    p { "{m.body}" }
                                }
                            }
                            div { id: "portal-chat-end", class: "chat-end" }
                        }
                    }

                    form { class: "portal-chat-form", onsubmit: on_send,
                        input {
                            class: "portal-chat-input",
                            r#type: "text",
                            placeholder: "Write a message to your consultant…",
                            "aria-label": "Message to your consultant",
                            value: "{draft}",
                            oninput: move |evt: Event<FormData>| draft.set(evt.value()),
                        }
                        PrimaryButton {
                            kind: "submit",
                            disabled: sending() || draft().trim().is_empty(),
                            if sending() { "Sending…" } else { "{text.send}" }
                        }
                    }
                }
            }
        }
    }
}
