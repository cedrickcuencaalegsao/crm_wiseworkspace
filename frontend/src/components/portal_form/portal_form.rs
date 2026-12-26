use dioxus::prelude::*;

#[component]
pub fn TextField(
    label: String,
    value: String,
    on_input: EventHandler<String>,
    #[props(default)] placeholder: String,
    #[props(default = "text".to_owned())] input_type: String,
) -> Element {
    rsx! {
        label { class: "portal-field",
            span { "{label}" }
            input {
                r#type: "{input_type}",
                value: "{value}",
                placeholder: "{placeholder}",
                oninput: move |e: FormEvent| on_input.call(e.value()),
            }
        }
    }
}

#[component]
pub fn AreaField(label: String, value: String, on_input: EventHandler<String>) -> Element {
    rsx! {
        label { class: "portal-field portal-span-2",
            span { "{label}" }
            textarea {
                rows: "3",
                value: "{value}",
                oninput: move |e: FormEvent| on_input.call(e.value()),
            }
        }
    }
}

#[component]
pub fn SelectField(
    label: String,
    value: String,
    options: Vec<(String, String)>,
    on_input: EventHandler<String>,
) -> Element {
    rsx! {
        label { class: "portal-field",
            span { "{label}" }
            select {
                value: "{value}",
                onchange: move |e: FormEvent| on_input.call(e.value()),
                for (val, text) in options.iter() {
                    option { key: "{val}", value: "{val}", "{text}" }
                }
            }
        }
    }
}

#[component]
pub fn CheckField(label: String, checked: bool, on_change: EventHandler<bool>) -> Element {
    rsx! {
        label { class: "portal-check",
            input {
                r#type: "checkbox",
                checked,
                onchange: move |e: FormEvent| on_change.call(e.checked()),
            }
            span { "{label}" }
        }
    }
}

#[component]
pub fn Notice(tone: &'static str, text: String) -> Element {
    rsx! {
        p {
            class: "portal-notice portal-notice-{tone}",
            role: if tone == "error" { "alert" } else { "status" },
            "{text}"
        }
    }
}
