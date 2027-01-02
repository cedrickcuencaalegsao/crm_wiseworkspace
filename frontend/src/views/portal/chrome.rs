use dioxus::prelude::*;

use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{update_preferences, UpdatePreferencesPayload};
use crate::routes::Route;

use super::locale::{use_portal_locale, Copy, PortalLang};

fn section_active(current: &Route, item: &Route) -> bool {
    match item {
        Route::ClientHome {} => matches!(current, Route::ClientHome {}),
        Route::ClientUpdates {} => matches!(current, Route::ClientUpdates {}),
        Route::ClientDocuments {} => matches!(current, Route::ClientDocuments {}),
        Route::ClientApplications {} => matches!(current, Route::ClientApplications {}),
        Route::ClientVisa {} => matches!(current, Route::ClientVisa {}),
        Route::ClientProposals {} => {
            matches!(
                current,
                Route::ClientProposals {} | Route::ClientProposal { .. }
            )
        }
        Route::ClientContracts {} => {
            matches!(
                current,
                Route::ClientContracts {} | Route::ClientContract { .. }
            )
        }
        Route::ClientPayments {} => matches!(current, Route::ClientPayments {}),
        Route::ClientMessages {} => matches!(current, Route::ClientMessages {}),
        Route::ClientReminders {} => matches!(current, Route::ClientReminders {}),
        Route::ClientProfile {} => matches!(current, Route::ClientProfile {}),
        _ => false,
    }
}

/// Title shown in the glass toolbar for the current portal route.
fn section_title(current: &Route, text: &Copy) -> &'static str {
    match current {
        Route::ClientUpdates {} => text.updates,
        Route::ClientDocuments {} => text.documents,
        Route::ClientApplications {} => text.applications,
        Route::ClientVisa {} => text.visa,
        Route::ClientProposals {} | Route::ClientProposal { .. } => text.proposals,
        Route::ClientContracts {} | Route::ClientContract { .. } => text.contracts,
        Route::ClientPayments {} => text.payments,
        Route::ClientMessages {} => text.messages,
        Route::ClientReminders {} => text.reminders,
        Route::ClientProfile {} => text.profile,
        _ => text.dashboard,
    }
}

/// Display a stored name in Title Case ("ken flores" -> "Ken Flores").
pub fn display_name(name: &str) -> String {
    name.split_whitespace()
        .map(|word: &str| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().collect::<String>();
                    out.push_str(&chars.as_str().to_lowercase());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// Initials monogram for a name ("Ken Flores" -> "KF").
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let mut out = String::new();
    if let Some(first) = words.first().and_then(|w: &&str| w.chars().next()) {
        out.extend(first.to_uppercase());
    }
    if words.len() > 1 {
        if let Some(last) = words.last().and_then(|w: &&str| w.chars().next()) {
            out.extend(last.to_uppercase());
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

struct NavItem {
    label: &'static str,
    route: Route,
    icon: &'static str,
}

/// Grouped left sidebar (desktop), liquid-glass toolbar, and the mobile
/// glass top bar + bottom tab bar with a "More" sheet.
#[component]
pub fn PortalChrome() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let nav = navigator();
    let auth = use_auth();
    let current = use_route::<Route>();
    let mut more_open = use_signal(|| false);
    let raw_name = auth
        .client()
        .map(|client| client.portal_user.full_name())
        .unwrap_or_default();
    let name = display_name(&raw_name);
    let mono = initials(&name);
    let title = section_title(&current, &text);

    let case_group = vec![
        NavItem { label: text.dashboard, route: Route::ClientHome {}, icon: icons::LAYOUT_DASHBOARD },
        NavItem { label: text.applications, route: Route::ClientApplications {}, icon: icons::BUILDING_2 },
        NavItem { label: text.visa, route: Route::ClientVisa {}, icon: icons::BADGE_CHECK },
        NavItem { label: text.documents, route: Route::ClientDocuments {}, icon: icons::FOLDER },
    ];
    let billing_group = vec![
        NavItem { label: text.proposals, route: Route::ClientProposals {}, icon: icons::FILE_TEXT },
        NavItem { label: text.contracts, route: Route::ClientContracts {}, icon: icons::PENCIL },
        NavItem { label: text.payments, route: Route::ClientPayments {}, icon: icons::SHEET },
    ];
    let comms_group = vec![
        NavItem { label: text.updates, route: Route::ClientUpdates {}, icon: icons::BELL },
        NavItem { label: text.messages, route: Route::ClientMessages {}, icon: icons::MESSAGE_SQUARE },
        NavItem { label: text.reminders, route: Route::ClientReminders {}, icon: icons::CALENDAR },
    ];
    let account_group = vec![
        NavItem { label: text.profile, route: Route::ClientProfile {}, icon: icons::USER },
    ];
    let groups: Vec<(&'static str, Vec<NavItem>)> = vec![
        (text.group_case, case_group),
        (text.group_billing, billing_group),
        (text.group_communication, comms_group),
        (text.group_account, account_group),
    ];

    let tabs = vec![
        NavItem { label: text.dashboard, route: Route::ClientHome {}, icon: icons::LAYOUT_DASHBOARD },
        NavItem { label: text.documents, route: Route::ClientDocuments {}, icon: icons::FOLDER },
        NavItem { label: text.proposals, route: Route::ClientProposals {}, icon: icons::FILE_TEXT },
        NavItem { label: text.messages, route: Route::ClientMessages {}, icon: icons::MESSAGE_SQUARE },
        NavItem { label: text.profile, route: Route::ClientProfile {}, icon: icons::USER },
    ];
    let more_items = vec![
        NavItem { label: text.applications, route: Route::ClientApplications {}, icon: icons::BUILDING_2 },
        NavItem { label: text.visa, route: Route::ClientVisa {}, icon: icons::BADGE_CHECK },
        NavItem { label: text.contracts, route: Route::ClientContracts {}, icon: icons::PENCIL },
        NavItem { label: text.payments, route: Route::ClientPayments {}, icon: icons::SHEET },
        NavItem { label: text.updates, route: Route::ClientUpdates {}, icon: icons::BELL },
        NavItem { label: text.reminders, route: Route::ClientReminders {}, icon: icons::CALENDAR },
    ];
    let more_active = more_items
        .iter()
        .any(|item: &NavItem| section_active(&current, &item.route));

    let switch_lang = move |lang: PortalLang| {
        locale.set(lang);
        let code = lang.as_code().to_owned();
        auth.set_client_language(&code);
        if let Some(session) = auth.client() {
            spawn(async move {
                let _ = update_preferences(
                    &session.access_token,
                    &UpdatePreferencesPayload {
                        preferred_language: Some(code),
                        ..Default::default()
                    },
                )
                .await;
            });
        }
    };

    // Live portal notifications over SSE (/api/portal/events). A staff reply
    // stores a portal notification and the stream delivers it, with a sound.
    let notice_tick = use_signal(|| 0u32);
    use_context_provider(|| PortalNoticeTick(notice_tick));
    // One live stream per portal tab. The effect reruns whenever the client
    // session changes (for example a token refresh), so stop the previous
    // watcher before starting the next one. Otherwise old streams pile up,
    // each holding one of the browser's 6 HTTP/1.1 connections.
    let watcher = use_hook(|| CopyValue::new(None::<(String, dioxus::core::Task)>));
    use_effect(move || {
        let token = auth.client().map(|session| session.access_token);
        let mut watcher = watcher;
        if let Some((running_token, _)) = watcher.peek().as_ref() {
            if token.as_ref() == Some(running_token) {
                return;
            }
        }
        if let Some((_, task)) = watcher.write().take() {
            task.cancel();
        }
        let Some(token) = token else {
            return;
        };
        let task = spawn({
            let token = token.clone();
            async move {
                crate::live::watch_portal_notifications(token, notice_tick).await;
            }
        });
        watcher.set(Some((token, task)));
    });
    use_drop(move || {
        let mut watcher = watcher;
        let previous = watcher.write().take();
        if let Some((_, task)) = previous {
            task.cancel();
        }
    });

    let sign_out = move |_: MouseEvent| {
        auth.sign_out();
        nav.replace(Route::Landing {});
    };

    let is_en = locale.lang() == PortalLang::En;

    rsx! {
        aside { class: "portal-sidebar", "aria-label": "{text.portal}",
            div { class: "portal-sidebar-brand",
                img {
                    class: "portal-sidebar-logo",
                    src: crate::assets::COMPANY_LOGO_BLUE,
                    alt: "WISE Immigration and Study Services",
                }
            }
            nav { class: "portal-sidebar-nav", "aria-label": "{text.portal}",
                for (group_label, items) in groups {
                    div { key: "{group_label}", class: "portal-sidebar-group",
                        p { class: "portal-sidebar-group-label", "{group_label}" }
                        ul { class: "portal-sidebar-list",
                            for item in items {
                                li { key: "{item.label}",
                                    Link {
                                        class: if section_active(&current, &item.route) { "portal-sidebar-link is-active" } else { "portal-sidebar-link" },
                                        to: item.route.clone(),
                                        "aria-current": if section_active(&current, &item.route) { "page" } else { "false" },
                                        Icon { svg: item.icon, size: 18 }
                                        span { "{item.label}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !name.is_empty() {
                div { class: "portal-sidebar-user",
                    span { class: "portal-avatar portal-avatar-sm", "aria-hidden": "true", "{mono}" }
                    span { class: "portal-sidebar-user-name", "{name}" }
                }
            }
        }

        header { class: "portal-topbar",
            img {
                class: "portal-topbar-logo",
                src: crate::assets::COMPANY_LOGO_BLUE,
                alt: "WISE Immigration and Study Services",
            }
            p { class: "portal-topbar-title", "{title}" }
            div { class: "portal-topbar-actions",
                div { class: "portal-lang", role: "group", "aria-label": "{text.language}",
                    button {
                        class: if is_en { "portal-lang-btn is-active" } else { "portal-lang-btn" },
                        r#type: "button",
                        "aria-pressed": if is_en { "true" } else { "false" },
                        "aria-label": "English",
                        onclick: move |_| switch_lang(PortalLang::En),
                        "EN"
                    }
                    button {
                        class: if !is_en { "portal-lang-btn is-active" } else { "portal-lang-btn" },
                        r#type: "button",
                        "aria-pressed": if !is_en { "true" } else { "false" },
                        "aria-label": "Filipino",
                        onclick: move |_| switch_lang(PortalLang::Fil),
                        "FIL"
                    }
                }
                if !name.is_empty() {
                    span { class: "portal-topbar-user",
                        span { class: "portal-avatar portal-avatar-sm", "aria-hidden": "true", "{mono}" }
                        span { class: "portal-topbar-name", "{name}" }
                    }
                }
                button {
                    class: "portal-signout",
                    r#type: "button",
                    "aria-label": "{text.sign_out}",
                    onclick: sign_out,
                    Icon { svg: icons::LOG_OUT, size: 16 }
                    span { class: "portal-signout-label", "{text.sign_out}" }
                }
            }
        }

        nav { class: "portal-tabbar", "aria-label": "{text.portal}",
            for item in tabs {
                Link {
                    key: "{item.label}",
                    class: if section_active(&current, &item.route) { "portal-tab-link is-active" } else { "portal-tab-link" },
                    to: item.route.clone(),
                    "aria-current": if section_active(&current, &item.route) { "page" } else { "false" },
                    onclick: move |_| more_open.set(false),
                    Icon { svg: item.icon, size: 22 }
                    span { class: "portal-tab-label", "{item.label}" }
                }
            }
            button {
                class: if more_active || more_open() { "portal-tab-link portal-tab-more is-active" } else { "portal-tab-link portal-tab-more" },
                r#type: "button",
                "aria-expanded": if more_open() { "true" } else { "false" },
                "aria-controls": "portal-more-sheet",
                "aria-label": "{text.more}",
                onclick: move |_| {
                    let open = more_open();
                    more_open.set(!open);
                },
                Icon { svg: icons::MENU, size: 22 }
                span { class: "portal-tab-label", "{text.more}" }
            }
        }

        if more_open() {
            div {
                class: "portal-sheet-scrim",
                "aria-hidden": "true",
                onclick: move |_| more_open.set(false),
            }
            div {
                id: "portal-more-sheet",
                class: "portal-sheet",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{text.more}",
                onkeydown: move |evt: KeyboardEvent| {
                    if evt.key() == Key::Escape {
                        more_open.set(false);
                    }
                },
                div { class: "portal-sheet-head",
                    h2 { class: "portal-sheet-title", "{text.more}" }
                    button {
                        class: "portal-sheet-close",
                        r#type: "button",
                        "aria-label": "{text.close}",
                        onclick: move |_| more_open.set(false),
                        Icon { svg: icons::X, size: 18 }
                    }
                }
                ul { class: "portal-sheet-list",
                    for item in more_items {
                        li { key: "{item.label}",
                            Link {
                                class: if section_active(&current, &item.route) { "portal-sheet-link is-active" } else { "portal-sheet-link" },
                                to: item.route.clone(),
                                "aria-current": if section_active(&current, &item.route) { "page" } else { "false" },
                                onclick: move |_| more_open.set(false),
                                Icon { svg: item.icon, size: 20 }
                                span { "{item.label}" }
                                Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-sheet-chevron" }
                            }
                        }
                    }
                }
                button {
                    class: "portal-sheet-signout",
                    r#type: "button",
                    onclick: sign_out,
                    Icon { svg: icons::LOG_OUT, size: 18 }
                    span { "{text.sign_out}" }
                }
            }
        }
    }
}

/// Grows whenever a live portal notification arrives, so open portal pages
/// can reload their notification lists.
#[derive(Clone, Copy)]
pub struct PortalNoticeTick(pub Signal<u32>);

pub fn use_portal_notice_tick() -> Option<Signal<u32>> {
    try_use_context::<PortalNoticeTick>().map(|tick| tick.0)
}
