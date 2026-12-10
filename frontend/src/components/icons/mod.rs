use dioxus::prelude::*;

/// Renders a Lucide SVG inline so it follows CSS `color`.
/// Usage: `Icon { svg: icons::EYE, size: 18 }`
#[component]
pub fn Icon(
    svg: &'static str,
    #[props(default = 20)] size: u32,
    #[props(default)] class: String,
) -> Element {
    rsx! {
        span {
            class: "icon {class}",
            style: "--icon-size: {size}px",
            "aria-hidden": "true",
            dangerous_inner_html: svg,
        }
    }
}

// ---- Icons added by `make add-icon` (don't edit below by hand) ----
pub const EYE: &str = include_str!("../../../assets/icons/eye.svg");
pub const EYE_OFF: &str = include_str!("../../../assets/icons/eye-off.svg");
