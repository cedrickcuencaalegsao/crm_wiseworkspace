use dioxus::prelude::*;

use crate::state::use_workspace;

use super::locale::{format_portal_date, use_portal_locale};

#[component]
pub fn ClientProfile() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let ws = store.snapshot();
    let Some(client) = ws.portal_client().cloned() else {
        return rsx! { p { class: "page-sub", "{text.missing_client}" } };
    };
    let case_officer = ws.staff_name(&client.case_officer);
    let admission = ws.staff_name(&client.admission_officer);
    let processing = ws.staff_name(&client.processing_officer);

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.profile}" }
                p { class: "page-sub", "{text.profile_sub}" }
            }
            section { class: "card",
                h3 { class: "card-title", "{client.name}" }
                p { "{client.email}" }
                p { "{client.phone}" }
                p { "{text.stage}: {client.stage}" }
                p { "{text.officer}: {case_officer}" }
                p { "Admission: {admission}" }
                p { "Processing: {processing}" }
            }
            section { class: "card",
                h3 { class: "card-title", "{text.engagements}" }
                ul {
                    for item in client.engagements.iter() {
                        li { key: "{item.id}",
                            "{format_portal_date(&item.at, lang)} · {item.kind}: {item.note} ({item.by})"
                        }
                    }
                }
            }
        }
    }
}
