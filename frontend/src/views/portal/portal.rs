use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{
    fetch_dashboard, fetch_updates, mark_all_updates_read, mark_update_read, PortalApiError,
    PortalDashboard, PortalUpdates,
};
use crate::routes::Route;

use super::locale::{format_status_label, use_portal_locale};
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

/// Public front door. The logo and Owly come from `PublicLayout`.
#[component]
pub fn Landing() -> Element {
    let nav = navigator();

    rsx! {
        h1 { "Wise Workspace" }
        p { class: "auth-subtitle",
            "WISE Immigration and Study Services."
            br {}
            "Think Visa. Think Wise."
        }
        PrimaryButton {
            class: "auth-action",
            onclick: move |_| {
                nav.push(Route::ClientAuth {});
            },
            "Sign in"
        }
    }
}

fn route_from_path(path: &str) -> Route {
    if let Some(id) = path.strip_prefix("/portal/proposals/").filter(|s| !s.is_empty()) {
        return Route::ClientProposal { id: id.to_owned() };
    }
    if let Some(id) = path.strip_prefix("/portal/contracts/").filter(|s| !s.is_empty()) {
        return Route::ClientContract { id: id.to_owned() };
    }
    match path {
        "/portal/documents" => Route::ClientDocuments {},
        "/portal/applications" => Route::ClientApplications {},
        "/portal/visa" => Route::ClientVisa {},
        "/portal/proposals" => Route::ClientProposals {},
        "/portal/contracts" => Route::ClientContracts {},
        "/portal/payments" => Route::ClientPayments {},
        "/portal/messages" => Route::ClientMessages {},
        "/portal/reminders" => Route::ClientReminders {},
        "/portal/updates" => Route::ClientUpdates {},
        "/portal/profile" => Route::ClientProfile {},
        _ => Route::ClientHome {},
    }
}

/// C.1 — Journey dashboard: current stage, pipeline progress, and clear "what to do next".
#[component]
pub fn ClientHome() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut data = use_signal(|| None::<PortalDashboard>);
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
            match fetch_dashboard(&session.access_token).await {
                Ok(d) => {
                    data.set(Some(d));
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

    if loading() && data().is_none() {
        return rsx! {
            section { class: "portal-stack portal-page", "aria-busy": "true", "aria-live": "polite",
                span { class: "portal-sr-only", "{text.loading}" }
                div { class: "portal-hero portal-skeleton-card",
                    div { class: "portal-skeleton portal-skeleton-line is-short" }
                    div { class: "portal-skeleton portal-skeleton-line is-title" }
                    div { class: "portal-skeleton portal-skeleton-line is-medium" }
                    div { class: "portal-skeleton portal-skeleton-line is-stepper" }
                }
                div { class: "portal-kpi-grid",
                    for i in 0..4 {
                        div { key: "{i}", class: "portal-kpi portal-skeleton-card",
                            div { class: "portal-skeleton portal-skeleton-line is-medium" }
                            div { class: "portal-skeleton portal-skeleton-line is-title" }
                            div { class: "portal-skeleton portal-skeleton-line is-short" }
                        }
                    }
                }
                div { class: "portal-two-col",
                    for i in 0..2 {
                        div { key: "{i}", class: "portal-group portal-skeleton-card",
                            div { class: "portal-skeleton portal-skeleton-line is-medium" }
                            div { class: "portal-skeleton portal-skeleton-line" }
                            div { class: "portal-skeleton portal-skeleton-line is-short" }
                        }
                    }
                }
            }
        };
    }

    if let Some(msg) = error() {
        return rsx! {
            section { class: "portal-stack portal-page",
                header { class: "portal-page-header",
                    h1 { class: "portal-large-title", "{text.dashboard}" }
                }
                div { class: "portal-error-state", role: "alert",
                    span { class: "portal-error-icon", Icon { svg: icons::CIRCLE_ALERT, size: 26 } }
                    h2 { class: "portal-error-title", "{text.dashboard_error_title}" }
                    p { class: "portal-error-text", "{msg}" }
                    button {
                        class: "portal-btn portal-btn-primary",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        Icon { svg: icons::REFRESH_CW, size: 16 }
                        span { "{text.retry}" }
                    }
                }
            }
        };
    }

    let Some(dash) = data() else {
        return rsx! {};
    };

    let stage_label = dash
        .current_stage_name
        .clone()
        .unwrap_or_else(|| format_status_label(&dash.status));
    let status_label = format_status_label(&dash.status);
    let client_name = super::chrome::display_name(&dash.full_name);
    let destination = dash
        .destination_country
        .as_deref()
        .map(str::trim)
        .filter(|s: &&str| !s.is_empty())
        .map(str::to_owned);
    let consultant = dash
        .case_officer
        .as_deref()
        .map(str::trim)
        .filter(|s: &&str| !s.is_empty())
        .map(str::to_owned);
    let status_class = match dash.status.trim().to_ascii_lowercase().as_str() {
        "active" | "approved" | "completed" => "portal-pill is-success",
        "on_hold" | "pending" => "portal-pill is-warning",
        "closed" | "cancelled" | "inactive" => "portal-pill is-neutral",
        _ => "portal-pill is-neutral",
    };
    let status_icon = match dash.status.trim().to_ascii_lowercase().as_str() {
        "active" | "approved" | "completed" => icons::BADGE_CHECK,
        "on_hold" | "pending" => icons::TIMER,
        _ => icons::ACTIVITY,
    };
    let doc_attention = dash.counts.pending_documents + dash.counts.rejected_documents;
    let total_steps = dash.stages.len();
    let completed_steps = dash
        .stages
        .iter()
        .filter(|s: &&crate::portal_api::StageStep| s.state == "completed")
        .count();
    let current_index = dash
        .stages
        .iter()
        .position(|s: &crate::portal_api::StageStep| s.state == "current")
        .map(|i: usize| i + 1)
        .unwrap_or(completed_steps);

    rsx! {
        section { class: "portal-stack portal-page",
            // Case hero card (signature element)
            div { class: "portal-hero",
                div { class: "portal-hero-top",
                    div { class: "portal-hero-identity",
                        span { class: "portal-avatar portal-avatar-lg", "aria-hidden": "true",
                            "{super::chrome::initials(&client_name)}"
                        }
                        div { class: "portal-hero-text",
                            p { class: "portal-eyebrow", "{text.folio} {dash.client_no}" }
                            h1 { class: "portal-large-title", "{client_name}" }
                            div { class: "portal-hero-meta",
                                if let Some(dest) = destination.as_deref() {
                                    span { class: "portal-hero-meta-item",
                                        Icon { svg: icons::MAP_PIN, size: 15 }
                                        span { "{text.destination}: {dest}" }
                                    }
                                }
                                if let Some(officer) = consultant.as_deref() {
                                    span { class: "portal-consultant-badge",
                                        Icon { svg: icons::USER, size: 15 }
                                        span { "{text.consultant}: {officer}" }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "portal-pill-row",
                        span { class: "portal-pill is-stage",
                            Icon { svg: icons::LOCATE_FIXED, size: 14 }
                            span { "{stage_label}" }
                        }
                        span { class: "{status_class}",
                            Icon { svg: status_icon, size: 14 }
                            span { "{status_label}" }
                        }
                    }
                }

                // Journey progress stepper
                if !dash.stages.is_empty() {
                    div { class: "portal-journey",
                        div { class: "portal-journey-head",
                            h2 { class: "portal-journey-title", "{text.journey_stages}" }
                            span { class: "portal-journey-count",
                                "{text.step} {current_index.max(1)} {text.of} {total_steps}"
                            }
                        }
                        ol { class: "portal-stepper", "aria-label": "{text.journey_stages}",
                            for (idx, step) in dash.stages.iter().enumerate() {
                                li {
                                    key: "{step.code}",
                                    class: format!("portal-step is-{}", step.state),
                                    "aria-current": if step.state == "current" { "step" } else { "false" },
                                    span { class: "portal-step-dot", "aria-hidden": "true",
                                        if step.state == "completed" {
                                            Icon { svg: icons::CHECK, size: 13 }
                                        } else {
                                            span { class: "portal-step-num", "{idx + 1}" }
                                        }
                                    }
                                    span { class: "portal-step-label", "{step.name}" }
                                    span { class: "portal-sr-only",
                                        if step.state == "completed" {
                                            "{text.step_completed}"
                                        } else if step.state == "current" {
                                            "{text.step_current}"
                                        } else {
                                            "{text.step_upcoming}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Inset metric grid
            div { class: "portal-kpi-grid",
                Link { class: "portal-kpi", to: Route::ClientDocuments {},
                    div { class: "portal-kpi-top",
                        span { class: if dash.counts.rejected_documents > 0 { "portal-kpi-icon is-red" } else { "portal-kpi-icon is-blue" },
                            Icon { svg: icons::FOLDER, size: 18 }
                        }
                        span { class: "portal-kpi-label", "{text.documents}" }
                        Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-kpi-chevron" }
                    }
                    strong { class: "portal-kpi-val", "{doc_attention}" }
                    span { class: "portal-kpi-hint",
                        if dash.counts.rejected_documents > 0 {
                            "{dash.counts.rejected_documents} {text.needs_reupload}"
                        } else {
                            "{dash.counts.pending_documents} {text.under_review}"
                        }
                    }
                }
                Link { class: "portal-kpi", to: Route::ClientApplications {},
                    div { class: "portal-kpi-top",
                        span { class: "portal-kpi-icon is-indigo",
                            Icon { svg: icons::BUILDING_2, size: 18 }
                        }
                        span { class: "portal-kpi-label", "{text.applications}" }
                        Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-kpi-chevron" }
                    }
                    strong { class: "portal-kpi-val", "{dash.counts.active_applications}" }
                    span { class: "portal-kpi-hint", "{text.active_applications}" }
                }
                Link { class: "portal-kpi", to: Route::ClientVisa {},
                    div { class: "portal-kpi-top",
                        span { class: "portal-kpi-icon is-teal",
                            Icon { svg: icons::BADGE_CHECK, size: 18 }
                        }
                        span { class: "portal-kpi-label", "{text.visa}" }
                        Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-kpi-chevron" }
                    }
                    strong { class: "portal-kpi-val", "{dash.counts.active_visa_files}" }
                    span { class: "portal-kpi-hint", "{text.active_visa_files}" }
                }
                Link { class: "portal-kpi", to: Route::ClientPayments {},
                    div { class: "portal-kpi-top",
                        span { class: "portal-kpi-icon is-orange",
                            Icon { svg: icons::SHEET, size: 18 }
                        }
                        span { class: "portal-kpi-label", "{text.payments}" }
                        Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-kpi-chevron" }
                    }
                    strong { class: "portal-kpi-val", "{dash.counts.unpaid_invoices}" }
                    span { class: "portal-kpi-hint", "{text.open_invoices}" }
                }
            }

            div { class: "portal-two-col",
                // What to do next
                div { class: "portal-group-wrap",
                    div { class: "portal-group-head",
                        h2 { class: "portal-group-title", "{text.what_to_do_next}" }
                        if dash.counts.unread_updates > 0 {
                            Link { class: "portal-inline-link", to: Route::ClientUpdates {},
                                "{dash.counts.unread_updates} {text.unread_updates}"
                            }
                        }
                    }
                    if dash.next_actions.is_empty() {
                        div { class: "portal-group portal-empty",
                            span { class: "portal-empty-icon is-success",
                                Icon { svg: icons::BADGE_CHECK, size: 22 }
                            }
                            p { class: "portal-empty-title", "{text.all_caught_up_title}" }
                            p { class: "portal-empty-text", "{text.all_caught_up}" }
                            div { class: "portal-empty-actions",
                                Link { class: "portal-btn portal-btn-secondary", to: Route::ClientDocuments {},
                                    Icon { svg: icons::UPLOAD, size: 16 }
                                    span { "{text.upload_document_tc}" }
                                }
                                Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                    Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                    span { "{text.message_consultant}" }
                                }
                            }
                        }
                    } else {
                        ul { class: "portal-group portal-list",
                            for action in dash.next_actions.iter() {
                                li {
                                    key: "{action.id}",
                                    class: format!("portal-list-row portal-action-row is-{}", action.priority),
                                    span {
                                        class: if action.priority == "high" { "portal-row-icon is-red" } else { "portal-row-icon is-blue" },
                                        Icon {
                                            svg: if action.priority == "high" { icons::CIRCLE_ALERT } else { icons::ACTIVITY },
                                            size: 18,
                                        }
                                    }
                                    div { class: "portal-row-body",
                                        strong { class: "portal-row-title", "{action.title}" }
                                        p { class: "portal-row-sub", "{action.detail}" }
                                    }
                                    Link {
                                        class: "portal-btn portal-btn-tinted portal-row-action",
                                        to: route_from_path(&action.route),
                                        "{action.cta}"
                                    }
                                }
                            }
                        }
                    }
                }

                // Recent activity
                div { class: "portal-group-wrap",
                    div { class: "portal-group-head",
                        h2 { class: "portal-group-title", "{text.recent_activity}" }
                    }
                    if dash.recent_activity.is_empty() {
                        div { class: "portal-group portal-empty",
                            span { class: "portal-empty-icon",
                                Icon { svg: icons::ACTIVITY, size: 22 }
                            }
                            p { class: "portal-empty-title", "{text.no_activity_title}" }
                            p { class: "portal-empty-text", "{text.no_activity_text}" }
                            div { class: "portal-empty-actions",
                                Link { class: "portal-btn portal-btn-secondary", to: Route::ClientUpdates {},
                                    Icon { svg: icons::BELL, size: 16 }
                                    span { "{text.view_updates}" }
                                }
                            }
                        }
                    } else {
                        ul { class: "portal-group portal-list",
                            for item in dash.recent_activity.iter() {
                                li { key: "{item.id}", class: "portal-list-row",
                                    span { class: "portal-row-icon is-indigo",
                                        Icon { svg: icons::ACTIVITY, size: 18 }
                                    }
                                    div { class: "portal-row-body",
                                        strong { class: "portal-row-title", "{item.title}" }
                                        if !item.detail.trim().is_empty() {
                                            p { class: "portal-row-sub", "{item.detail}" }
                                        }
                                    }
                                    span { class: "portal-row-meta", "{locale.fmt_date(&item.occurred_at)}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// C.2 — Notifications and updates feed with mark-as-read controls.
#[component]
pub fn ClientUpdates() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut data = use_signal(|| None::<PortalUpdates>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);
    let notice_tick = super::chrome::use_portal_notice_tick();
    use_effect(move || {
        if let Some(tick) = notice_tick {
            let _live = tick();
            reload += 1;
        }
    });

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_updates(&session.access_token).await {
                Ok(u) => {
                    data.set(Some(u));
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

    let on_mark_all = move |_| {
        let Some(session) = auth.client() else {
            return;
        };
        spawn(async move {
            if mark_all_updates_read(&session.access_token).await.is_ok() {
                reload += 1;
            }
        });
    };

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header portal-profile-head",
                div {
                    h1 { class: "page-title", "{text.updates}" }
                    p { class: "page-sub", "{text.updates_sub}" }
                }
                if data().as_ref().is_some_and(|u| u.unread_count > 0) {
                    SecondaryButton {
                        onclick: on_mark_all,
                        "{text.mark_all_read}"
                    }
                }
            }

            if loading() && data().is_none() {
                PortalSkeleton { kind: SkeletonKind::List, label: text.loading }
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
            } else if let Some(u) = data() {
                // Notifications
                div { class: "card",
                    div { class: "portal-section-head",
                        h2 { class: "card-title", "Notifications" }
                        if u.unread_count > 0 {
                            span { class: "portal-profile-badge portal-unread-count", "{u.unread_count} unread" }
                        }
                    }
                    if u.notifications.is_empty() {
                        PortalEmptyState {
                            icon: icons::BELL,
                            title: "No Updates Yet",
                            text: "Notifications from your consultant and case team will appear here. We will let you know when something needs your attention.",
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientHome {},
                                Icon { svg: icons::LAYOUT_DASHBOARD, size: 16 }
                                span { "Go to Journey" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for n in u.notifications.iter() {
                                {
                                    let nid = n.id.clone();
                                    let is_unread = n.read_at.is_none();
                                    rsx! {
                                        li {
                                            key: "{n.id}",
                                            class: if is_unread { "portal-profile-list-item portal-notif-unread" } else { "portal-profile-list-item" },
                                            onclick: {
                                                let link = n.link.clone().unwrap_or_default();
                                                let id = n.id.clone();
                                                let unread = is_unread;
                                                move |_| {
                                                    if link != "/portal/messages" {
                                                        return;
                                                    }
                                                    if unread {
                                                        if let Some(session) = auth.client() {
                                                            let id = id.clone();
                                                            spawn(async move {
                                                                let _ = mark_update_read(&session.access_token, &id).await;
                                                            });
                                                        }
                                                    }
                                                    navigator().push(Route::ClientMessages {});
                                                }
                                            },
                                            div { class: "portal-profile-head",
                                                div {
                                                    strong { "{n.title}" }
                                                    if let Some(body) = n.body.as_deref() {
                                                        p { class: "portal-profile-note", "{body}" }
                                                    }
                                                }
                                                div { class: "portal-notif-actions",
                                                    span { class: "portal-profile-meta", "{locale.fmt_date(&n.created_at)}" }
                                                    if is_unread {
                                                        button {
                                                            class: "portal-mini-btn",
                                                            r#type: "button",
                                                            onclick: move |_| {
                                                                let id = nid.clone();
                                                                if let Some(session) = auth.client() {
                                                                    spawn(async move {
                                                                        if mark_update_read(&session.access_token, &id).await.is_ok() {
                                                                            reload += 1;
                                                                        }
                                                                    });
                                                                }
                                                            },
                                                            "{text.mark_read}"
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

                // Stage milestones
                div { class: "card",
                    h2 { class: "card-title", "Stage Milestones" }
                    if u.stage_history.is_empty() {
                        PortalEmptyState {
                            icon: icons::HISTORY,
                            title: "No Stage Milestones Yet",
                            text: "Stage changes will appear here as your case moves forward.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientHome {}, "View Journey" }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for h in u.stage_history.iter() {
                                li { key: "{h.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong { "{h.stage_name}" }
                                        span { class: "portal-profile-meta", "{locale.fmt_date(&h.changed_at)}" }
                                    }
                                    if let Some(notes) = h.notes.as_deref() {
                                        p { class: "portal-profile-note", "{notes}" }
                                    }
                                }
                            }
                        }
                    }
                }

                // Consultant updates / engagements
                div { class: "card",
                    h2 { class: "card-title", "Consultant Updates" }
                    if u.engagements.is_empty() {
                        PortalEmptyState {
                            icon: icons::MESSAGE_SQUARE,
                            title: "No Consultant Updates Yet",
                            text: "Notes, calls, and activity logged by your consultant will appear here.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for e in u.engagements.iter() {
                                li { key: "{e.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong { "{format_status_label(&e.kind)} · {e.staff_name}" }
                                        span { class: "portal-profile-meta", "{locale.fmt_date(&e.occurred_at)}" }
                                    }
                                    p { class: "portal-profile-note", "{e.summary}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
