use dioxus::prelude::*;

use crate::access::use_access;
use crate::assets::OWLY;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::hooks::use_auth::use_auth;
use crate::routes::Route;

/// Shown inside the signed-in shell when the open route is outside this account.
/// The browser URL stays on the link they tried, and that link is reported once.
#[component]
pub fn Unauthorized() -> Element {
    let route = use_route::<Route>();
    let path = route.to_string();
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let home = access.home();
    let report_path = path.clone();
    let report_staff_id = auth
        .session()
        .as_ref()
        .map(|session| session.staff.id.clone())
        .unwrap_or_default();
    let mut reported = use_signal(String::new);

    use_effect(use_reactive!(|(report_path, report_staff_id)| {
        if report_staff_id.is_empty() {
            return;
        }
        let key = format!("{report_staff_id}|{report_path}");
        if reported() == key {
            return;
        }
        reported.set(key);
        let user_id = report_staff_id;
        let link = report_path;
        spawn(async move {
            let _ = report_unauthorized(user_id, link).await;
        });
    }));

    rsx! {
        div { class: "nf",
            div { class: "nf-scene",
                div { class: "nf-bubble", role: "status",
                    p { class: "nf-bubble-title", "Hoo-hoo! This door is locked." }
                    p {
                        "You don't have access to "
                        code { "{path}" }
                        ". It sits outside your account."
                    }
                }

                div { class: "nf-owl-wrap",
                    span { class: "nf-code", "aria-hidden": "true", "403" }
                    img {
                        class: "nf-owl",
                        src: OWLY,
                        alt: "Owly, the Wise mascot",
                    }
                }
            }

            h1 { class: "nf-title", "Unauthorized access" }

            div { class: "nf-actions",
                PrimaryButton {
                    onclick: move |_| {
                        nav.push(home.clone());
                    },
                    "Take me home"
                }
                SecondaryButton { onclick: move |_| nav.go_back(), "Go back" }
            }
        }
    }
}

async fn report_unauthorized(user_id: String, link: String) -> Result<(), ()> {
    reqwest::Client::new()
        .post(crate::api_url("/api/audit/unauthorized"))
        .json(&serde_json::json!({
            "user_id": user_id,
            "link": link,
        }))
        .send()
        .await
        .map(|_| ())
        .map_err(|_| ())
}
