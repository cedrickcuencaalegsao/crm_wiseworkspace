//! Documentation department sidebar menus and the routes that use the Documentation shell.

use crate::components::icons;
use crate::routes::Route;

use super::layout::{group, leaf, NavItem};

/// Documentation group in the main (admin) sidebar.
pub(super) fn main_group() -> NavItem {
    group(
        "documentation",
        "Documentation",
        icons::FILE_TEXT,
        false,
        vec![
            leaf(
                "doc-clients",
                "Clients",
                Some(icons::USERS),
                Route::DocumentationClients {},
            ),
            leaf(
                "doc-documents",
                "Documents",
                Some(icons::FILE_TEXT),
                Route::DocumentationDocuments {},
            ),
            leaf(
                "doc-stages",
                "Stages",
                Some(icons::ACTIVITY),
                Route::DocumentationStages {},
            ),
            leaf(
                "doc-reminders",
                "Reminders",
                Some(icons::BELL),
                Route::DocumentationReminders {},
            ),
        ],
    )
}

/// Documentation department sidebar: Dashboard first, then the Documentation pages.
pub(super) fn sidebar_links() -> Vec<NavItem> {
    vec![
        leaf(
            "doc-home",
            "Dashboard",
            Some(icons::LAYOUT_DASHBOARD),
            Route::DocumentationDashboard {},
        ),
        leaf(
            "doc-clients",
            "Clients",
            Some(icons::USERS),
            Route::DocumentationClients {},
        ),
        leaf(
            "doc-documents",
            "Documents",
            Some(icons::FILE_TEXT),
            Route::DocumentationDocuments {},
        ),
        leaf(
            "doc-stages",
            "Stages",
            Some(icons::ACTIVITY),
            Route::DocumentationStages {},
        ),
        leaf(
            "doc-reminders",
            "Reminders",
            Some(icons::BELL),
            Route::DocumentationReminders {},
        ),
    ]
}

/// True for pages that use the Documentation department shell.
pub(super) fn owns_route(route: &Route) -> bool {
    matches!(
        route,
        Route::DocumentationDashboard {}
            | Route::DocumentationClients {}
            | Route::DocumentationClient { .. }
            | Route::DocumentationDocuments {}
            | Route::DocumentationStages {}
            | Route::DocumentationReminders {}
    )
}
