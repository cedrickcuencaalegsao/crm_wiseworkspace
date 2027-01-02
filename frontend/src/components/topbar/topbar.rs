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
/// How many recent notifications the bell popover lists before "View all".
const NOTE_POP_LIMIT: usize = 8;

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
    let mut bell_open = use_signal(|| false);
    let mut notes = crate::live::use_live_notes();
    let profile = auth.session().map(|session| account_label(&session));
    let name = profile
        .as_ref()
        .map(|label| label.name.clone())
        .unwrap_or_else(|| USER_NAME.to_owned());
    let role = profile
        .as_ref()
        .map(|label| label.role.clone())
        .unwrap_or_else(|| USER_ROLE.to_owned());
    let note_rows = notes();
    let unread_count = note_rows.iter().filter(|note| !note.read).count();
    let bell_label = match unread_count {
        0 => "Notifications".to_owned(),
        1 => "Notifications, 1 unread".to_owned(),
        count => format!("Notifications, {count} unread"),
    };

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
                div { class: "shell-bell-wrap",
                    button {
                        r#type: "button",
                        class: if bell_open() { "round-btn shell-bell is-open" } else { "round-btn shell-bell" },
                        title: "Notifications",
                        "aria-label": "{bell_label}",
                        "aria-haspopup": "dialog",
                        "aria-expanded": "{bell_open()}",
                        "aria-controls": "notification-menu",
                        popovertarget: "notification-menu",
                        Icon { svg: icons::BELL, size: 18 }
                        if unread_count > 0 {
                            span { class: "shell-bell-dot", "aria-hidden": "true",
                                if unread_count > 9 { "9+" } else { "{unread_count}" }
                            }
                        }
                    }
                    div {
                        id: "notification-menu",
                        class: "note-pop",
                        popover: "auto",
                        role: "dialog",
                        "aria-label": "Notifications",
                        ontoggle: move |_: ToggleEvent| {
                            bell_open.set(!bell_open());
                        },
                        div { class: "note-pop-head",
                            div { class: "note-pop-heading",
                                h2 { class: "note-pop-title", "Notifications" }
                                if unread_count > 0 {
                                    span { class: "note-pop-count", "{unread_count} new" }
                                }
                            }
                            if unread_count > 0 {
                                button {
                                    r#type: "button",
                                    class: "note-pop-mark",
                                    onclick: move |_: MouseEvent| {
                                        let ids: Vec<String> = notes
                                            .peek()
                                            .iter()
                                            .filter(|note| !note.read)
                                            .map(|note| note.id.clone())
                                            .collect();
                                        notes.with_mut(|rows| {
                                            for note in rows.iter_mut() {
                                                note.read = true;
                                            }
                                        });
                                        if let Some(token) = auth.session().map(|session| session.access_token) {
                                            spawn(async move {
                                                for id in ids {
                                                    let _ = crate::live::mark_read(&token, &id).await;
                                                }
                                            });
                                        }
                                    },
                                    Icon { svg: icons::CHECK, size: 14 }
                                    "Mark all read"
                                }
                            }
                        }
                        if note_rows.is_empty() {
                            div { class: "note-pop-empty",
                                span { class: "note-pop-empty-icon", "aria-hidden": "true",
                                    Icon { svg: icons::BELL, size: 22 }
                                }
                                strong { "You're all caught up" }
                                span { "New lead updates and assignments will show up here." }
                            }
                        } else {
                            ul { class: "note-pop-list", "aria-label": "Recent notifications",
                                for note in note_rows.iter().take(NOTE_POP_LIMIT) {
                                    {
                                        let id = note.id.clone();
                                        let link = note.link.clone();
                                        let age = crate::live::note_age(&note.created_at);
                                        let icon = match note.kind.as_str() {
                                            "lead" => icons::USERS,
                                            "task" => icons::CHECK,
                                            _ => icons::BELL,
                                        };
                                        let item_class = if note.read {
                                            "note-pop-item"
                                        } else {
                                            "note-pop-item is-unread"
                                        };
                                        rsx! {
                                            li { key: "{id}",
                                                button {
                                                    r#type: "button",
                                                    class: "{item_class}",
                                                    popovertarget: "notification-menu",
                                                    popovertargetaction: "hide",
                                                    onclick: {
                                                        let id = id.clone();
                                                        let link = link.clone();
                                                        move |_: MouseEvent| {
                                                            notes.with_mut(|rows| {
                                                                if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                                                                    row.read = true;
                                                                }
                                                            });
                                                            if let Some(token) = auth.session().map(|session| session.access_token) {
                                                                let id = id.clone();
                                                                spawn(async move {
                                                                    let _ = crate::live::mark_read(&token, &id).await;
                                                                });
                                                            }
                                                            if link == "/sales/leads" {
                                                                nav.push(Route::SalesLeads {});
                                                            } else if link == "/marketing/leads" {
                                                                nav.push(Route::MarketingLeads {});
                                                            } else if let Some(lead) = link.strip_prefix("/sales/leads/") {
                                                                nav.push(Route::SalesLead {
                                                                    id: lead.to_owned(),
                                                                });
                                                            } else if let Some(lead) = link.strip_prefix("/marketing/leads/") {
                                                                nav.push(Route::MarketingLead {
                                                                    id: lead.to_owned(),
                                                                });
                                                            } else if link == "/chats" || link.starts_with("/chats?") {
                                                                nav.push(Route::Chats {
                                                                    conversation: link
                                                                        .strip_prefix("/chats?conversation=")
                                                                        .map(str::to_owned),
                                                                });
                                                            }
                                                        }
                                                    },
                                                    span { class: "note-pop-icon", "aria-hidden": "true",
                                                        Icon { svg: icon, size: 16 }
                                                    }
                                                    span { class: "note-pop-text",
                                                        span { class: "note-pop-item-title",
                                                            "{note.title}"
                                                            if !note.read {
                                                                span { class: "visually-hidden", " (unread)" }
                                                            }
                                                        }
                                                        if !note.body.is_empty() {
                                                            span { class: "note-pop-item-body", "{note.body}" }
                                                        }
                                                        span { class: "note-pop-item-time", "{age}" }
                                                    }
                                                    if !note.read {
                                                        span { class: "note-pop-unread-dot", "aria-hidden": "true" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "note-pop-foot",
                            button {
                                r#type: "button",
                                class: "note-pop-all",
                                popovertarget: "notification-menu",
                                popovertargetaction: "hide",
                                onclick: move |_: MouseEvent| {
                                    nav.push(Route::Notifications {});
                                },
                                "View all notifications"
                                Icon { svg: icons::CHEVRON_RIGHT, size: 14 }
                            }
                        }
                    }
                }
                {
                    let unread_messages = crate::live::use_chat_live().unread;
                    let unread_messages = unread_messages();
                    let messages_label = match unread_messages {
                        0 => "Messages".to_owned(),
                        1 => "Messages, 1 unread".to_owned(),
                        count => format!("Messages, {count} unread"),
                    };
                    rsx! {
                        Link {
                            to: Route::Chats { conversation: None },
                            class: "round-btn shell-messages",
                            title: "Messages",
                            "aria-label": "{messages_label}",
                            Icon { svg: icons::MESSAGE_SQUARE, size: 18 }
                            if unread_messages > 0 {
                                span { class: "shell-bell-dot shell-messages-dot", "aria-hidden": "true",
                                    if unread_messages > 9 { "9+" } else { "{unread_messages}" }
                                }
                            }
                        }
                    }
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
