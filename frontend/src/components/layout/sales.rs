//! Sales department sidebar menus and the routes that use the Sales shell.

use crate::access::Access;
use crate::components::icons;
use crate::routes::Route;

use super::layout::{group, leaf, NavItem};

/// Sales group in the main (admin) sidebar.
pub(super) fn main_group(access: &Access) -> NavItem {
    let mut children = vec![
        leaf(
            "sales-pipeline",
            "Pipeline",
            Some(icons::TRENDING_UP),
            Route::SalesPipeline {},
        ),
        leaf(
            "sales-clients",
            "Clients",
            Some(icons::BRIEFCASE),
            Route::SalesClients {},
        ),
        leaf(
            "sales-proposals",
            "Proposals",
            Some(icons::FILE_TEXT),
            Route::SalesProposals {},
        ),
        leaf(
            "sales-appointments",
            "Appointments",
            Some(icons::CALENDAR),
            Route::SalesAppointments {},
        ),
        leaf(
            "sales-followups",
            "Follow-ups",
            Some(icons::BELL),
            Route::SalesFollowUps {},
        ),
        leaf(
            "sales-lookups",
            "Lookups",
            Some(icons::CHART_COLUMN),
            Route::SalesLookups {},
        ),
    ];
    if access.sales_manager {
        children.push(leaf(
            "sales-approvals",
            "Approvals",
            Some(icons::BADGE_CHECK),
            Route::SalesApprovals {},
        ));
        children.push(leaf(
            "sales-rankings",
            "Rankings",
            Some(icons::ACTIVITY),
            Route::SalesRankings {},
        ));
    }
    group("sales", "Sales", icons::TRENDING_UP, false, children)
}

/// Sales department sidebar: Dashboard first, then the Sales pages.
pub(super) fn sidebar_links(access: &Access) -> Vec<NavItem> {
    let mut links = vec![
        leaf(
            "sales-home",
            "Dashboard",
            Some(icons::LAYOUT_DASHBOARD),
            Route::SalesDashboard {},
        ),
        leaf(
            "sales-leads",
            "Leads",
            Some(icons::USERS),
            Route::SalesLeads {},
        ),
        leaf(
            "sales-pipeline",
            "Pipeline",
            Some(icons::TRENDING_UP),
            Route::SalesPipeline {},
        ),
        leaf(
            "sales-clients",
            "Clients",
            Some(icons::BRIEFCASE),
            Route::SalesClients {},
        ),
        leaf(
            "sales-proposals",
            "Proposals",
            Some(icons::FILE_TEXT),
            Route::SalesProposals {},
        ),
        leaf(
            "sales-appointments",
            "Appointments",
            Some(icons::CALENDAR),
            Route::SalesAppointments {},
        ),
        leaf(
            "sales-followups",
            "Follow-ups",
            Some(icons::BELL),
            Route::SalesFollowUps {},
        ),
        leaf(
            "sales-lookups",
            "Lookups",
            Some(icons::CHART_COLUMN),
            Route::SalesLookups {},
        ),
    ];
    if access.sales_manager {
        links.push(leaf(
            "sales-approvals",
            "Approvals",
            Some(icons::BADGE_CHECK),
            Route::SalesApprovals {},
        ));
        links.push(leaf(
            "sales-rankings",
            "Rankings",
            Some(icons::ACTIVITY),
            Route::SalesRankings {},
        ));
    }
    links
}

/// True for pages that use the Sales department shell.
pub(super) fn owns_route(route: &Route) -> bool {
    matches!(
        route,
        Route::SalesDashboard {}
            | Route::SalesLeads {}
            | Route::SalesLead { .. }
            | Route::SalesPipeline {}
            | Route::SalesClients {}
            | Route::SalesClient { .. }
            | Route::SalesProposals {}
            | Route::SalesProposal { .. }
            | Route::SalesAppointments {}
            | Route::SalesFollowUps {}
            | Route::SalesLookups {}
            | Route::SalesApprovals {}
            | Route::SalesRankings {}
    )
}
