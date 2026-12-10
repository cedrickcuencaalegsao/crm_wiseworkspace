use dioxus::prelude::*;

use crate::assets::{COMPANY_LOGO, OWLY};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::owly::{use_owly_provider, OwlyChat};
use crate::routes::Route;

/// What Owly says above the form on each public page.
fn owly_greeting(route: &Route) -> &'static str {
    match route {
        Route::AuthUI {} => "Hoo! Welcome back. Sign in and let's get to work.",
        Route::RequestAccess {} => "New here? Tell me about yourself and I'll pass it to the admins.",
        Route::ForgetPassword {} => "No worries, it happens! I'll help you get back in.",
        Route::ConfirmOTP { .. } => "I just sent a code to your inbox. Go check it!",
        Route::ResetPassword { .. } => "Almost there! Pick a strong new password.",
        _ => "Hi there!",
    }
}

/// Layout for login, forgot password, and any other page that doesn't need a session.
/// Left: blue panel with the company logo. Right: Owly's speech bubble + the form.
/// Pages talk to the user through Owly (`use_owly()`): errors in red, good news in green.
#[component]
pub fn PublicLayout() -> Element {
    let route = use_route::<Route>();
    let greeting = owly_greeting(&route);

    // Shared with every page below. Whatever Owly said on the previous page is dropped
    // when the route changes, so he goes back to that page's greeting.
    let owly = use_owly_provider();
    use_effect(use_reactive!(|route| {
        let _ = &route;
        owly.clear();
    }));

    rsx! {
        main { class: "public-layout",
            section { class: "auth-hero",
                // Decorative wobbling shapes behind the logo
                div { class: "auth-blob auth-blob-1", "aria-hidden": "true" }
                div { class: "auth-blob auth-blob-2", "aria-hidden": "true" }
                div { class: "auth-blob auth-blob-3", "aria-hidden": "true" }

                img {
                    class: "auth-hero-logo",
                    src: COMPANY_LOGO,
                    alt: "WISE Immigration and Study Services",
                }
            }

            section { class: "auth-panel",
                div { class: "auth-content",
                    OwlyChat { greeting }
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