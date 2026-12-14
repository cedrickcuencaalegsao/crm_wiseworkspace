use dioxus::prelude::*;

use crate::components::buttons::PrimaryButton;
use crate::routes::Route;

/// Public front door. The logo and Owly come from `PublicLayout`.
#[component]
pub fn Landing() -> Element {
    let nav = navigator();

    rsx! {
        h1 { "Wise Workspace" }
        p { class: "auth-subtitle",
            "WISE Immigration and Study Services."
            br {}
            "Think Visa. Think Wise."
        }
        PrimaryButton {
            class: "auth-action",
            onclick: move |_| {
                nav.push(Route::ClientAuth {});
            },
            "Sign in"
        }
    }
}

/// Signed-in client home. The logo bar comes from `PortalLayout`.
#[component]
pub fn ClientHome() -> Element {
    rsx! {
        header { class: "page-header",
            h1 { class: "page-title", "Welcome" }
            p { class: "page-sub", "You're signed in to the client portal." }
        }
    }
}
