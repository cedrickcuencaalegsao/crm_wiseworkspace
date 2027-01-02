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
        vec![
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
        ],
    )
}

/// Marketing department sidebar: Dashboard first, then the Marketing pages.
/// Lead management is inserted right below Dashboard by `department_nav`, so Web forms
/// follows it. The standalone Leads row is gone because leads live under Lead management.
pub(super) fn sidebar_links(access: &crate::access::Access) -> Vec<NavItem> {
    let mut links = vec![
        leaf(
            "mkt-home",
            "Dashboard",
            Some(icons::LAYOUT_DASHBOARD),
            Route::MarketingDashboard {},
        ),
        leaf(
            "mkt-forms",
            "Web forms",
            Some(icons::FILE_TEXT),
            Route::MarketingForms {},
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
            "mkt-walk-in",
            "Walk-in",
            Some(icons::PERSON_WALKING),
            Route::MarketingWalkIn {},
        ),
    ];
    if access.marketing_manager {
        links.push(leaf(
            "mkt-proposals",
            "Proposals",
            Some(icons::FILE_TEXT),
            Route::SalesProposals {},
        ));
        links.push(leaf(
            "mkt-approvals",
            "Approvals",
            Some(icons::BADGE_CHECK),
            Route::SalesApprovals {},
        ));
    }
    links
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
            | Route::SalesProposals {}
            | Route::SalesProposal { .. }
            | Route::SalesApprovals {}
    )
}
