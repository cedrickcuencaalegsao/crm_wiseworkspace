use dioxus::prelude::*;

use crate::routes::Route;

/// Bold italic link: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE. Styles are in design.css (.hyperlink).
#[component]
pub fn Hyperlink(to: Route, children: Element, #[props(default)] class: String) -> Element {
    rsx! {
        Link { class: "hyperlink {class}", to, {children} }
    }
}
