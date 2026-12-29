//! Finance department sidebar menus and the routes that use the Finance shell.

use crate::components::icons;
use crate::routes::Route;

use super::layout::{group, leaf, NavItem};

/// Finance group in the main (admin) sidebar.
pub(super) fn main_group() -> NavItem {
    group(
        "finance",
        "Finance",
        icons::CHART_COLUMN,
        false,
        vec![
            leaf(
                "fin-clients",
                "Client lookup",
                Some(icons::USERS),
                Route::FinanceClients {},
            ),
            leaf(
                "fin-payments",
                "Payments",
                Some(icons::WALLET),
                Route::FinancePayments {},
            ),
            leaf(
                "fin-contracts",
                "Contracts",
                Some(icons::FILE_SIGNATURE),
                Route::FinanceContracts {},
            ),
            leaf(
                "fin-invoices",
                "Invoices",
                Some(icons::RECEIPT),
                Route::FinanceInvoices {},
            ),
            leaf(
                "fin-renewals",
                "Renewals",
                Some(icons::CALENDAR),
                Route::FinanceRenewals {},
            ),
            leaf(
                "fin-reports",
                "Revenue",
                Some(icons::TRENDING_UP),
                Route::FinanceReports {},
            ),
        ],
    )
}

/// Finance department sidebar: Dashboard first, then the Finance pages.
pub(super) fn sidebar_links() -> Vec<NavItem> {
    vec![
        leaf(
            "fin-home",
            "Dashboard",
            Some(icons::LAYOUT_DASHBOARD),
            Route::FinanceDashboard {},
        ),
        leaf(
            "fin-clients",
            "Client lookup",
            Some(icons::USERS),
            Route::FinanceClients {},
        ),
        leaf(
            "fin-payments",
            "Payments",
            Some(icons::CHART_COLUMN),
            Route::FinancePayments {},
        ),
        leaf(
            "fin-contracts",
            "Contracts",
            Some(icons::FILE_TEXT),
            Route::FinanceContracts {},
        ),
        leaf(
            "fin-invoices",
            "Invoices",
            Some(icons::FILE_TEXT),
            Route::FinanceInvoices {},
        ),
        leaf(
            "fin-renewals",
            "Renewals",
            Some(icons::CALENDAR),
            Route::FinanceRenewals {},
        ),
        leaf(
            "fin-reports",
            "Revenue",
            Some(icons::TRENDING_UP),
            Route::FinanceReports {},
        ),
    ]
}

/// True for pages that use the Finance department shell.
pub(super) fn owns_route(route: &Route) -> bool {
    matches!(
        route,
        Route::FinanceDashboard {}
            | Route::FinanceClients {}
            | Route::FinancePayments {}
            | Route::FinanceContracts {}
            | Route::FinanceInvoices {}
            | Route::FinanceRenewals {}
            | Route::FinanceReports {}
    )
}
