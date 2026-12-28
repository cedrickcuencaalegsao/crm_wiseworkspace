use dioxus::prelude::*;

use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{
    fetch_applications, fetch_visa_files, PortalApiError, PortalApplication, PortalVisaFile,
};
use crate::routes::Route;

use super::locale::{format_status_label, use_portal_locale};
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

const APP_STEPS: &[(&str, &str)] = &[
    ("draft", "Draft"),
    ("submitted", "Submitted"),
    ("under_review", "Under Review"),
    ("offer", "Offer"),
    ("enrolled", "Enrolled"),
];

const VISA_STEPS: &[(&str, &str)] = &[
    ("preparing", "Preparing"),
    ("lodged", "Lodged"),
    ("biometrics", "Biometrics"),
    ("under_assessment", "Assessment"),
    ("approved", "Approved"),
];

fn step_index(steps: &[(&str, &str)], status: &str) -> Option<usize> {
    steps.iter().position(|(code, _)| *code == status)
}

/// C.4 — Follow school & program applications live (draft, submitted, under review, offer, enrolled).
#[component]
pub fn ClientApplications() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut items = use_signal(|| None::<Vec<PortalApplication>>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_applications(&session.access_token).await {
                Ok(res) => {
                    items.set(Some(res.applications));
                    loading.set(false);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    });

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.applications}" }
                p { class: "page-sub", "{text.applications_sub}" }
            }

            if loading() && items().is_none() {
                PortalSkeleton { kind: SkeletonKind::Tracker, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button {
                        class: "portal-profile-retry",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        "{text.retry}"
                    }
                }
            } else if let Some(list) = items() {
                if list.is_empty() {
                    div { class: "card",
                        PortalEmptyState {
                            icon: icons::GRADUATION_CAP,
                            title: "No Applications Yet",
                            text: "No school or program applications have been opened for your folio yet. Your admission officer will post them here as soon as your application starts.",
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientDocuments {},
                                Icon { svg: icons::FILE_UP, size: 16 }
                                span { "{text.documents}" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    }
                } else {
                    for app in list.iter() {
                        {
                            let cur_idx = step_index(APP_STEPS, &app.status);
                            rsx! {
                                div { key: "{app.id}", class: "card portal-tracker-card",
                                    div { class: "portal-profile-head",
                                        div {
                                            p { class: "portal-eyebrow", "{app.application_no}" }
                                            h2 { class: "card-title", "{app.school_name}" }
                                            p { class: "page-sub",
                                                "{app.program_name}"
                                                if let Some(country) = app.destination_country.as_deref() {
                                                    " · {country}"
                                                }
                                                if let Some(intake) = app.intake_term.as_deref() {
                                                    " · Intake: {intake}"
                                                }
                                            }
                                        }
                                        span {
                                            class: if app.status == "declined" {
                                                "portal-profile-badge is-danger"
                                            } else if app.status == "enrolled" || app.status == "offer" {
                                                "portal-profile-badge is-status"
                                            } else {
                                                "portal-profile-badge is-folio"
                                            },
                                            "{format_status_label(&app.status)}"
                                        }
                                    }

                                    if app.status != "declined" {
                                        div { class: "portal-stepper",
                                            for (idx, (code, label)) in APP_STEPS.iter().enumerate() {
                                                {
                                                    let st = match cur_idx {
                                                        Some(c) if idx < c => "completed",
                                                        Some(c) if idx == c => "current",
                                                        _ => "upcoming",
                                                    };
                                                    rsx! {
                                                        div { key: "{code}", class: "portal-step is-{st}",
                                                            span { class: "portal-step-dot",
                                                                if st == "completed" {
                                                                    Icon { svg: icons::CHECK, size: 12 }
                                                                }
                                                            }
                                                            span { class: "portal-step-label", "{label}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    dl { class: "portal-profile-dl",
                                        if let Some(officer) = app.officer_name.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Admission officer" }
                                                dd { "{officer}" }
                                            }
                                        }
                                        if let Some(sub) = app.submitted_at.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Submitted" }
                                                dd { "{locale.fmt_date(sub)}" }
                                            }
                                        }
                                        if let Some(offer) = app.offer_received_at.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Offer received" }
                                                dd { "{locale.fmt_date(offer)}" }
                                            }
                                        }
                                        if let Some(enr) = app.enrolled_at.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Enrolled" }
                                                dd { "{locale.fmt_date(enr)}" }
                                            }
                                        }
                                        if let Some(notes) = app.notes.as_deref().filter(|s| !s.trim().is_empty()) {
                                            div { class: "portal-profile-row",
                                                dt { "Notes" }
                                                dd { "{notes}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// C.5 — Follow visa progress live (preparing, lodged, biometrics, assessment, approved/refused).
#[component]
pub fn ClientVisa() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut items = use_signal(|| None::<Vec<PortalVisaFile>>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_visa_files(&session.access_token).await {
                Ok(res) => {
                    items.set(Some(res.visa_files));
                    loading.set(false);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    });

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.visa}" }
                p { class: "page-sub", "{text.visa_sub}" }
            }

            if loading() && items().is_none() {
                PortalSkeleton { kind: SkeletonKind::Tracker, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button {
                        class: "portal-profile-retry",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        "{text.retry}"
                    }
                }
            } else if let Some(list) = items() {
                if list.is_empty() {
                    div { class: "card",
                        PortalEmptyState {
                            icon: icons::SHIELD_CHECK,
                            title: "No Visa Files Yet",
                            text: "No visa files are active yet. Once your processing officer opens your visa lodgement, you can track every milestone here.",
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientDocuments {},
                                Icon { svg: icons::FILE_UP, size: 16 }
                                span { "{text.documents}" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    }
                } else {
                    for vf in list.iter() {
                        {
                            let cur_idx = step_index(VISA_STEPS, &vf.status);
                            rsx! {
                                div { key: "{vf.id}", class: "card portal-tracker-card",
                                    div { class: "portal-profile-head",
                                        div {
                                            p { class: "portal-eyebrow", "{vf.visa_no}" }
                                            h2 { class: "card-title", "{vf.visa_type} — {vf.destination_country}" }
                                            if let Some(center) = vf.embassy_or_center.as_deref() {
                                                p { class: "page-sub", "Embassy / Center: {center}" }
                                            }
                                        }
                                        span {
                                            class: if vf.status == "refused" {
                                                "portal-profile-badge is-danger"
                                            } else if vf.status == "approved" {
                                                "portal-profile-badge is-status"
                                            } else {
                                                "portal-profile-badge is-folio"
                                            },
                                            "{format_status_label(&vf.status)}"
                                        }
                                    }

                                    if vf.status != "refused" {
                                        div { class: "portal-stepper",
                                            for (idx, (code, label)) in VISA_STEPS.iter().enumerate() {
                                                {
                                                    let st = match cur_idx {
                                                        Some(c) if idx < c => "completed",
                                                        Some(c) if idx == c => "current",
                                                        _ => "upcoming",
                                                    };
                                                    rsx! {
                                                        div { key: "{code}", class: "portal-step is-{st}",
                                                            span { class: "portal-step-dot",
                                                                if st == "completed" {
                                                                    Icon { svg: icons::CHECK, size: 12 }
                                                                }
                                                            }
                                                            span { class: "portal-step-label", "{label}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    dl { class: "portal-profile-dl",
                                        if let Some(officer) = vf.officer_name.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Processing officer" }
                                                dd { "{officer}" }
                                            }
                                        }
                                        if let Some(lodged) = vf.lodged_at.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Lodged" }
                                                dd { "{locale.fmt_date(lodged)}" }
                                            }
                                        }
                                        if let Some(bio) = vf.biometrics_at.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Biometrics" }
                                                dd { "{locale.fmt_date(bio)}" }
                                            }
                                        }
                                        if let Some(dec) = vf.decision_at.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Decision" }
                                                dd { "{locale.fmt_date(dec)}" }
                                            }
                                        }
                                        if let Some(exp) = vf.visa_expires_on.as_deref() {
                                            div { class: "portal-profile-row",
                                                dt { "Visa valid until" }
                                                dd { "{locale.fmt_date(exp)}" }
                                            }
                                        }
                                        if let Some(notes) = vf.notes.as_deref().filter(|s| !s.trim().is_empty()) {
                                            div { class: "portal-profile-row",
                                                dt { "Notes" }
                                                dd { "{notes}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
