use dioxus::prelude::*;

use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::{use_auth, Session};
use crate::routes::Route;

/// Placeholder until the session gives us the real user's initials.
const USER_INITIALS: &str = "CA";
/// Placeholder until the session gives us the real user's name.
const USER_NAME: &str = "Cedrick";
/// Placeholder until the session gives us the real user's role.
const USER_ROLE: &str = "Admin";
/// Placeholder until there is a notifications API: true shows the unread dot on the bell.
const HAS_UNREAD: bool = true;
/// Placeholder: the period the dashboard numbers cover. Display only for now.
const DATE_RANGE: &str = "Jan 1 - Dec 31, 2026";

/// The bar above the page of the signed-in shell. It sits on the navy frame, outside
/// the light content panel: hamburger (small screens), search, date range, bell,
/// messages, help and the user block.
///
/// The hamburger opens the sidebar drawer through `on_menu`. The account control
/// signs out. Search, filter, date range, bell, messages, and help are still display
/// only. Styles are in design.css (.shell-topbar and friends).
#[component]
pub fn Topbar(
    /// True while the sidebar drawer is open (small screens); used for aria-expanded.
    #[props(default)]
    drawer_open: bool,
    /// Called when the hamburger is pressed.
    on_menu: EventHandler<()>,
) -> Element {
    let auth = use_auth();
    let nav = navigator();
    let profile = auth.session().map(|session| account_label(&session));
    let name = profile
        .as_ref()
        .map(|label| label.name.clone())
        .unwrap_or_else(|| USER_NAME.to_owned());
    let role = profile
        .as_ref()
        .map(|label| label.role.clone())
        .unwrap_or_else(|| USER_ROLE.to_owned());
    let initials = profile
        .as_ref()
        .map(|label| label.initials.clone())
        .unwrap_or_else(|| USER_INITIALS.to_owned());

    rsx! {
        header { class: "shell-topbar",
            button {
                r#type: "button",
                class: "round-btn shell-menu-btn",
                "aria-label": "Open menu",
                "aria-controls": "app-sidebar",
                "aria-expanded": "{drawer_open}",
                onclick: move |_: MouseEvent| {
                    on_menu.call(());
                },
                Icon { svg: icons::MENU, size: 18 }
            }

            div { class: "shell-search", role: "search",
                span { class: "shell-search-icon", Icon { svg: icons::SEARCH, size: 16 } }
                input {
                    r#type: "search",
                    placeholder: "Search clients, cases, applications...",
                    "aria-label": "Search clients, cases and applications",
                    autocomplete: "off",
                }
                button {
                    r#type: "button",
                    class: "shell-search-filter",
                    title: "Filters",
                    "aria-label": "Filters",
                    Icon { svg: icons::SLIDERS_HORIZONTAL, size: 16 }
                }
            }

            div { class: "shell-actions",
                div { class: "shell-pill",
                    Icon { svg: icons::CALENDAR, size: 16 }
                    span { class: "shell-pill-text", "{DATE_RANGE}" }
                    Icon { svg: icons::CHEVRON_DOWN, size: 14 }
                }
                button {
                    r#type: "button",
                    class: "round-btn shell-bell",
                    title: "Notifications",
                    "aria-label": if HAS_UNREAD { "Notifications, you have unread notifications" } else { "Notifications" },
                    Icon { svg: icons::BELL, size: 18 }
                    if HAS_UNREAD {
                        span { class: "shell-bell-dot", "aria-hidden": "true" }
                    }
                }
                button {
                    r#type: "button",
                    class: "round-btn",
                    title: "Messages",
                    "aria-label": "Messages",
                    Icon { svg: icons::MESSAGE_SQUARE, size: 18 }
                }
                button {
                    r#type: "button",
                    class: "round-btn",
                    title: "Help",
                    "aria-label": "Help",
                    Icon { svg: icons::CIRCLE_HELP, size: 18 }
                }
                button {
                    r#type: "button",
                    class: "shell-user",
                    title: "Sign out",
                    "aria-label": "Sign out, {name}, {role}",
                    onclick: move |_: MouseEvent| {
                        auth.sign_out();
                        nav.replace(Route::Landing {});
                    },
                    span { class: "shell-user-avatar", "aria-hidden": "true", "{initials}" }
                    span { class: "shell-user-text",
                        span { class: "shell-user-name", "{name}" }
                        span { class: "shell-user-role", "{role}" }
                    }
                    Icon { svg: icons::CHEVRON_DOWN, size: 14 }
                }
            }
        }
    }
}

struct AccountLabel {
    name: String,
    role: String,
    initials: String,
}

fn account_label(session: &Session) -> AccountLabel {
    let first = session.staff.first_name.trim();
    let last = session.staff.last_name.trim();
    let combined = format!("{first} {last}");
    let name = if combined.trim().is_empty() {
        session.staff.email.clone()
    } else {
        combined.trim().to_owned()
    };
    let mut parts = name.split_whitespace();
    let first_char = parts.next().and_then(|word| word.chars().next());
    let second_char = parts.next().and_then(|word| word.chars().next());
    let initials = match (first_char, second_char) {
        (Some(first), Some(second)) => format!("{first}{second}").to_uppercase(),
        (Some(first), None) => first.to_uppercase().to_string(),
        _ => USER_INITIALS.to_owned(),
    };
    let role = if session.staff.audience == "admin" {
        "Admin".to_owned()
    } else {
        session
            .staff
            .assignments
            .iter()
            .find(|assignment| assignment.is_primary)
            .or_else(|| session.staff.assignments.first())
            .map(|assignment| assignment.role.replace('_', " "))
            .filter(|role| !role.is_empty())
            .unwrap_or_else(|| "Staff".to_owned())
    };
    AccountLabel {
        name,
        role,
        initials,
    }
}
