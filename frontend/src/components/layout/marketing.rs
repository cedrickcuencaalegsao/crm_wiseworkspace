//! Marketing department sidebar menus and the routes that use the Marketing shell.

use crate::components::icons;
use crate::routes::Route;

use super::layout::{group, leaf, NavItem};

/// Marketing group in the main (admin) sidebar.
pub(super) fn main_group() -> NavItem {
    group(
        "marketing",
        "Marketing",
        icons::MEGAPHONE,
        false,
        vec![
            leaf("mkt-leads", "Leads", None, Route::MarketingLeads {}),
            leaf("mkt-events", "Events", None, Route::MarketingEvents {}),
            leaf("mkt-fsw", "FSW leads", None, Route::MarketingFsw {}),
            leaf("mkt-forms", "Web forms", None, Route::MarketingForms {}),
            leaf("mkt-walk-in", "Walk-in", None, Route::MarketingWalkIn {}),
        ],
    )
}

/// Marketing department sidebar: Dashboard first, then the Marketing pages.
pub(super) fn sidebar_links() -> Vec<NavItem> {
    vec![
        leaf(
            "mkt-home",
            "Dashboard",
            Some(icons::LAYOUT_DASHBOARD),
            Route::MarketingDashboard {},
        ),
        leaf(
            "mkt-leads",
            "Leads",
            Some(icons::USERS),
            Route::MarketingLeads {},
        ),
        leaf(
            "mkt-events",
            "Events",
            Some(icons::CALENDAR),
            Route::MarketingEvents {},
        ),
        leaf(
            "mkt-fsw",
            "FSW leads",
            Some(icons::MEGAPHONE),
            Route::MarketingFsw {},
        ),
        leaf(
            "mkt-forms",
            "Web forms",
            Some(icons::FILE_TEXT),
            Route::MarketingForms {},
        ),
        leaf(
            "mkt-walk-in",
            "Walk-in",
            Some(icons::PERSON_WALKING),
            Route::MarketingWalkIn {},
        ),
    ]
}

/// True for pages that use the Marketing department shell.
pub(super) fn owns_route(route: &Route) -> bool {
    matches!(
        route,
        Route::MarketingDashboard {}
            | Route::MarketingLeads {}
            | Route::MarketingLead { .. }
            | Route::MarketingEvents {}
            | Route::MarketingEvent { .. }
            | Route::MarketingFsw {}
            | Route::MarketingForms {}
            | Route::MarketingWalkIn {}
    )
}
