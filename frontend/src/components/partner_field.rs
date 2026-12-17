use std::cell::Cell;
use std::rc::Rc;

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;

use super::portal_form::{SelectField, TextField};

/// Searchable school or company picker. Options come from `GET /api/partners`.
#[component]
pub fn PartnerField(
    partner_id: String,
    partner_label: String,
    on_select: EventHandler<(String, String)>,
) -> Element {
    let auth = crate::hooks::use_auth::use_auth();
    let mut kind = use_signal(|| "school".to_owned());
    let mut query = use_signal(String::new);
    let mut rows = use_signal(Vec::<crate::leads_api::PartnerOption>::new);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(String::new);
    let generation = use_hook(|| Rc::new(Cell::new(0u32)));
    let kinds = vec![
        ("school".to_owned(), "School".to_owned()),
        ("company".to_owned(), "Company".to_owned()),
    ];

    use_effect(move || {
        let kind_now = kind();
        let query_now = query();
        let ticket = generation.get().saturating_add(1);
        generation.set(ticket);
        let generation = generation.clone();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            error.set("Sign in to continue.".to_owned());
            return;
        };
        loading.set(true);
        spawn(async move {
            TimeoutFuture::new(200).await;
            if generation.get() != ticket {
                return;
            }
            match crate::leads_api::fetch_partners(&token, &kind_now, query_now.trim()).await {
                Ok(found) => {
                    if generation.get() != ticket {
                        return;
                    }
                    rows.set(found);
                    error.set(String::new());
                }
                Err(failure) => {
                    if generation.get() != ticket {
                        return;
                    }
                    rows.set(Vec::new());
                    error.set(failure.message);
                }
            }
            if generation.get() == ticket {
                loading.set(false);
            }
        });
    });

    let selected = partner_id.clone();
    let label = partner_label.clone();
    let matches = rows();

    rsx! {
        div { class: "portal-span-2 partner-field",
            SelectField {
                label: "Partner type".to_owned(),
                value: kind(),
                options: kinds,
                on_input: move |value| {
                    if value != kind() {
                        kind.set(value);
                        query.set(String::new());
                        on_select.call((String::new(), String::new()));
                    }
                },
            }
            TextField {
                label: "Search partners".to_owned(),
                value: query(),
                placeholder: "Type a name".to_owned(),
                on_input: move |value| query.set(value),
            }
            if !label.is_empty() {
                p { class: "page-sub",
                    "Selected: {label}"
                    button {
                        class: "card-link",
                        r#type: "button",
                        onclick: move |_| on_select.call((String::new(), String::new())),
                        "Clear"
                    }
                }
            }
            if loading() {
                p { class: "page-sub", "Loading partners..." }
            } else if !error().is_empty() {
                p { class: "page-sub", "{error}" }
            } else if matches.is_empty() {
                p { class: "page-sub", "No partners match." }
            } else {
                ul { class: "partner-matches",
                    for partner in matches.iter() {
                        li { key: "{partner.id}",
                            button {
                                class: if partner.id == selected { "card-link partner-match partner-match-selected" } else { "card-link partner-match" },
                                r#type: "button",
                                onclick: {
                                    let id = partner.id.clone();
                                    let name = partner_choice_label(partner);
                                    move |_| on_select.call((id.clone(), name.clone()))
                                },
                                "{partner_choice_label(partner)}"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn partner_choice_label(partner: &crate::leads_api::PartnerOption) -> String {
    if partner.city.trim().is_empty() {
        partner.name.clone()
    } else {
        format!("{} · {}", partner.name, partner.city)
    }
}
