// The Routable derive generates a fallback step after the catch-all 404 route
// that can never run; this silences that warning for this file only.
#![allow(unreachable_code)]

use dioxus::prelude::*;

use crate::components::layout::{
    AuthenticatedLayout, ErrorLayout, NotFound, PortalLayout, PublicLayout,
};
use crate::views::auth::{
    AdminAuth, AuthUI, ClientAuth, ClientSetPassword, ConfirmOTP, ForgetPassword, RequestAccess,
    ResetPassword,
};
use crate::views::portal::{
    ClientApplications, ClientContract, ClientContracts, ClientDocuments, ClientHome,
    ClientMessages, ClientPayments, ClientVisa,
    ClientProfile, ClientProposal, ClientProposals, ClientReminders, ClientUpdates, Landing,
};
use crate::views::staff::admin::{
    AdminApi, AdminArchive, AdminAudit, AdminBackups, AdminBranches, AdminClients, AdminErrors,
    AdminHome, AdminInstitutions, AdminMasterlists, AdminPackages, AdminRecords, AdminReports,
    AdminAccessRequests, AdminRole, AdminSettings, AdminUser, AdminUsers, AdminWorkflows,
};
use crate::views::staff::client_management::{
    ClientManagement, ClientManagementAllClients, ClientManagementAoClients,
    ClientManagementAssignDocuOfficer, ClientManagementAssignments,
    ClientManagementConfirmedClients, ClientManagementPoClients, ClientManagementReassignment,
};
use crate::views::staff::dashboard::Dashboard;
use crate::views::staff::dashboards::documentation::DocumentationDashboard;
use crate::views::staff::dashboards::finance::FinanceDashboard;
use crate::views::staff::dashboards::marketing::marketing::MarketingDashboard;
use crate::views::staff::dashboards::sales::SalesDashboard;
use crate::views::staff::dashboards::system::SystemDashboard;
use crate::views::staff::documentation::{
    DocumentationClient, DocumentationClients, DocumentationDocuments, DocumentationReminders,
    DocumentationStages,
};
use crate::views::staff::finance::{
    FinanceClients, FinanceContracts, FinanceInvoices, FinancePayments, FinanceRenewals,
    FinanceReports,
};
use crate::views::staff::lead_management::{
    LeadManagementCoAssignmentCount, LeadManagementCoEngagementCount, LeadManagementLeads,
    LeadManagementMyAssigned, LeadManagementMyRecentEngagement, LeadManagementMyTop50,
    LeadManagementReassignment, LeadManagementRecentEngagement, LeadManagementRecentlyAssigned,
    LeadManagementRecentlyEncoded, LeadManagementTop50, LeadManagementUnassigned,
};
use crate::views::staff::marketing::{
    MarketingEvent, MarketingEvents, MarketingForms, MarketingFsw, MarketingLead, MarketingLeads,
    MarketingWalkIn,
};
use crate::views::staff::sales::{
    SalesAppointments, SalesApprovals, SalesClient, SalesClients, SalesFollowUps, SalesLead,
    SalesLeads, SalesLookups, SalesPipeline, SalesProposal, SalesProposals, SalesRankings,
};
use crate::views::staff::shared::{
    Chats, Notifications, Security, StaffCalendar as Calendar, Tasks,
};

#[derive(Routable, PartialEq, Clone, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[layout(BrowserTitleLayout)]
    // Public pages: landing, client sign-in, staff and admin sign-in, plus staff account recovery.
    #[layout(PublicLayout)]
        #[route("/")]
        Landing {},

        #[route("/auth/client")]
        ClientAuth {},

        #[route("/auth/client/set-password?:token&:next")]
        ClientSetPassword { token: String, next: Option<String> },

        #[route("/auth/staff")]
        AuthUI {},

        #[route("/auth/admin")]
        AdminAuth {},

        #[route("/auth/staff/request-access")]
        RequestAccess {},

        #[route("/auth/staff/forgot-password")]
        ForgetPassword {},

        #[route("/auth/staff/confirm-otp?:token&:email")]
        ConfirmOTP { token: String, email: Option<String> },

        #[route("/auth/staff/reset-password?:token")]
        ResetPassword { token: String },
    #[end_layout]

    // Signed-in client portal. Staff and admin use the dashboard shell below.
    #[layout(PortalLayout)]
        #[route("/portal")]
        ClientHome {},

        #[route("/portal/updates")]
        ClientUpdates {},

        #[route("/portal/proposals")]
        ClientProposals {},

        #[route("/portal/proposals/:id")]
        ClientProposal { id: String },

        #[route("/portal/contracts")]
        ClientContracts {},

        #[route("/portal/contracts/:id")]
        ClientContract { id: String },

        #[route("/portal/payments")]
        ClientPayments {},

        #[route("/portal/documents")]
        ClientDocuments {},

        #[route("/portal/applications")]
        ClientApplications {},

        #[route("/portal/visa")]
        ClientVisa {},

        #[route("/portal/profile")]
        ClientProfile {},

        #[route("/portal/messages")]
        ClientMessages {},

        #[route("/portal/reminders")]
        ClientReminders {},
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

        #[route("/dashboard/finance")]
        FinanceDashboard {},

        #[route("/dashboard/system")]
        SystemDashboard {},

        #[route("/notifications")]
        Notifications {},

        #[route("/tasks")]
        Tasks {},

        #[route("/calendar")]
        Calendar {},

        #[route("/chats?:conversation")]
        Chats { conversation: Option<String> },

        #[route("/settings/security")]
        Security {},

        #[route("/lead-management/leads")]
        LeadManagementLeads {},

        #[route("/lead-management/recently-encoded")]
        LeadManagementRecentlyEncoded {},

        #[route("/lead-management/recently-assigned")]
        LeadManagementRecentlyAssigned {},

        #[route("/lead-management/co-assignment-count")]
        LeadManagementCoAssignmentCount {},

        #[route("/lead-management/co-engagement-count")]
        LeadManagementCoEngagementCount {},

        #[route("/lead-management/top-50")]
        LeadManagementTop50 {},

        #[route("/lead-management/my-top-50")]
        LeadManagementMyTop50 {},

        #[route("/lead-management/recent-engagement")]
        LeadManagementRecentEngagement {},

        #[route("/lead-management/my-recent-engagement")]
        LeadManagementMyRecentEngagement {},

        #[route("/lead-management/unassigned")]
        LeadManagementUnassigned {},

        #[route("/lead-management/my-assigned")]
        LeadManagementMyAssigned {},

        #[route("/lead-management/reassignment")]
        LeadManagementReassignment {},

        #[route("/client-management")]
        ClientManagement {},

        #[route("/client-management/all")]
        ClientManagementAllClients {},

        #[route("/client-management/confirmed")]
        ClientManagementConfirmedClients {},

        #[route("/client-management/assign-docu-officer")]
        ClientManagementAssignDocuOfficer {},

        #[route("/client-management/assignments")]
        ClientManagementAssignments {},

        #[route("/client-management/po-clients")]
        ClientManagementPoClients {},

        #[route("/client-management/ao-clients")]
        ClientManagementAoClients {},

        #[route("/client-management/reassignment")]
        ClientManagementReassignment {},

        #[route("/marketing/leads")]
        MarketingLeads {},

        #[route("/marketing/leads/:id")]
        MarketingLead { id: String },

        #[route("/marketing/events")]
        MarketingEvents {},

        #[route("/marketing/events/:id")]
        MarketingEvent { id: String },

        #[route("/marketing/fsw")]
        MarketingFsw {},

        #[route("/marketing/forms")]
        MarketingForms {},

        #[route("/marketing/walk-in")]
        MarketingWalkIn {},

        #[route("/sales/leads")]
        SalesLeads {},

        #[route("/sales/leads/:id")]
        SalesLead { id: String },

        #[route("/sales/pipeline")]
        SalesPipeline {},

        #[route("/sales/clients")]
        SalesClients {},

        #[route("/sales/clients/:id")]
        SalesClient { id: String },

        #[route("/sales/proposals")]
        SalesProposals {},

        #[route("/sales/proposals/:id")]
        SalesProposal { id: String },

        #[route("/sales/appointments")]
        SalesAppointments {},

        #[route("/sales/follow-ups")]
        SalesFollowUps {},

        #[route("/sales/approvals")]
        SalesApprovals {},

        #[route("/sales/rankings")]
        SalesRankings {},

        #[route("/sales/lookups")]
        SalesLookups {},

        #[route("/finance/clients")]
        FinanceClients {},

        #[route("/finance/payments")]
        FinancePayments {},

        #[route("/finance/contracts")]
        FinanceContracts {},

        #[route("/finance/invoices")]
        FinanceInvoices {},

        #[route("/finance/renewals")]
        FinanceRenewals {},

        #[route("/finance/reports")]
        FinanceReports {},

        #[route("/documentation/clients")]
        DocumentationClients {},

        #[route("/documentation/clients/:id")]
        DocumentationClient { id: String },

        #[route("/documentation/documents")]
        DocumentationDocuments {},

        #[route("/documentation/stages")]
        DocumentationStages {},

        #[route("/documentation/reminders")]
        DocumentationReminders {},

        #[route("/admin")]
        AdminHome {},

        #[route("/admin/masterlists")]
        AdminMasterlists {},

        #[route("/admin/users?:tab")]
        AdminUsers { tab: Option<String> },

        #[route("/admin/users/:id")]
        AdminUser { id: String },

        #[route("/admin/roles/:id")]
        AdminRole { id: String },

        #[route("/admin/access-requests?:request")]
        AdminAccessRequests { request: Option<String> },

        #[route("/admin/packages")]
        AdminPackages {},

        #[route("/admin/records")]
        AdminRecords {},

        #[route("/admin/audit")]
        AdminAudit {},

        #[route("/admin/archive")]
        AdminArchive {},

        #[route("/admin/backups")]
        AdminBackups {},

        #[route("/admin/errors")]
        AdminErrors {},

        #[route("/admin/workflows")]
        AdminWorkflows {},

        #[route("/admin/api")]
        AdminApi {},

        #[route("/admin/institutions")]
        AdminInstitutions {},

        #[route("/admin/settings")]
        AdminSettings {},

        #[route("/admin/reports")]
        AdminReports {},

        #[route("/admin/branches")]
        AdminBranches {},

        #[route("/admin/clients")]
        AdminClients {},
    #[end_layout]

    // Catch-all 404. Keep this last.
    #[layout(ErrorLayout)]
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

/// Sets the browser tab title inside the router, on the first load and on navigation.
#[component]
fn BrowserTitleLayout() -> Element {
    let route = use_route::<Route>();
    let title = route.browser_title();
    rsx! {
        document::Title { "{title}" }
        Outlet::<Route> {}
    }
}

impl Route {
    fn browser_title(&self) -> String {
        if matches!(self, Route::NotFound { .. }) {
            return shared::APP_NAME.to_owned();
        }
        let url = self.to_string();
        let path = url.split(['?', '#']).next().unwrap_or("");
        let mut segments = path.split('/').filter(|segment| !segment.is_empty());
        let first = segments.next().unwrap_or("");
        let second = segments.next().unwrap_or("");

        let label = match first {
            "portal" => "Client",
            "dashboard" => match second {
                "sales" => "Sales",
                "marketing" => "Marketing",
                "finance" => "Finance",
                "documentation" => "Documentation",
                _ => "Dashboards",
            },
            "sales" => "Sales",
            "marketing" => "Marketing",
            "finance" => "Finance",
            "documentation" => "Documentation",
            "admin" => "Admin",
            "lead-management" => "Marketing",
            "client-management" => "Client management",
            "auth" => match second {
                "client" => "Client",
                "admin" => "Admin",
                _ => "Sign in",
            },
            "notifications" => "Notifications",
            "tasks" => "Tasks",
            "calendar" => "Calendar",
            "chats" => "Chats",
            "settings" => match second {
                "security" => "Security",
                _ => "Settings",
            },
            _ => return shared::APP_NAME.to_owned(),
        };
        format!("{label} | {}", shared::APP_NAME)
    }
}
