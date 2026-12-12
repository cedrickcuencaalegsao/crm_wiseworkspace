// The Routable derive generates a fallback step after the catch-all 404 route
// that can never run; this silences that warning for this file only.
#![allow(unreachable_code)]

use dioxus::prelude::*;

use crate::components::layout::{AuthenticatedLayout, ErrorLayout, NotFound, PublicLayout};
use crate::views::auth::{AuthUI, ConfirmOTP, ForgetPassword, RequestAccess, ResetPassword};
use crate::views::staff::dashboard::Dashboard;
use crate::views::staff::dashboards::documentation::DocumentationDashboard;
use crate::views::staff::dashboards::marketing::marketing::MarketingDashboard;
use crate::views::staff::dashboards::marketing::sales::SalesDashboard;
use crate::views::staff::dashboards::system::SystemDashboard;

#[derive(Routable, PartialEq, Clone, Debug)]
#[rustfmt::skip]
pub enum Route {
    // Public pages: login, forgot password, anything that doesn't need a session.
    #[layout(PublicLayout)]
        #[route("/")]
        AuthUI {},

        #[route("/request-access")]
        RequestAccess {},

        #[route("/forgot-password")]
        ForgetPassword {},

        #[route("/confirm-otp?:token")]
        ConfirmOTP { token: String },

        #[route("/reset-password?:token")]
        ResetPassword { token: String },
    #[end_layout]

        // Signed-in app shell (rail + sidebar + topbar). Staff pages go inside this layout.
    #[layout(AuthenticatedLayout)]
        #[route("/dashboard")]
        Dashboard {},

        #[route("/dashboard/sales")]
        SalesDashboard {},

        #[route("/dashboard/marketing")]
        MarketingDashboard {},

        #[route("/dashboard/documentation")]
        DocumentationDashboard {},

        #[route("/dashboard/system")]
        SystemDashboard {},
    #[end_layout]

    // Catch-all 404. Keep this last.
    #[layout(ErrorLayout)]
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}
