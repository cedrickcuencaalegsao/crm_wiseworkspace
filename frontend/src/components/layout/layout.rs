use dioxus::prelude::*;
use shared::APP_NAME;

use crate::routes::Route;

/// Layout for login, forgot password, and any other page that doesn't need a session.
#[component]
pub fn PublicLayout() -> Element {
    rsx! {
        document::Stylesheet { href: asset!("/assets/auth.css") }

        main { class: "public-layout",
            div { class: "auth-card",
                div { class: "auth-brand", "{APP_NAME}" }
                Outlet::<Route> {}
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
        document::Stylesheet { href: asset!("/assets/auth.css") }
        main { class: "error-layout", Outlet::<Route> {} }
    }
}

#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    let path = format!("/{}", segments.join("/"));
    let nav = navigator();

    rsx! {
        div { class: "not-found",
            h1 { "404" }
            h2 { "Page not found" }
            p { "Nothing exists at " code { "{path}" } "." }

            div { class: "not-found-actions",
                Link { to: Route::AuthUI {}, "Go to login" }
                button { onclick: move |_| nav.go_back(), "Go back" }
            }
        }
    }
}
