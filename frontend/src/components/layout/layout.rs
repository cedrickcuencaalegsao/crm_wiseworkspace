use dioxus::prelude::*;
use shared::APP_NAME;

use crate::assets::{BRAND, OWLY};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::routes::Route;

/// Layout for login, forgot password, and any other page that doesn't need a session.
/// Left: blue mascot panel. Right: white form panel.
#[component]
pub fn PublicLayout() -> Element {
    rsx! {
        main { class: "public-layout",
            section { class: "auth-hero", "aria-hidden": "true",
                div { class: "auth-hero-circle",
                    img { class: "auth-hero-owl", src: OWLY, alt: "" }
                }
            }

            section { class: "auth-panel",
                div { class: "auth-content",
                    img { class: "auth-logo", src: BRAND, alt: "{APP_NAME}" }
                    Outlet::<Route> {}
                }
            }
        }
    }
}

/// Layout for the client-facing portal.
#[component]
pub fn PortalLayout() -> Element {
    rsx! {
        main { class: "portal-layout", Outlet::<Route> {} }
    }
}

/// Layout for staff, admin, and super admin.
#[component]
pub fn AuthenticatedLayout() -> Element {
    rsx! {
        main { class: "authenticated-layout", Outlet::<Route> {} }
    }
}

/// Layout for unknown pages, app errors, and server errors.
#[component]
pub fn ErrorLayout() -> Element {
    rsx! {
        main { class: "error-layout", Outlet::<Route> {} }
    }
}

/// Friendly 404: Owly explains in a speech bubble that the page doesn't exist.
#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    let path = format!("/{}", segments.join("/"));
    let nav = navigator();

    rsx! {
        div { class: "nf",
            div { class: "nf-scene",
                div { class: "nf-bubble", role: "status",
                    p { class: "nf-bubble-title", "Hoo-hoo! I looked everywhere..." }
                    p {
                        "...but I couldn't find "
                        code { "{path}" }
                        ". It may have moved, or the link might have a typo."
                    }
                }

                div { class: "nf-owl-wrap",
                    span { class: "nf-code", "aria-hidden": "true", "404" }
                    img {
                        class: "nf-owl",
                        src: OWLY,
                        alt: "Owly, the Wise mascot",
                    }
                }
            }

            h1 { class: "nf-title", "Page not found" }

            div { class: "nf-actions",
                PrimaryButton {
                    onclick: move |_| {
                        nav.push(Route::AuthUI {});
                    },
                    "Take me home"
                }
                SecondaryButton { onclick: move |_| nav.go_back(), "Go back" }
            }
        }
    }
}