mod components;
mod routes;
mod views;

use dioxus::prelude::*;
use routes::Route;
use shared::APP_NAME;

const FAVICON: Asset = asset!("/assets/icons/owly.png");

fn main() {
    launch(App);
}

/// Builds a full URL to the backend from the page's own origin.
fn api_url(path: &str) -> String {
    let origin = web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default();
    format!("{origin}{path}")
}

#[component]
fn App() -> Element {
    rsx! {
        document::Title { "{APP_NAME}" }
        document::Link { rel: "icon", r#type: "image/png", href: FAVICON }

        Router::<Route> {}
    }
}
