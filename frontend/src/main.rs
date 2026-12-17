<<<<<<< Updated upstream
mod access;
mod assets;
mod components;
mod finance_api;
mod hooks;
mod leads_api;
mod proposals_api;
mod live;
mod routes;
mod state;
mod views;

use assets::{
    DESIGN_CSS, FAVICON, INTER_BOLD, INTER_BOLD_ITALIC, INTER_MEDIUM, INTER_REGULAR, INTER_SEMIBOLD,
};
use dioxus::prelude::*;
use hooks::use_auth::use_auth_provider;
use routes::Route;
use shared::APP_NAME;
use state::use_workspace_provider;
=======
mod components;
mod routes;
mod views;

use dioxus::prelude::*;
use routes::Route;
use shared::APP_NAME;

const FAVICON: Asset = asset!("/assets/icons/owly.png");
>>>>>>> Stashed changes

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

/// Only the @font-face rules stay in Rust: dx renames font files with a hash,
/// and a static .css file can't know those names.
fn font_faces() -> String {
    format!(
        r#"
        @font-face {{ font-family: "Inter"; src: url("{INTER_REGULAR}") format("truetype");     font-weight: 400; font-style: normal; font-display: swap; }}
        @font-face {{ font-family: "Inter"; src: url("{INTER_MEDIUM}") format("truetype");      font-weight: 500; font-style: normal; font-display: swap; }}
        @font-face {{ font-family: "Inter"; src: url("{INTER_SEMIBOLD}") format("truetype");    font-weight: 600; font-style: normal; font-display: swap; }}
        @font-face {{ font-family: "Inter"; src: url("{INTER_BOLD}") format("truetype");        font-weight: 700; font-style: normal; font-display: swap; }}
        @font-face {{ font-family: "Inter"; src: url("{INTER_BOLD_ITALIC}") format("truetype"); font-weight: 700; font-style: italic; font-display: swap; }}
        "#
    )
}

#[component]
fn App() -> Element {
<<<<<<< Updated upstream
    let fonts = font_faces();
    use_auth_provider();
    use_workspace_provider();

    rsx! {
        document::Title { "{APP_NAME}" }
        document::Link { rel: "icon", r#type: "image/png", href: FAVICON }
        document::Style { "{fonts}" }
        document::Stylesheet { href: DESIGN_CSS }
=======
    rsx! {
        document::Title { "{APP_NAME}" }
        document::Link { rel: "icon", r#type: "image/png", href: FAVICON }
>>>>>>> Stashed changes

        Router::<Route> {}
    }
}
