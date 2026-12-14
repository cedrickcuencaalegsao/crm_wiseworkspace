use dioxus::prelude::*;

use crate::components::buttons::PrimaryButton;
use crate::components::portal_form::{AreaField, Notice};
use crate::state::{use_workspace, PORTAL_CLIENT_ID};

use super::locale::{format_portal_date, use_portal_locale};

#[component]
pub fn ClientMessages() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let mut body = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let ws = store.snapshot();
    let Some(client) = ws.portal_client() else {
        return rsx! { p { class: "page-sub", "{text.missing_client}" } };
    };
    let officer = ws.staff_name(&client.case_officer);
    let messages = ws
        .threads
        .iter()
        .find(|thread| thread.client_id == PORTAL_CLIENT_ID && thread.channel == "portal")
        .map(|thread| thread.messages.clone())
        .unwrap_or_default();

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.messages}" }
                p { class: "page-sub", "{text.messages_sub} {officer}" }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            section { class: "card",
                ul {
                    if messages.is_empty() {
                        li { "{text.messages_sub}" }
                    }
                    for message in messages.iter() {
                        li { key: "{message.id}",
                            if message.from_client { "{text.you}" } else { "{text.officer}" }
                            " · {format_portal_date(&message.at, lang)}: {message.body}"
                        }
                    }
                }
                AreaField {
                    label: text.message.to_owned(),
                    value: body(),
                    on_input: move |value| body.set(value),
                }
                PrimaryButton {
                    onclick: move |_| {
                        match store.update(|ws| ws.client_message(&body())) {
                            Ok(()) => {
                                body.set(String::new());
                                tone.set("ok");
                                notice.set("Sent.".to_owned());
                            }
                            Err(err) => {
                                tone.set("error");
                                notice.set(err);
                            }
                        }
                    },
                    "{text.send}"
                }
            }
        }
    }
}
