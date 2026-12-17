use dioxus::prelude::*;

/// Filled button: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE. Styles are in design.css (.btn-primary).

#[component]
pub fn PrimaryButton(
    children: Element,
    onclick: Option<EventHandler<MouseEvent>>,
    #[props(default = "button")] kind: &'static str,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
) -> Element {
    rsx! {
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

/// Outlined pill button: default BLUE, hover LIGHT_BLUE, pressed DARK_BLUE. Styles are in design.css (.btn-secondary).

#[component]
pub fn SecondaryButton(
    children: Element,
    onclick: Option<EventHandler<MouseEvent>>,
    #[props(default = "button")] kind: &'static str,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
) -> Element {
    rsx! {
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
