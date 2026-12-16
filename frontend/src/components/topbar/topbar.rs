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
/// Placeholder: the period the dashboard numbers cover. Display only for now.
const DATE_RANGE: &str = "Jan 1 - Dec 31, 2026";

/// Text typed in the shell search. The Sales Leads board filters on it.
#[derive(Clone, Copy)]
pub struct ShellSearch {
    query: Signal<String>,
}

impl ShellSearch {
    pub fn get(self) -> String {
        (self.query)()
    }

    pub fn set(self, value: String) {
        let mut query = self.query;
        query.set(value);
    }
}

pub fn provide_shell_search(query: Signal<String>) {
    use_context_provider(|| ShellSearch { query });
}

pub fn use_shell_search() -> ShellSearch {
    use_context()
}

/// The bar above the page of the signed-in shell. It sits on the navy frame, outside
/// the light content panel: hamburger (small screens), search, date range, bell,
/// messages, help and the user block.
///
/// The hamburger opens the sidebar drawer through `on_menu`. The bell opens
/// notifications. The user chip opens an account menu: My profile is a
/// placeholder, and Log out signs out. The search text is shared with the
/// Sales Leads board. Filter, date range, messages, and help are still display
/// only. Styles are in design.css (.shell-topbar and friends).
#[component]
pub fn Topbar(
    /// True while the sidebar drawer is open (small screens); used for aria-expanded.
    #[props(default)]
    drawer_open: bool,
    /// True when the signed-in person has an unread notification.
    #[props(default)]
    has_unread: bool,
    /// Called when the hamburger is pressed.
    on_menu: EventHandler<()>,
) -> Element {
    let auth = use_auth();
    let nav = navigator();
    let search = use_shell_search();
    let search_text = search.get();
    let mut menu_open = use_signal(|| false);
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
                    value: "{search_text}",
                    oninput: move |event: FormEvent| search.set(event.value()),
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
                    "aria-label": if has_unread { "Notifications, you have unread notifications" } else { "Notifications" },
                    onclick: move |_| {
                        nav.push(Route::Notifications {});
                    },
                    Icon { svg: icons::BELL, size: 18 }
                    if has_unread {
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
                div { class: "shell-account",
                    button {
                        r#type: "button",
                        class: "shell-user",
                        title: "Account",
                        "aria-label": "Account menu, {name}, {role}",
                        "aria-haspopup": "menu",
                        "aria-expanded": "{menu_open}",
                        "aria-controls": "account-menu",
                        popovertarget: "account-menu",
                        span { class: "shell-user-avatar", "aria-hidden": "true", "{initials}" }
                        span { class: "shell-user-text",
                            span { class: "shell-user-name", "{name}" }
                            span { class: "shell-user-role", "{role}" }
                        }
                        Icon { svg: icons::CHEVRON_DOWN, size: 14 }
                    }
                    div {
                        id: "account-menu",
                        class: "shell-account-menu",
                        popover: "auto",
                        role: "menu",
                        "aria-label": "Account",
                        ontoggle: move |_: ToggleEvent| {
                            menu_open.set(!menu_open());
                        },
                        button {
                            r#type: "button",
                            class: "shell-account-item",
                            role: "menuitem",
                            popovertarget: "account-menu",
                            popovertargetaction: "hide",
                            Icon { svg: icons::USER, size: 16 }
                            "My profile"
                        }
                        button {
                            r#type: "button",
                            class: "shell-account-item shell-account-item-danger",
                            role: "menuitem",
                            popovertarget: "account-menu",
                            popovertargetaction: "hide",
                            onclick: move |_: MouseEvent| {
                                auth.sign_out();
                                nav.replace(Route::Landing {});
                            },
                            Icon { svg: icons::LOG_OUT, size: 16 }
                            "Log out"
                        }
                    }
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
