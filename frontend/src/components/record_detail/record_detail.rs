use dioxus::prelude::*;

#[component]
pub fn RecordDetail(title: String, children: Element) -> Element {
    rsx! {
        section { class: "card portal-detail",
            header { class: "card-head",
                h3 { class: "card-title", "{title}" }
            }
            div { class: "portal-detail-body", {children} }
        }
    }
}
