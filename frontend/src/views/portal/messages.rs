use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;

use crate::components::buttons::PrimaryButton;
use crate::components::icons;
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{fetch_messages, send_message, MessagesThread, PortalApiError};
use crate::routes::Route;

use super::locale::use_portal_locale;
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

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

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        spawn(async move {
            match fetch_messages(&session.access_token).await {
                Ok(t) => {
                    thread.set(Some(t));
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

    // Gentle 12s poll so consultant replies appear live
    use_effect(move || {
        spawn(async move {
            loop {
                TimeoutFuture::new(12_000).await;
                if auth.client().is_none() {
                    break;
                }
                reload += 1;
            }
        });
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
                        cur.messages.push(msg);
                        thread.set(Some(cur));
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
                        div {
                            strong { "{t.consultant_name}" }
                            p { class: "portal-profile-meta", "{t.consultant_role}" }
                        }
                        button {
                            class: "portal-mini-btn",
                            r#type: "button",
                            onclick: move |_| reload += 1,
                            "Refresh"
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
