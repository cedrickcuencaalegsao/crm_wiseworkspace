use dioxus::prelude::*;

use crate::components::icons::{self, Icon};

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
/// Only the hamburger does something today (it opens the sidebar drawer through
/// `on_menu`). Search, filter, date range, bell, messages, help and the user block
/// are still display only. Styles are in design.css (.shell-topbar and friends).
#[component]
pub fn Topbar(
    /// True while the sidebar drawer is open (small screens); used for aria-expanded.
    #[props(default)]
    drawer_open: bool,
    /// Called when the hamburger is pressed.
    on_menu: EventHandler<()>,
) -> Element {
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
                    title: "Your account",
                    "aria-label": "Your account, {USER_NAME}, {USER_ROLE}",
                    span { class: "shell-user-avatar", "aria-hidden": "true", "{USER_INITIALS}" }
                    span { class: "shell-user-text",
                        span { class: "shell-user-name", "{USER_NAME}" }
                        span { class: "shell-user-role", "{USER_ROLE}" }
                    }
                    Icon { svg: icons::CHEVRON_DOWN, size: 14 }
                }
            }
        }
    }
}
