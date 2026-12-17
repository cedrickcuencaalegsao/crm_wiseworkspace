use dioxus::prelude::*;
<<<<<<< Updated upstream

use crate::routes::Route;

/// Bold italic link: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE. Styles are in design.css (.hyperlink).
#[component]
pub fn Hyperlink(to: Route, children: Element, #[props(default)] class: String) -> Element {
    rsx! {
        Link { class: "hyperlink {class}", to, {children} }
=======
use shared::{BLUE, DARK_BLUE, LIGHT_BLUE};

use crate::routes::Route;

/// Styles for the hyperlink, built from the colors in `shared`.
fn hyperlink_css() -> String {
    format!(
        r#"
.hyperlink {{
    font-family: "Inter", system-ui, sans-serif;
    font-size: 1rem;
    font-weight: 700;
    font-style: italic;
    color: {BLUE};
    text-decoration: none;
    cursor: pointer;
    transition: color .15s ease;
}}
.hyperlink:hover  {{ color: {LIGHT_BLUE}; }}
.hyperlink:active {{ color: {DARK_BLUE}; }}
.hyperlink:focus-visible {{
    outline: 3px solid {LIGHT_BLUE};
    outline-offset: 2px;
    border-radius: 4px;
}}
"#
    )
}

/// Bold italic link: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE.
#[component]
pub fn Hyperlink(to: Route, children: Element, #[props(default)] class: String) -> Element {
    let css = hyperlink_css();

    rsx! {
        document::Style { "{css}" }
        Link {
            class: "hyperlink {class}",
            to,
            {children}
        }
>>>>>>> Stashed changes
    }
}
