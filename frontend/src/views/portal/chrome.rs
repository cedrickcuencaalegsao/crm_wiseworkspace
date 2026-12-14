use dioxus::prelude::*;

use crate::hooks::use_auth::use_auth;
use crate::routes::Route;
use crate::state::use_workspace;

use super::locale::{use_portal_locale, PortalLang};

fn section_active(current: &Route, item: &Route) -> bool {
    match item {
        Route::ClientHome {} => matches!(current, Route::ClientHome {}),
        Route::ClientUpdates {} => matches!(current, Route::ClientUpdates {}),
        Route::ClientProposals {} => {
            matches!(
                current,
                Route::ClientProposals {} | Route::ClientProposal { .. }
            )
        }
        Route::ClientContracts {} => {
            matches!(
                current,
                Route::ClientContracts {} | Route::ClientContract { .. }
            )
        }
        Route::ClientPayments {} => matches!(current, Route::ClientPayments {}),
        Route::ClientDocuments {} => matches!(current, Route::ClientDocuments {}),
        Route::ClientProfile {} => matches!(current, Route::ClientProfile {}),
        Route::ClientMessages {} => matches!(current, Route::ClientMessages {}),
        Route::ClientReminders {} => matches!(current, Route::ClientReminders {}),
        _ => false,
    }
}

/// Logo row, section links, language, and sign-out for the signed-in portal.
#[component]
pub fn PortalChrome() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let nav = navigator();
    let auth = use_auth();
    let current = use_route::<Route>();
    let store = use_workspace();
    let name = store.map(|ws| {
        ws.portal_client()
            .map(|client| client.name.clone())
            .unwrap_or_default()
    });
    let items = vec![
        (text.dashboard, Route::ClientHome {}),
        (text.updates, Route::ClientUpdates {}),
        (text.proposals, Route::ClientProposals {}),
        (text.contracts, Route::ClientContracts {}),
        (text.payments, Route::ClientPayments {}),
        (text.documents, Route::ClientDocuments {}),
        (text.profile, Route::ClientProfile {}),
        (text.messages, Route::ClientMessages {}),
        (text.reminders, Route::ClientReminders {}),
    ];

    rsx! {
        img {
            class: "portal-bar-logo",
            src: crate::assets::COMPANY_LOGO,
            alt: "WISE Immigration and Study Services",
        }
        nav { class: "portal-nav", "aria-label": "{text.portal}",
            for (label, route) in items {
                Link {
                    key: "{label}",
                    class: if section_active(&current, &route) { "portal-nav-link is-active" } else { "portal-nav-link" },
                    to: route.clone(),
                    "aria-current": if section_active(&current, &route) { "page" } else { "false" },
                    "{label}"
                }
            }
        }
        div { class: "portal-bar-actions",
            if !name.is_empty() {
                span { class: "portal-bar-name", "{name}" }
            }
            div { class: "portal-lang",
                button {
                    class: if locale.lang() == PortalLang::En { "portal-lang-btn is-active" } else { "portal-lang-btn" },
                    r#type: "button",
                    onclick: move |_| locale.set(PortalLang::En),
                    "EN"
                }
                button {
                    class: if locale.lang() == PortalLang::Fil { "portal-lang-btn is-active" } else { "portal-lang-btn" },
                    r#type: "button",
                    onclick: move |_| locale.set(PortalLang::Fil),
                    "FIL"
                }
            }
            button {
                class: "portal-signout",
                r#type: "button",
                onclick: move |_| {
                    auth.sign_out();
                    nav.replace(Route::Landing {});
                },
                "{text.sign_out}"
            }
        }
    }
}
