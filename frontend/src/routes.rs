// The Routable derive generates a fallback step after the catch-all 404 route
// that can never run; this silences that warning for this file only.
#![allow(unreachable_code)]

use dioxus::prelude::*;

use crate::components::layout::{
    AuthenticatedLayout, ErrorLayout, NotFound, PortalLayout, PublicLayout,
};
use crate::views::auth::{
    AdminAuth, AuthUI, ClientAuth, ConfirmOTP, ForgetPassword, RequestAccess, ResetPassword,
};
use crate::views::portal::{ClientHome, Landing};
use crate::views::staff::dashboard::Dashboard;
use crate::views::staff::dashboards::documentation::DocumentationDashboard;
use crate::views::staff::dashboards::marketing::marketing::MarketingDashboard;
use crate::views::staff::dashboards::marketing::sales::SalesDashboard;
use crate::views::staff::dashboards::system::SystemDashboard;

#[derive(Routable, PartialEq, Clone, Debug)]
#[rustfmt::skip]
pub enum Route {
    // Public pages: landing, client sign-in, staff and admin sign-in, plus staff account recovery.
    #[layout(PublicLayout)]
        #[route("/")]
        Landing {},

        #[route("/auth/client")]
        ClientAuth {},

        #[route("/auth/staff")]
        AuthUI {},

        #[route("/auth/admin")]
        AdminAuth {},

        #[route("/auth/staff/request-access")]
        RequestAccess {},

        #[route("/auth/staff/forgot-password")]
        ForgetPassword {},

        #[route("/auth/staff/confirm-otp?:token")]
        ConfirmOTP { token: String },

        #[route("/auth/staff/reset-password?:token")]
        ResetPassword { token: String },
    #[end_layout]

    // Signed-in client portal. Staff and admin use the dashboard shell below.
    #[layout(PortalLayout)]
        #[route("/portal")]
        ClientHome {},
    #[end_layout]

        // Signed-in app shell (rail + sidebar + topbar). Staff and admin pages go inside this layout.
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
