use dioxus::prelude::*;
<<<<<<< Updated upstream

/// Filled button: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE. Styles are in design.css (.btn-primary).
=======
use shared::{BLUE, DARK_BLUE, LIGHT_BLUE, WHITE};

/// Styles for both button types, built from the colors in `shared`.
fn button_css() -> String {
    format!(
        r#"
.btn {{
    font-family: "Inter", system-ui, sans-serif;
    font-size: 1rem;
    font-weight: 600;
    padding: 14px 28px;
    cursor: pointer;
    transition: background-color .15s ease, border-color .15s ease,
                color .15s ease, transform .05s ease;
}}
.btn:active:not(:disabled) {{ transform: scale(0.98); }}
.btn:focus-visible {{ outline: 3px solid {LIGHT_BLUE}; outline-offset: 2px; }}
.btn:disabled {{ opacity: .5; cursor: not-allowed; }}

.btn-primary {{
    background: {BLUE};
    color: {WHITE};
    border: none;
    border-radius: 12px;
}}
.btn-primary:hover:not(:disabled)  {{ background: {LIGHT_BLUE}; }}
.btn-primary:active:not(:disabled) {{ background: {DARK_BLUE}; }}

.btn-secondary {{
    background: transparent;
    color: {BLUE};
    border: 2px solid {BLUE};
    border-radius: 999px;
}}
.btn-secondary:hover:not(:disabled) {{
    color: {LIGHT_BLUE};
    border-color: {LIGHT_BLUE};
}}
.btn-secondary:active:not(:disabled) {{
    color: {DARK_BLUE};
    border-color: {DARK_BLUE};
}}
"#
    )
}

/// Filled button: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE.
>>>>>>> Stashed changes
#[component]
pub fn PrimaryButton(
    children: Element,
    onclick: Option<EventHandler<MouseEvent>>,
    #[props(default = "button")] kind: &'static str,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
) -> Element {
<<<<<<< Updated upstream
    rsx! {
=======
    let css = button_css();

    rsx! {
        document::Style { "{css}" }
>>>>>>> Stashed changes
        button {
            class: "btn btn-primary {class}",
            r#type: kind,
            disabled,
            onclick: move |e| {
                if let Some(handler) = &onclick {
                    handler.call(e);
                }
            },
            {children}
        }
    }
}

<<<<<<< Updated upstream
/// Outlined pill button: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE. Styles are in design.css (.btn-secondary).
=======
/// Outlined pill button: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE.
>>>>>>> Stashed changes
#[component]
pub fn SecondaryButton(
    children: Element,
    onclick: Option<EventHandler<MouseEvent>>,
    #[props(default = "button")] kind: &'static str,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
) -> Element {
<<<<<<< Updated upstream
    rsx! {
=======
    let css = button_css();

    rsx! {
        document::Style { "{css}" }
>>>>>>> Stashed changes
        button {
            class: "btn btn-secondary {class}",
            r#type: kind,
            disabled,
            onclick: move |e| {
                if let Some(handler) = &onclick {
                    handler.call(e);
                }
            },
            {children}
        }
    }
}
