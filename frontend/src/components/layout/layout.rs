use dioxus::prelude::*;

use crate::assets::{COMPANY_LOGO, OWLY};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::components::owly::{use_owly_provider, OwlyChat};
use crate::components::scroll_area::{ScrollArea, ScrollAxis, ScrollTone};
use crate::routes::Route;

/// What Owly says above the form on each public page.
fn owly_greeting(route: &Route) -> &'static str {
    match route {
        Route::AuthUI {} => "Hoo! Welcome back. Sign in and let's get to work.",
        Route::RequestAccess {} => {
            "New here? Tell me about yourself and I'll pass it to the admins."
        }
        Route::ForgetPassword {} => "No worries, it happens! I'll help you get back in.",
        Route::ConfirmOTP { .. } => "I just sent a code to your inbox. Go check it!",
        Route::ResetPassword { .. } => "Almost there! Pick a strong new password.",
        _ => "Hi there!",
    }
}

/// Subtitle under the signed-in topbar greeting; changes with the active dashboard.
fn shell_greeting_sub(route: &Route) -> &'static str {
    match route {
        Route::Dashboard {} => "Company overview for today.",
        Route::SalesDashboard {} => "Sales performance for today.",
        _ => "Here's what's happening in Wise Workspace today.",
    }
}

/// Layout for login, forgot password, and any other page that doesn't need a session.
/// Left: blue panel with the company logo. Right: Owly's speech bubble + the form.
/// Pages talk to the user through Owly (`use_owly()`): errors in red, good news in green.
#[component]
pub fn PublicLayout() -> Element {
    let route = use_route::<Route>();
    let greeting = owly_greeting(&route);

    // Shared with every page below. Whatever Owly said on the previous page is dropped
    // when the route changes, so he goes back to that page's greeting.
    let owly = use_owly_provider();
    use_effect(use_reactive!(|route| {
        let _ = &route;
        owly.clear();
    }));

    rsx! {
        main { class: "public-layout",
            section { class: "auth-hero",
                // Decorative wobbling shapes behind the logo
                div { class: "auth-blob auth-blob-1", "aria-hidden": "true" }
                div { class: "auth-blob auth-blob-2", "aria-hidden": "true" }
                div { class: "auth-blob auth-blob-3", "aria-hidden": "true" }

                img {
                    class: "auth-hero-logo",
                    src: COMPANY_LOGO,
                    alt: "WISE Immigration and Study Services",
                }
            }

            section { class: "auth-panel",
                div { class: "auth-content",
                    OwlyChat { greeting }
                    Outlet::<Route> {}
                }
            }
        }
    }
}

/// Layout for the client-facing portal.
#[component]
pub fn PortalLayout() -> Element {
    rsx! {
        main { class: "portal-layout", Outlet::<Route> {} }
    }
}

// ===================== signed-in app shell (rail + sidebar + main panel) =====================

/// Status badge shown at the right of a sidebar item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NavBadge {
    /// Something new since the user last looked: solid green dot.
    Updated,
    /// Something went wrong: solid red dot.
    Error,
    /// Already seen, nothing new: hollow gray ring.
    Read,
}

impl NavBadge {
    /// Modifier class for the badge dot.
    fn class(self) -> &'static str {
        match self {
            NavBadge::Updated => "nav-badge-updated",
            NavBadge::Error => "nav-badge-error",
            NavBadge::Read => "nav-badge-read",
        }
    }

    /// Text for screen readers and the hover tooltip.
    fn label(self) -> &'static str {
        match self {
            NavBadge::Updated => "Updated",
            NavBadge::Error => "Has errors",
            NavBadge::Read => "Read",
        }
    }
}

/// One entry in the sidebar. A group has `children`; a leaf has a `route` (or none yet).
#[derive(PartialEq)]
struct NavItem {
    /// Stable key, used for the open/closed state of groups.
    id: &'static str,
    label: &'static str,
    /// Lucide icon. Top-level items draw it in a rounded tile, children as a small plain icon.
    icon: Option<&'static str>,
    /// Optional status badge on the right of the row. `None` = no badge.
    badge: Option<NavBadge>,
    /// `None` = the page isn't built yet, so the entry is shown disabled.
    route: Option<Route>,
    /// Groups listed here start expanded.
    open_by_default: bool,
    children: &'static [NavItem],
}

/// One module button in the far-left rail.
struct RailItem {
    label: &'static str,
    icon: &'static str,
}

/// Placeholder until the session gives us the real user's initials.
const USER_INITIALS: &str = "CA";
/// Placeholder until the session gives us the real user's first name.
const USER_FIRST_NAME: &str = "Cedrick";

/// "Good morning/afternoon/evening" from the browser's local time.
fn time_greeting() -> &'static str {
    let hour: u32 = js_sys::Date::new_0().get_hours();
    match hour {
        0..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

static RAIL: &[RailItem] = &[
    RailItem {
        label: "CRM",
        icon: icons::BRIEFCASE,
    },
    RailItem {
        label: "HRIS",
        icon: icons::BUILDING_2,
    },
    RailItem {
        label: "Messages",
        icon: icons::MESSAGE_SQUARE,
    },
    RailItem {
        label: "Files",
        icon: icons::FOLDER,
    },
    RailItem {
        label: "Analytics",
        icon: icons::CHART_COLUMN,
    },
    RailItem {
        label: "Settings",
        icon: icons::SETTINGS,
    },
];

/// The sidebar tree. Edit this list to add pages; the layout renders it as-is.
/// PLACEHOLDER: the `badge` values on the Dashboards children are example statuses,
/// until the API reports which dashboards were updated, have errors, or were read.
/// Items with `route: None` are placeholders and can be wired up when their page exists.
static NAV: &[NavItem] = &[
    NavItem {
        id: "dashboards",
        label: "Dashboards",
        icon: Some(icons::LAYOUT_DASHBOARD),
        route: None,
        open_by_default: true,
        badge: None,
        children: &[
            NavItem {
                id: "dash-overview",
                label: "Overview",
                icon: Some(icons::LAYOUT_DASHBOARD),
                route: Some(Route::Dashboard {}),
                open_by_default: false,
                badge: Some(NavBadge::Updated),
                children: &[],
            },
            NavItem {
                id: "dash-sales",
                label: "Sales",
                icon: Some(icons::TRENDING_UP),
                route: Some(Route::SalesDashboard {}),
                open_by_default: false,
                badge: Some(NavBadge::Read),
                children: &[],
            },
            NavItem {
                id: "dash-marketing",
                label: "Marketing",
                icon: Some(icons::MEGAPHONE),
                route: None,
                open_by_default: false,
                badge: Some(NavBadge::Updated),
                children: &[],
            },
            NavItem {
                id: "dash-documentation",
                label: "Documentation",
                icon: Some(icons::FILE_TEXT),
                route: None,
                open_by_default: false,
                badge: Some(NavBadge::Read),
                children: &[],
            },
            NavItem {
                id: "dash-system",
                label: "System performance",
                icon: Some(icons::ACTIVITY),
                route: None,
                open_by_default: false,
                badge: Some(NavBadge::Error),
                children: &[],
            },
        ],
    },
    NavItem {
        id: "inbox",
        label: "Inbox",
        icon: Some(icons::INBOX),
        route: None,
        open_by_default: false,
        badge: None,
        children: &[],
    },
    NavItem {
        id: "clients",
        label: "Leads & Clients",
        icon: Some(icons::USERS),
        route: None,
        open_by_default: false,
        badge: None,
        children: &[
            NavItem {
                id: "clients-leads",
                label: "Leads",
                icon: None,
                route: None,
                open_by_default: false,
                badge: None,
                children: &[],
            },
            NavItem {
                id: "clients-clients",
                label: "Clients",
                icon: None,
                route: None,
                open_by_default: false,
                badge: None,
                children: &[],
            },
            NavItem {
                id: "clients-proposals",
                label: "Proposals",
                icon: None,
                route: None,
                open_by_default: false,
                badge: None,
                children: &[],
            },
            NavItem {
                id: "clients-contracts",
                label: "Contracts",
                icon: None,
                route: None,
                open_by_default: false,
                badge: None,
                children: &[],
            },
            NavItem {
                id: "clients-finance",
                label: "Finance",
                icon: None,
                route: None,
                open_by_default: false,
                badge: None,
                children: &[],
            },
        ],
    },
    NavItem {
        id: "calendar",
        label: "Calendar & Tasks",
        icon: Some(icons::CALENDAR),
        route: None,
        open_by_default: false,
        badge: None,
        children: &[],
    },
    NavItem {
        id: "documents",
        label: "Documents",
        icon: Some(icons::FILE_TEXT),
        route: None,
        open_by_default: false,
        badge: None,
        children: &[],
    },
    NavItem {
        id: "reports",
        label: "Reports",
        icon: Some(icons::CHART_COLUMN),
        route: None,
        open_by_default: false,
        badge: None,
        children: &[],
    },
    NavItem {
        id: "settings",
        label: "Settings",
        icon: Some(icons::SETTINGS),
        route: None,
        open_by_default: false,
        badge: None,
        children: &[],
    },
];

/// True when this item, or any of its children, is the page being shown.
fn is_branch_active(item: &NavItem, current: &Route) -> bool {
    item.route.as_ref() == Some(current)
        || item
            .children
            .iter()
            .any(|c: &NavItem| is_branch_active(c, current))
}

/// The item's Lucide icon. Top-level rows get the rounded tile, submenu rows a small plain icon.
#[component]
fn NavItemIcon(svg: &'static str, nested: bool) -> Element {
    if nested {
        rsx! {
            span { class: "nav-subicon",
                Icon { svg, size: 16 }
            }
        }
    } else {
        rsx! {
            span { class: "nav-icon",
                Icon { svg, size: 16 }
            }
        }
    }
}

/// Small status dot at the right of a sidebar row (green = updated, red = errors, hollow gray = read).
#[component]
fn NavBadgeDot(badge: NavBadge) -> Element {
    let label: &'static str = badge.label();
    rsx! {
        span {
            class: "nav-badge {badge.class()}",
            role: "img",
            title: "{label}",
            "aria-label": "{label}",
        }
    }
}

/// One row of the sidebar: a link, a disabled placeholder, or a collapsible group.
/// `nested` is true for submenu rows (children of a group).
#[component]
fn NavRow(
    item: &'static NavItem,
    current: Route,
    open: Signal<Vec<&'static str>>,
    #[props(default = false)] nested: bool,
) -> Element {
    // ---------- group with children ----------
    if !item.children.is_empty() {
        let is_open = open.read().contains(&item.id);
        let branch_active = is_branch_active(item, &current);
        let id = item.id;
        let list_id = format!("nav-group-{id}");

        return rsx! {
            li { class: "nav-item",
                button {
                    r#type: "button",
                    class: if branch_active { "nav-link nav-group-toggle is-branch-active" } else { "nav-link nav-group-toggle" },
                    "aria-expanded": "{is_open}",
                    "aria-controls": "{list_id}",
                    onclick: move |_: MouseEvent| {
                        let mut open = open;
                        let mut list = open.write();
                        if let Some(pos) = list.iter().position(|g: &&'static str| *g == id) {
                            list.remove(pos);
                        } else {
                            list.push(id);
                        }
                    },
                    if let Some(svg) = item.icon {
                        NavItemIcon { svg, nested }
                    }
                    span { class: "nav-label", "{item.label}" }
                    span { class: if is_open { "nav-chevron is-open" } else { "nav-chevron" },
                        Icon { svg: icons::CHEVRON_DOWN, size: 14 }
                    }
                }
                ul {
                    id: "{list_id}",
                    class: if is_open { "nav-children is-open" } else { "nav-children" },
                    hidden: !is_open,
                    for child in item.children.iter() {
                        NavRow {
                            key: "{child.id}",
                            item: child,
                            current: current.clone(),
                            open,
                            nested: true,
                        }
                    }
                }
            }
        };
    }

    // ---------- leaf with a real page ----------
    if let Some(route) = item.route.clone() {
        let active = route == current;
        return rsx! {
            li { class: "nav-item",
                Link {
                    to: route,
                    class: if active { "nav-link is-active" } else { "nav-link" },
                    "aria-current": if active { "page" } else { "false" },
                    if let Some(svg) = item.icon {
                        NavItemIcon { svg, nested }
                    }
                    span { class: "nav-label", "{item.label}" }
                    if let Some(badge) = item.badge {
                        NavBadgeDot { badge }
                    }
                }
            }
        };
    }

    // ---------- leaf whose page isn't built yet ----------
    rsx! {
        li { class: "nav-item",
            button {
                r#type: "button",
                class: "nav-link is-soon",
                disabled: true,
                title: "Coming soon",
                if let Some(svg) = item.icon {
                    NavItemIcon { svg, nested }
                }
                span { class: "nav-label", "{item.label}" }
                if let Some(badge) = item.badge {
                    NavBadgeDot { badge }
                }
            }
        }
    }
}

/// Layout for staff, admin, and super admin.
///
/// ```text
/// [rail] [ navy frame: [sidebar] [ main panel: topbar + page ] ]
/// ```
/// Under 900px the rail is hidden and the sidebar becomes a drawer opened from the topbar.
#[component]
pub fn AuthenticatedLayout() -> Element {
    let route = use_route::<Route>();
    let greeting_sub = shell_greeting_sub(&route);

    let mut drawer_open = use_signal(|| false);
    let mut open_groups = use_signal(|| {
        NAV.iter()
            .filter(|g: &&NavItem| g.open_by_default)
            .map(|g: &NavItem| g.id)
            .collect::<Vec<&'static str>>()
    });

    // On every navigation: close the drawer and make sure the active group is expanded.
    use_effect(use_reactive!(|route| {
        drawer_open.set(false);
        for group in NAV.iter() {
            if !group.children.is_empty() && is_branch_active(group, &route) {
                let mut list = open_groups.write();
                if !list.contains(&group.id) {
                    list.push(group.id);
                }
            }
        }
    }));

    rsx! {
        div {
            class: if drawer_open() { "shell is-drawer-open" } else { "shell" },
            onkeydown: move |evt: KeyboardEvent| {
                if evt.key() == Key::Escape {
                    drawer_open.set(false);
                }
            },

            // ---------- far-left module rail ----------
            nav { class: "shell-rail", "aria-label": "Modules",
                for (index , module) in RAIL.iter().enumerate() {
                    button {
                        key: "{module.label}",
                        r#type: "button",
                        class: if index == 0 { "rail-btn is-active" } else { "rail-btn" },
                        title: "{module.label}",
                        "aria-label": "{module.label}",
                        "aria-current": if index == 0 { "true" } else { "false" },
                        Icon { svg: module.icon, size: 20 }
                    }
                }
            }

            div { class: "shell-frame",
                // ---------- sidebar ----------
                aside { id: "app-sidebar", class: "shell-sidebar",
                    div { class: "shell-brand",
                        img {
                            class: "shell-brand-logo",
                            src: COMPANY_LOGO,
                            alt: "WISE Immigration and Study Services",
                        }
                    }

                    // role "navigation" keeps the landmark a <nav> would give.
                    ScrollArea {
                        axis: ScrollAxis::Vertical,
                        tone: ScrollTone::Dark,
                        class: "shell-nav",
                        role: "navigation",
                        label: "Main",
                        ul { class: "nav-list",
                            for item in NAV.iter() {
                                NavRow {
                                    key: "{item.id}",
                                    item,
                                    current: route.clone(),
                                    open: open_groups,
                                }
                            }
                        }
                    }
                }

                // ---------- main panel ----------
                div { class: "shell-main",
                    header { class: "shell-topbar",
                        button {
                            r#type: "button",
                            class: "round-btn shell-menu-btn",
                            "aria-label": "Open menu",
                            "aria-controls": "app-sidebar",
                            "aria-expanded": "{drawer_open()}",
                            onclick: move |_: MouseEvent| drawer_open.set(true),
                            Icon { svg: icons::MENU, size: 18 }
                        }

                        div { class: "shell-greeting",
                            h2 { class: "shell-greeting-title",
                                "{time_greeting()}, "
                                span { class: "shell-greeting-name", "{USER_FIRST_NAME}" }
                            }
                            p { class: "shell-greeting-sub", "{greeting_sub}" }
                        }

                        div { class: "shell-actions",
                            button {
                                r#type: "button",
                                class: "round-btn",
                                title: "Notifications",
                                "aria-label": "Notifications",
                                Icon { svg: icons::BELL, size: 18 }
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
                                class: "round-btn round-btn-avatar",
                                title: "Your account",
                                "aria-label": "Your account",
                                "{USER_INITIALS}"
                            }
                        }
                    }

                    // role "main" keeps the landmark a <main> would give.
                    ScrollArea {
                        axis: ScrollAxis::Both,
                        class: "shell-content",
                        role: "main",
                        Outlet::<Route> {}
                    }
                }
            }

            // Click-away layer behind the drawer (small screens only)
            button {
                r#type: "button",
                class: "shell-scrim",
                tabindex: "-1",
                "aria-label": "Close menu",
                onclick: move |_: MouseEvent| drawer_open.set(false),
            }
        }
    }
}

/// Layout for unknown pages, app errors, and server errors.
#[component]
pub fn ErrorLayout() -> Element {
    rsx! {
        main { class: "error-layout", Outlet::<Route> {} }
    }
}

/// Friendly 404: Owly explains in a speech bubble that the page doesn't exist.
#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    let path = format!("/{}", segments.join("/"));
    let nav = navigator();

    rsx! {
        div { class: "nf",
            div { class: "nf-scene",
                div { class: "nf-bubble", role: "status",
                    p { class: "nf-bubble-title", "Hoo-hoo! I looked everywhere..." }
                    p {
                        "...but I couldn't find "
                        code { "{path}" }
                        ". It may have moved, or the link might have a typo."
                    }
                }

                div { class: "nf-owl-wrap",
                    span { class: "nf-code", "aria-hidden": "true", "404" }
                    img {
                        class: "nf-owl",
                        src: OWLY,
                        alt: "Owly, the Wise mascot",
                    }
                }
            }

            h1 { class: "nf-title", "Page not found" }

            div { class: "nf-actions",
                PrimaryButton {
                    onclick: move |_| {
                        nav.push(Route::Dashboard {});
                    },
                    "Take me home"
                }
                SecondaryButton { onclick: move |_| nav.go_back(), "Go back" }
            }
        }
    }
}