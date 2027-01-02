use dioxus::prelude::*;

use crate::access::{use_access, Access};
use crate::assets::{COMPANY_LOGO, OWLY};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::components::owly::{use_owly_provider, OwlyChat};
use crate::components::scroll_area::{ScrollArea, ScrollAxis, ScrollTone};
use crate::components::topbar::{provide_shell_search, Topbar};
use crate::hooks::use_auth::{remember_access_request_redirect, remember_portal_redirect, use_auth, AuthStatus};
use crate::leads_api::{self, provide_new_lead_refresh};
use crate::routes::Route;
use crate::views::portal::{use_portal_locale_provider, PortalChrome};
use crate::views::staff::unauthorized::Unauthorized;

/// What Owly says above the form on each public page.
fn owly_greeting(route: &Route) -> &'static str {
    match route {
        Route::Landing {} => "Hoo! Welcome to Wise Workspace.",
        Route::ClientAuth {} => "Hoo! Welcome. Sign in to follow your application.",
        Route::AuthUI {} => "Hoo! Welcome back. Sign in and let's get to work.",
        Route::AdminAuth {} => "Hoo! Welcome back. Sign in to manage the workspace.",
        Route::RequestAccess {} => {
            "New here? Tell me about yourself and I'll pass it to the admins."
        }
        Route::ForgetPassword {} => "No worries, it happens! I'll help you get back in.",
        Route::ConfirmOTP { .. } => "I just sent a code to your inbox. Go check it!",
        Route::ResetPassword { .. } => "Almost there! Pick a strong new password.",
        Route::ClientSetPassword { .. } => "Welcome! Choose a password to open your client portal.",
        _ => "Hi there!",
    }
}

/// Subtitle under the signed-in topbar; changes with the active page.
fn shell_greeting_sub(route: &Route) -> &'static str {
    match route {
        Route::Dashboard {} => "Company overview for today.",
        Route::SalesDashboard {} => "Sales performance for today.",
        Route::MarketingDashboard {} => "Marketing performance for today.",
        Route::DocumentationDashboard {} => "Documentation performance for today.",
        Route::FinanceDashboard {} => "Finance performance for today.",
        Route::SystemDashboard {} => "System performance for today.",
        Route::Notifications {} => "Updates for your departments.",
        Route::Tasks {} => "Tasks linked to leads, clients, and proposals.",
        Route::Calendar {} => "Your schedule.",
        Route::Chats { .. } => "Portal conversations with your clients.",
        Route::Security {} => "Multi-factor authentication for this session.",
        Route::MarketingLeads {}
        | Route::MarketingLead { .. }
        | Route::MarketingEvents {}
        | Route::MarketingEvent { .. }
        | Route::MarketingFsw {}
        | Route::MarketingForms {}
        | Route::MarketingWalkIn {} => "Marketing.",
        Route::SalesLeads {}
        | Route::SalesLead { .. }
        | Route::SalesPipeline {}
        | Route::SalesClients {}
        | Route::SalesClient { .. }
        | Route::SalesProposals {}
        | Route::SalesProposal { .. }
        | Route::SalesAppointments {}
        | Route::SalesFollowUps {}
        | Route::SalesLookups {} => "Sales.",
        Route::SalesApprovals {} | Route::SalesRankings {} => "Sales manager tools.",
        Route::FinanceClients {}
        | Route::FinancePayments {}
        | Route::FinanceContracts {}
        | Route::FinanceInvoices {}
        | Route::FinanceRenewals {}
        | Route::FinanceReports {} => "Finance.",
        Route::DocumentationClients {}
        | Route::DocumentationClient { .. }
        | Route::DocumentationDocuments {}
        | Route::DocumentationStages {}
        | Route::DocumentationReminders {} => "Documentation.",
        Route::AdminHome {}
        | Route::AdminMasterlists {}
        | Route::AdminUsers { tab: _ }
        | Route::AdminRole { id: _ }
        | Route::AdminUser { id: _ }
        | Route::AdminAccessRequests { request: _ }
        | Route::AdminPackages {}
        | Route::AdminRecords {}
        | Route::AdminAudit {}
        | Route::AdminArchive {}
        | Route::AdminBackups {}
        | Route::AdminErrors {}
        | Route::AdminWorkflows {}
        | Route::AdminApi {}
        | Route::AdminInstitutions {}
        | Route::AdminSettings {}
        | Route::AdminReports {}
        | Route::AdminBranches {}
        | Route::AdminClients {} => "Administration.",
        Route::ClientManagement {} | Route::ClientManagementAllClients {} => {
            "Every client, with their status, stage, case officer, and branch."
        }
        Route::ClientManagementConfirmedClients {} => "Clients with a confirmed proposal.",
        Route::ClientManagementAssignDocuOfficer {} => {
            "Assign a client to a documentation officer."
        }
        Route::ClientManagementAssignments {} => "Current client assignments.",
        Route::ClientManagementPoClients {} => "Clients assigned to a processing officer.",
        Route::ClientManagementAoClients {} => "Clients assigned to an admission officer.",
        Route::ClientManagementReassignment {} => "Move a client from one officer to another.",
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

/// Layout for the signed-in client portal.
/// Navy bar so the white company logo stays visible, then the page.
/// A staff or admin session does not stay here; it is sent to `/dashboard`.
#[component]
pub fn PortalLayout() -> Element {
    let auth = use_auth();
    let nav = navigator();
    use_portal_locale_provider();

    use_effect(move || {
        if let Some(session) = auth.session() {
            if session.is_workspace() {
                nav.replace(session.home());
                return;
            }
        }
        if auth.client().is_none() {
            if let Some(path) = web_sys::window().and_then(|w| w.location().pathname().ok()) {
                remember_portal_redirect(&path);
            }
            nav.replace(Route::ClientAuth {});
        }
    });

    if auth.client().is_none() {
        return rsx! {};
    }

    rsx! {
        div { class: "portal-layout portal-shell",
            PortalChrome {}
            main { class: "portal-main", id: "portal-main", Outlet::<Route> {} }
        }
    }
}

// ===================== signed-in app shell (rail + sidebar + main panel) =====================

/// Status badge shown at the right of a sidebar item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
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

/// One module button in the far-left rail.
struct RailItem {
    label: &'static str,
    icon: &'static str,
    /// Set only for modules that open a page. The rest stay as placeholders.
    route: Option<Route>,
}

static RAIL: &[RailItem] = &[
    RailItem {
        label: "CRM",
        icon: icons::BRIEFCASE,
        route: None,
    },
    RailItem {
        label: "Leads",
        icon: icons::USERS,
        route: Some(Route::SalesLeads {}),
    },
    RailItem {
        label: "Calendar",
        icon: icons::CALENDAR,
        route: Some(Route::Calendar {}),
    },
    RailItem {
        label: "HRIS",
        icon: icons::BUILDING_2,
        route: None,
    },
    RailItem {
        label: "Messages",
        icon: icons::MESSAGE_SQUARE,
        route: None,
    },
    RailItem {
        label: "Files",
        icon: icons::FOLDER,
        route: None,
    },
    RailItem {
        label: "Analytics",
        icon: icons::CHART_COLUMN,
        route: None,
    },
    RailItem {
        label: "Settings",
        icon: icons::SETTINGS,
        route: None,
    },
];

fn on_sales_leads(route: &Route) -> bool {
    matches!(route, Route::SalesLeads {} | Route::SalesLead { .. })
}

/// One entry in the sidebar. A group has children; a leaf has a route.
#[derive(Clone, PartialEq)]
pub(super) struct NavItem {
    id: String,
    label: String,
    icon: Option<&'static str>,
    badge: Option<NavBadge>,
    /// Red count pill. Used for the number of new sales leads.
    count: Option<u32>,
    route: Option<Route>,
    children: Vec<NavItem>,
}

pub(super) fn leaf(id: &str, label: &str, icon: Option<&'static str>, route: Route) -> NavItem {
    NavItem {
        id: id.to_owned(),
        label: label.to_owned(),
        icon,
        badge: None,
        count: None,
        route: Some(route),
        children: Vec::new(),
    }
}

pub(super) fn group(
    id: &str,
    label: &str,
    icon: &'static str,
    children: Vec<NavItem>,
) -> NavItem {
    NavItem {
        id: id.to_owned(),
        label: label.to_owned(),
        icon: Some(icon),
        badge: None,
        count: None,
        route: None,
        children,
    }
}

fn build_nav(access: &Access) -> Vec<NavItem> {
    let mut dashboards = Vec::new();
    if access.allows(&Route::Dashboard {}) {
        dashboards.push(leaf(
            "dash-overview",
            "Overview",
            Some(icons::LAYOUT_DASHBOARD),
            Route::Dashboard {},
        ));
    }
    if access.sales {
        dashboards.push(leaf(
            "dash-sales",
            "Sales",
            Some(icons::TRENDING_UP),
            Route::SalesDashboard {},
        ));
    }
    if access.marketing {
        dashboards.push(leaf(
            "dash-marketing",
            "Marketing",
            Some(icons::MEGAPHONE),
            Route::MarketingDashboard {},
        ));
    }
    if access.finance {
        dashboards.push(leaf(
            "dash-finance",
            "Finance",
            Some(icons::CHART_COLUMN),
            Route::FinanceDashboard {},
        ));
    }
    if access.documentation {
        dashboards.push(leaf(
            "dash-documentation",
            "Documentation",
            Some(icons::FILE_TEXT),
            Route::DocumentationDashboard {},
        ));
    }
    if access.admin {
        dashboards.push(leaf(
            "dash-system",
            "System performance",
            Some(icons::ACTIVITY),
            Route::SystemDashboard {},
        ));
    }

    let mut menu = Vec::new();
    if !dashboards.is_empty() {
        menu.push(group(
            "dashboards",
            "Dashboards",
            icons::LAYOUT_DASHBOARD,
            dashboards,
        ));
    }
    if access.marketing || access.sales {
        menu.push(lead_management_group(false));
    }
    // Client management sits directly below Lead management, for administrators and managers.
    if access.manages_clients() {
        menu.push(client_management_link());
    }
    let calendar = leaf(
        "calendar",
        "Calendar",
        Some(icons::CALENDAR),
        Route::Calendar {},
    );
    let notifications = leaf(
        "notifications",
        "Notifications",
        Some(icons::BELL),
        Route::Notifications {},
    );
    let tasks = leaf("tasks", "Tasks", Some(icons::BADGE_CHECK), Route::Tasks {});

    if access.admin {
        // Admin sidebar: Lead management, then the department groups and Admin.
        // Calendar is in the far-left rail. Chats and Security are not shown.
        menu.extend(department_groups(access));
        menu.push(notifications);
        menu.push(tasks);
    } else {
        menu.extend([
            notifications,
            tasks,
            calendar,
            leaf(
                "chats",
                "Chats",
                Some(icons::MESSAGE_SQUARE),
                Route::Chats { conversation: None },
            ),
            leaf(
                "security",
                "Security",
                Some(icons::SETTINGS),
                Route::Security {},
            ),
        ]);
        menu.extend(department_groups(access));
    }
    menu
}

/// Department groups (Marketing, Sales, Finance, Documentation) and the Admin group
/// for the main sidebar.
fn department_groups(access: &Access) -> Vec<NavItem> {
    let mut groups = Vec::new();
    if access.marketing {
        groups.push(super::marketing::main_group());
    }
    if access.sales {
        groups.push(super::sales::main_group(access));
    }
    if access.finance {
        groups.push(super::finance::main_group());
    }
    if access.documentation {
        groups.push(super::documentation::main_group());
    }
    if access.admin {
        groups.push(group(
            "admin",
            "Admin",
            icons::SETTINGS,
            vec![
                leaf(
                    "admin-home",
                    "Home",
                    Some(icons::LAYOUT_DASHBOARD),
                    Route::AdminHome {},
                ),
                leaf(
                    "admin-master",
                    "Masterlists",
                    Some(icons::SHEET),
                    Route::AdminMasterlists {},
                ),
                leaf(
                    "admin-users",
                    "Users",
                    Some(icons::USERS),
                    Route::AdminUsers { tab: None },
                ),
                leaf(
                    "admin-access-requests",
                    "Access requests",
                    Some(icons::INBOX),
                    Route::AdminAccessRequests { request: None },
                ),
                leaf(
                    "admin-clients",
                    "Clients",
                    Some(icons::USERS),
                    Route::AdminClients {},
                ),
                leaf(
                    "admin-institutions",
                    "Institutions",
                    Some(icons::BRIEFCASE),
                    Route::AdminInstitutions {},
                ),
                leaf(
                    "admin-reports",
                    "Reports",
                    Some(icons::SHEET),
                    Route::AdminReports {},
                ),
                leaf(
                    "admin-branches",
                    "Branches",
                    Some(icons::FOLDER),
                    Route::AdminBranches {},
                ),
                leaf(
                    "admin-settings",
                    "Settings",
                    Some(icons::SETTINGS),
                    Route::AdminSettings {},
                ),
                leaf(
                    "admin-packages",
                    "Packages",
                    Some(icons::BRIEFCASE),
                    Route::AdminPackages {},
                ),
                leaf(
                    "admin-records",
                    "Records",
                    Some(icons::FOLDER),
                    Route::AdminRecords {},
                ),
                leaf(
                    "admin-audit",
                    "Audit",
                    Some(icons::HISTORY),
                    Route::AdminAudit {},
                ),
                leaf(
                    "admin-archive",
                    "Archive",
                    Some(icons::INBOX),
                    Route::AdminArchive {},
                ),
                leaf(
                    "admin-backups",
                    "Backups",
                    Some(icons::REFRESH_CW),
                    Route::AdminBackups {},
                ),
                leaf(
                    "admin-errors",
                    "Errors",
                    Some(icons::CIRCLE_ALERT),
                    Route::AdminErrors {},
                ),
                leaf(
                    "admin-workflows",
                    "Workflows",
                    Some(icons::SLIDERS_HORIZONTAL),
                    Route::AdminWorkflows {},
                ),
                leaf(
                    "admin-api",
                    "API",
                    Some(icons::SETTINGS),
                    Route::AdminApi {},
                ),
            ],
        ));
    }
    groups
}

/// A staff department shell. Admin overview and admin pages are not one of these.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Department {
    Marketing,
    Sales,
    Finance,
    Documentation,
}

impl Department {
    fn label(self) -> &'static str {
        match self {
            Self::Marketing => "Marketing",
            Self::Sales => "Sales",
            Self::Finance => "Finance",
            Self::Documentation => "Documentation",
        }
    }

    fn class_name(self) -> &'static str {
        match self {
            Self::Marketing => "shell--marketing",
            Self::Sales => "shell--sales",
            Self::Finance => "shell--finance",
            Self::Documentation => "shell--documentation",
        }
    }

    fn dashboard(self) -> Route {
        match self {
            Self::Marketing => Route::MarketingDashboard {},
            Self::Sales => Route::SalesDashboard {},
            Self::Finance => Route::FinanceDashboard {},
            Self::Documentation => Route::DocumentationDashboard {},
        }
    }
}

fn department_from_home(access: &Access) -> Option<Department> {
    match access.home() {
        Route::MarketingDashboard {} => Some(Department::Marketing),
        Route::SalesDashboard {} => Some(Department::Sales),
        Route::FinanceDashboard {} => Some(Department::Finance),
        Route::DocumentationDashboard {} => Some(Department::Documentation),
        _ => None,
    }
}

/// The shell follows the signed-in account.
/// An admin account keeps the admin shell on every page, including department
/// dashboards and department tools. A department account uses that department's
/// shell on its pages. Shared tools follow a staff member's home department.
fn shell_department(route: &Route, access: &Access) -> Option<Department> {
    if access.admin {
        return None;
    }
    let from_route = match route {
        _ if super::marketing::owns_route(route) => Some(Department::Marketing),
        _ if super::sales::owns_route(route) => Some(Department::Sales),
        _ if super::finance::owns_route(route) => Some(Department::Finance),
        _ if super::documentation::owns_route(route) => Some(Department::Documentation),
        _ => None,
    };
    if from_route.is_some() {
        return from_route;
    }
    let shared = matches!(
        route,
        Route::Notifications {}
            | Route::Tasks {}
            | Route::Calendar {}
            | Route::Chats { .. }
            | Route::Security {}
            | Route::LeadManagementLeads {}
            | Route::LeadManagementRecentlyEncoded {}
            | Route::LeadManagementRecentlyAssigned {}
            | Route::LeadManagementCoAssignmentCount {}
            | Route::LeadManagementCoEngagementCount {}
            | Route::LeadManagementTop50 {}
            | Route::LeadManagementMyTop50 {}
            | Route::LeadManagementRecentEngagement {}
            | Route::LeadManagementMyRecentEngagement {}
            | Route::LeadManagementUnassigned {}
            | Route::LeadManagementMyAssigned {}
            | Route::LeadManagementReassignment {}
            | Route::ClientManagement {}
            | Route::ClientManagementAllClients {}
            | Route::ClientManagementConfirmedClients {}
            | Route::ClientManagementAssignDocuOfficer {}
            | Route::ClientManagementAssignments {}
            | Route::ClientManagementPoClients {}
            | Route::ClientManagementAoClients {}
            | Route::ClientManagementReassignment {}
    );
    if shared && access.signed_in && !access.admin {
        return department_from_home(access).or_else(|| {
            if access.marketing {
                Some(Department::Marketing)
            } else if access.sales {
                Some(Department::Sales)
            } else {
                None
            }
        });
    }
    None
}

fn workspace_links() -> Vec<NavItem> {
    vec![
        leaf(
            "notifications",
            "Notifications",
            Some(icons::BELL),
            Route::Notifications {},
        ),
        leaf("tasks", "Tasks", Some(icons::BADGE_CHECK), Route::Tasks {}),
        leaf(
            "calendar",
            "Calendar",
            Some(icons::CALENDAR),
            Route::Calendar {},
        ),
        leaf(
            "chats",
            "Chats",
            Some(icons::MESSAGE_SQUARE),
            Route::Chats { conversation: None },
        ),
        leaf(
            "security",
            "Security",
            Some(icons::SETTINGS),
            Route::Security {},
        ),
    ]
}

fn department_links(department: Department, access: &Access) -> Vec<NavItem> {
    match department {
        Department::Marketing => super::marketing::sidebar_links(access),
        Department::Sales => super::sales::sidebar_links(access),
        Department::Finance => super::finance::sidebar_links(),
        Department::Documentation => super::documentation::sidebar_links(),
    }
}

fn department_switches(current: Department, access: &Access) -> Vec<NavItem> {
    let mut links = Vec::new();
    if access.allows(&Route::Dashboard {}) {
        links.push(leaf(
            "switch-overview",
            "Overview",
            Some(icons::LAYOUT_DASHBOARD),
            Route::Dashboard {},
        ));
    }
    for department in [
        Department::Marketing,
        Department::Sales,
        Department::Finance,
        Department::Documentation,
    ] {
        if department == current {
            continue;
        }
        let allowed = match department {
            Department::Marketing => access.marketing,
            Department::Sales => access.sales,
            Department::Finance => access.finance,
            Department::Documentation => access.documentation,
        };
        if allowed {
            links.push(leaf(
                match department {
                    Department::Marketing => "switch-marketing",
                    Department::Sales => "switch-sales",
                    Department::Finance => "switch-finance",
                    Department::Documentation => "switch-documentation",
                },
                department.label(),
                Some(match department {
                    Department::Marketing => icons::MEGAPHONE,
                    Department::Sales => icons::TRENDING_UP,
                    Department::Finance => icons::CHART_COLUMN,
                    Department::Documentation => icons::FILE_TEXT,
                }),
                department.dashboard(),
            ));
        }
    }
    links
}

/// Lead management submenu. "My Assigned Leads" is only included in the Sales department shell.
fn lead_management_group(include_my_assigned: bool) -> NavItem {
    let mut children = vec![
        leaf(
            "lead-mgmt-leads",
            "Leads",
            Some(icons::USERS),
            Route::LeadManagementLeads {},
        ),
        leaf(
            "lead-mgmt-recently-encoded",
            "Recently encoded",
            Some(icons::CLOCK),
            Route::LeadManagementRecentlyEncoded {},
        ),
        leaf(
            "lead-mgmt-recently-assigned",
            "Recently assigned",
            Some(icons::USER),
            Route::LeadManagementRecentlyAssigned {},
        ),
        leaf(
            "lead-mgmt-co-assignment-count",
            "CO Assignment Count",
            Some(icons::CHART_COLUMN),
            Route::LeadManagementCoAssignmentCount {},
        ),
        leaf(
            "lead-mgmt-co-engagement-count",
            "CO Engagement Count",
            Some(icons::ACTIVITY),
            Route::LeadManagementCoEngagementCount {},
        ),
        leaf(
            "lead-mgmt-top-50",
            "Top-50 Leads",
            Some(icons::TRENDING_UP),
            Route::LeadManagementTop50 {},
        ),
        leaf(
            "lead-mgmt-my-top-50",
            "My Top-50 Leads",
            Some(icons::BADGE_CHECK),
            Route::LeadManagementMyTop50 {},
        ),
        leaf(
            "lead-mgmt-recent-engagement",
            "Recent Engagement",
            Some(icons::HISTORY),
            Route::LeadManagementRecentEngagement {},
        ),
        leaf(
            "lead-mgmt-my-recent-engagement",
            "My Recent Engagement",
            Some(icons::MESSAGE_SQUARE),
            Route::LeadManagementMyRecentEngagement {},
        ),
        leaf(
            "lead-mgmt-unassigned",
            "Unassigned Leads",
            Some(icons::INBOX),
            Route::LeadManagementUnassigned {},
        ),
    ];
    if include_my_assigned {
        children.push(leaf(
            "lead-mgmt-my-assigned",
            "My Assigned Leads",
            Some(icons::BRIEFCASE),
            Route::LeadManagementMyAssigned {},
        ));
    }
    children.push(leaf(
        "lead-mgmt-reassignment",
        "Lead Reassignment",
        Some(icons::REFRESH_CW),
        Route::LeadManagementReassignment {},
    ));
    group(
        "lead-management",
        "Lead management",
        icons::USERS,
        children,
    )
}

/// Client management submenu, shown to administrators and department managers only.
fn client_management_link() -> NavItem {
    let children = vec![
        leaf(
            "client-mgmt-all",
            "List All Clients",
            Some(icons::USERS),
            Route::ClientManagementAllClients {},
        ),
        leaf(
            "client-mgmt-confirmed",
            "List Confirmed Clients",
            Some(icons::BADGE_CHECK),
            Route::ClientManagementConfirmedClients {},
        ),
        leaf(
            "client-mgmt-assign-docu",
            "Assign to Docu Officer",
            Some(icons::USER),
            Route::ClientManagementAssignDocuOfficer {},
        ),
        leaf(
            "client-mgmt-assignments",
            "List Client Assignments",
            Some(icons::BRIEFCASE),
            Route::ClientManagementAssignments {},
        ),
        leaf(
            "client-mgmt-po",
            "PO Clients",
            Some(icons::FILE_TEXT),
            Route::ClientManagementPoClients {},
        ),
        leaf(
            "client-mgmt-ao",
            "AO Clients",
            Some(icons::FILE_TEXT),
            Route::ClientManagementAoClients {},
        ),
        leaf(
            "client-mgmt-reassignment",
            "Clients Reassignment",
            Some(icons::REFRESH_CW),
            Route::ClientManagementReassignment {},
        ),
    ];
    group(
        "client-management",
        "Client management",
        icons::BRIEFCASE,
        children,
    )
}

/// Sidebar for one department: its own pages, shared tools, and a way out.
fn department_nav(department: Department, access: &Access) -> Vec<NavItem> {
    let mut menu = department_links(department, access);
    // Department sidebars start with Dashboard; Lead management goes directly below it.
    if matches!(department, Department::Marketing | Department::Sales)
        && (access.marketing || access.sales)
    {
        let at = if menu.is_empty() { 0 } else { 1 };
        menu.insert(at, lead_management_group(department == Department::Sales));
    }
    // Client management goes directly below Lead management. Finance and
    // Documentation sidebars have no Lead management, so it follows Dashboard.
    if access.manages_clients() {
        let lead_at = menu.iter().position(|item| item.id == "lead-management");
        let at = match lead_at {
            Some(index) => index + 1,
            None if menu.is_empty() => 0,
            None => 1,
        };
        menu.insert(at, client_management_link());
    }

    menu.extend(workspace_links());
    let switches = department_switches(department, access);
    if !switches.is_empty() {
        menu.push(group(
            "switch",
            "Switch",
            icons::LAYOUT_DASHBOARD,
            switches,
        ));
    }
    menu
}

/// Text for a count badge. Counts above 99 show as "99+".
fn badge_count_label(count: u32) -> String {
    if count > 99 {
        "99+".to_owned()
    } else {
        count.to_string()
    }
}

/// Puts the new-lead count on the Marketing and Sales "Leads" rows. A zero count stays hidden.
fn stamp_new_lead_count(items: &mut [NavItem], count: u32) {
    if count == 0 {
        return;
    }
    for item in items {
        if item.id == "sales-leads" || item.id == "mkt-leads" || item.id == "lead-mgmt-leads" {
            item.count = Some(count);
        }
        stamp_new_lead_count(&mut item.children, count);
    }
}

fn shell_menu(route: &Route, access: &Access) -> Vec<NavItem> {
    match shell_department(route, access) {
        Some(department) => department_nav(department, access),
        None => build_nav(access),
    }
}

/// True when this item, or any of its children, is the page being shown.
fn is_branch_active(item: &NavItem, current: &Route) -> bool {
    item.route.as_ref() == Some(current)
        || item
            .children
            .iter()
            .any(|c: &NavItem| is_branch_active(c, current))
}

/// Sidebar expansion state. Manual choices persist; groups opened because they
/// contain the current page close again when the user leaves that section.
#[derive(Clone, Default, PartialEq)]
struct NavGroupState {
    pinned: Vec<String>,
    automatic: Vec<String>,
    expanded: Vec<String>,
    last_route: Option<Route>,
}

impl NavGroupState {
    fn toggle(&mut self, id: &str) {
        if self.expanded.iter().any(|g| g == id) {
            self.expanded.retain(|g| g != id);
            self.pinned.retain(|g| g != id);
        } else {
            self.expanded.push(id.to_owned());
            if !self.pinned.iter().any(|g| g == id) {
                self.pinned.push(id.to_owned());
            }
        }
    }

    fn sync(&mut self, menu: &[NavItem], current: &Route) {
        // Session refreshes on the same page must not undo the user's toggle.
        if self.last_route.as_ref() == Some(current) {
            return;
        }

        let parents: Vec<Route> = match current {
            Route::SalesLead { .. } => vec![Route::SalesLeads {}, Route::LeadManagementLeads {}],
            Route::MarketingLead { .. } => {
                vec![Route::MarketingLeads {}, Route::LeadManagementLeads {}]
            }
            Route::SalesClient { .. } => vec![Route::SalesClients {}],
            Route::SalesProposal { .. } => vec![Route::SalesProposals {}],
            Route::DocumentationClient { .. } => vec![Route::DocumentationClients {}],
            Route::MarketingEvent { .. } => vec![Route::MarketingEvents {}],
            other => vec![other.clone()],
        };

        let groups: Vec<&NavItem> = menu
            .iter()
            .filter(|group| !group.children.is_empty())
            .collect();

        let mut automatic: Vec<String> = groups
            .iter()
            .filter(|group| is_branch_active(group, current))
            .map(|group| group.id.clone())
            .collect();

        if automatic.is_empty() && parents.as_slice() != std::slice::from_ref(current) {
            // A detail page belongs to the section the user opened it from.
            if let Some(previous) = self.last_route.as_ref() {
                let previous_lead = matches!(
                    current,
                    Route::SalesLead { .. } | Route::MarketingLead { .. }
                ) && self.automatic.iter().any(|id| id == "lead-management");
                for group in &groups {
                    let related = parents
                        .iter()
                        .any(|parent| is_branch_active(group, parent));
                    if (related && (is_branch_active(group, previous) || self.automatic.contains(&group.id)))
                        || (previous_lead && group.id == "lead-management")
                    {
                        automatic.push(group.id.clone());
                    }
                }
            }
            if automatic.is_empty() {
                for parent in &parents {
                    automatic = groups
                        .iter()
                        .filter(|group| is_branch_active(group, parent))
                        .map(|group| group.id.clone())
                        .collect();
                    if !automatic.is_empty() {
                        break;
                    }
                }
            }
        }

        let mut expanded = self.pinned.clone();
        for id in &automatic {
            if !expanded.contains(id) {
                expanded.push(id.clone());
            }
        }
        self.automatic = automatic;
        self.expanded = expanded;
        self.last_route = Some(current.clone());
    }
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
    item: NavItem,
    current: Route,
    open: Signal<NavGroupState>,
    #[props(default = false)] nested: bool,
) -> Element {
    let children = item.children.clone();
    // ---------- group with children ----------
    if !children.is_empty() {
        let is_open = open.read().expanded.iter().any(|g| g == &item.id);
        let branch_active = is_branch_active(&item, &current);
        let id = item.id.clone();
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
                        open.write().toggle(&id);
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
                    for child in children.into_iter() {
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
        let active = route == current
            || matches!(
                (&route, &current),
                (Route::AdminUsers { .. }, Route::AdminRole { .. } | Route::AdminUser { .. })
            );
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
                    if let Some(count) = item.count {
                        span { class: "nav-count", "{badge_count_label(count)}" }
                    }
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
/// An admin account keeps the module rail and navy frame on every page.
/// A department account drops the rail and uses that department's sidebar.
///
/// ```text
/// admin:       [rail] [ navy frame: [sidebar] [ main panel: topbar + page ] ]
/// department:  [ tinted frame: [department sidebar] [ main panel: topbar + page ] ]
/// ```
/// Under 900px the rail is hidden and the sidebar becomes a drawer opened from the topbar.
#[component]
pub fn AuthenticatedLayout() -> Element {
    let route = use_route::<Route>();
    let auth = use_auth();
    let status = auth.status();
    let access = use_access();
    let department = shell_department(&route, &access);
    let mut new_leads = use_signal(|| 0u32);
    let count_refresh = use_signal(|| 0u32);
    let shell_search = use_signal(String::new);
    let mut notes = use_signal(Vec::<crate::live::LiveNote>::new);
    let mut toasts = use_signal(Vec::<crate::live::LiveToast>::new);
    let mut live_generation = use_signal(|| 0u64);
    provide_new_lead_refresh(count_refresh);
    provide_shell_search(shell_search);
    crate::live::provide_live_notes(notes);
    crate::live::provide_toasts(toasts);
    crate::live::install_sound_unlock();
    let chat_live = crate::live::provide_chat_live();
    use_effect(move || {
        let _bump = count_refresh();
        // An expired access token is still stored while the refresh is in flight.
        // Sending it produces console 401s on /api/graphql after a reload or deploy.
        if auth.status() != AuthStatus::SignedIn {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            if let Ok(count) = leads_api::fetch_new_lead_count(&token).await {
                new_leads.set(count);
            }
        });
    });
    use_effect(move || {
        // Wait until the access token has been refreshed. The shell is blank
        // while restoring, but these effects still run and would open
        // /api/events and /api/notifications/ws with the expired token.
        if auth.status() != AuthStatus::SignedIn {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        let next = live_generation.peek().saturating_add(1);
        live_generation.set(next);
        let mine = next;
        let generation = live_generation;
        let refresh = count_refresh;
        let notes = notes;
        let toasts = toasts;
        spawn(async move {
            crate::live::run(token, mine, generation, refresh, notes, toasts, chat_live.tick, chat_live.presence).await;
        });
    });
    use_effect(move || {
        let _tick = (chat_live.tick)();
        if auth.status() != AuthStatus::SignedIn {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            if let Ok(count) = crate::messages_api::fetch_unread(&token).await {
                let mut unread = chat_live.unread;
                unread.set(count);
            }
        });
    });
    let new_leads = new_leads();
    let has_unread = notes().iter().any(|note| !note.read);
    let toast_rows = toasts();
    let mut menu = shell_menu(&route, &access);
    stamp_new_lead_count(&mut menu, new_leads);
    let greeting_sub = if access.allows(&route) {
        shell_greeting_sub(&route)
    } else {
        "This page is outside your account."
    };
    let nav = navigator();
    let mut shell_class = String::from("shell");
    if let Some(department) = department {
        shell_class.push_str(" is-department ");
        shell_class.push_str(department.class_name());
    } else if access.admin {
        // Admin shell: light company-blue layout (design_skill.md).
        shell_class.push_str(" shell--admin");
    }

    let mut drawer_open = use_signal(|| false);
    let mut open_groups = use_signal(|| {
        let mut state = NavGroupState::default();
        if status == AuthStatus::SignedIn && access.allows(&route) {
            state.sync(&menu, &route);
        }
        state
    });
    if drawer_open() {
        shell_class.push_str(" is-drawer-open");
    }

    // On every navigation, and whenever the session changes: close the drawer,
    // leave the shell when nobody is signed in, and expand the active group.
    // A signed-in user on a forbidden route stays on that URL; the page below
    // shows unauthorized access instead of the protected screen.
    let effect_route = route.clone();
    use_effect(use_reactive!(|(effect_route, status)| {
        let route = effect_route;
        drawer_open.set(false);
        if status == AuthStatus::Restoring {
            return;
        }
        if auth.client().is_some() {
            nav.replace(Route::ClientHome {});
            return;
        }
        if status != AuthStatus::SignedIn || auth.session().is_none() {
            // Keep an emailed access-request link, query included, so an admin
            // returns to that request after signing in.
            remember_access_request_redirect(&route);
            nav.replace(Route::AuthUI {});
            return;
        }
        let access = Access::from_session(auth.session().as_ref());
        if !access.allows(&route) {
            return;
        }
        if open_groups.peek().last_route.as_ref() != Some(&route) {
            let menu = shell_menu(&route, &access);
            open_groups.write().sync(&menu, &route);
        }
    }));

    if status != AuthStatus::SignedIn || auth.session().is_none() {
        return rsx! {};
    }

    rsx! {
        div {
            class: "{shell_class}",
            onkeydown: move |evt: KeyboardEvent| {
                if evt.key() == Key::Escape {
                    drawer_open.set(false);
                }
            },
            if !toast_rows.is_empty() {
                div {
                    class: "note-toasts",
                    role: "region",
                    aria_label: "Notifications",
                    for toast in toast_rows {
                        {
                            let id = toast.id.clone();
                            let link = toast.link.clone();
                            let title = toast.title.clone();
                            let body = toast.body.clone();
                            let tone = crate::live::toast_tone(&title);
                            let tone_label = crate::live::toast_tone_label(tone);
                            let has_link = crate::live::note_has_link(&link);
                            let icon = match tone {
                                "success" => icons::CHECK,
                                "error" | "warning" => icons::CIRCLE_ALERT,
                                _ => icons::BELL,
                            };
                            rsx! {
                                div {
                                    key: "{id}",
                                    class: "note-toast note-toast-{tone}",
                                    role: if tone == "error" { "alert" } else { "status" },
                                    aria_live: if tone == "error" { "assertive" } else { "polite" },
                                    span { class: "note-toast-icon", "aria-hidden": "true",
                                        Icon { svg: icon, size: 18 }
                                    }
                                    button {
                                        r#type: "button",
                                        class: "note-toast-open",
                                        onclick: {
                                            let id = id.clone();
                                            let link = link.clone();
                                            move |_| {
                                                toasts.with_mut(|rows| rows.retain(|row| row.id != id));
                                                notes
                                                    .with_mut(|rows| {
                                                        if let Some(note) = rows.iter_mut().find(|note| note.id == id) {
                                                            note.read = true;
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
                                        span { class: "note-toast-kicker", "{tone_label}" }
                                        strong { class: "note-toast-title", "{title}" }
                                        if !body.is_empty() {
                                            span { class: "note-toast-body", "{body}" }
                                        }
                                        if has_link {
                                            span { class: "note-toast-action",
                                                "View details"
                                                Icon { svg: icons::CHEVRON_RIGHT, size: 14 }
                                            }
                                        }
                                    }
                                    button {
                                        r#type: "button",
                                        class: "note-toast-close",
                                        aria_label: "Dismiss notification",
                                        title: "Dismiss",
                                        onclick: {
                                            let id = id.clone();
                                            move |_| {
                                                toasts.with_mut(|rows| rows.retain(|row| row.id != id));
                                            }
                                        },
                                        Icon { svg: icons::X, size: 16 }
                                    }
                                    span { class: "note-toast-progress", "aria-hidden": "true" }
                                }
                            }
                        }
                    }
                }
            }

            // ---------- far-left module rail (admin shell only) ----------
            if department.is_none() {
                nav { class: "shell-rail", "aria-label": "Modules",
                    for module in RAIL
                        .iter()
                        .filter(|module| access.admin || module.route != Some(Route::Calendar {}))
                    {
                        {
                            let leads_page = on_sales_leads(&route);
                            let calendar_page = access.admin && route == Route::Calendar {};
                            let is_calendar = module.route == Some(Route::Calendar {});
                            let active = if is_calendar {
                                calendar_page
                            } else if module.route.is_some() {
                                leads_page
                            } else {
                                module.label == "CRM" && !leads_page && !calendar_page
                            };
                            let class = if active { "rail-btn is-active" } else { "rail-btn" };
                            if is_calendar {
                                rsx! {
                                    Link {
                                        key: "{module.label}",
                                        to: Route::Calendar {},
                                        class: "{class}",
                                        title: "{module.label}",
                                        aria_label: "{module.label}",
                                        aria_current: if active { "page" } else { "false" },
                                        Icon { svg: module.icon, size: 20 }
                                    }
                                }
                            } else if let Some(target) = module.route.clone() {
                                let accessible = if new_leads > 0 {
                                    format!("Leads, {new_leads} new")
                                } else {
                                    module.label.to_owned()
                                };
                                rsx! {
                                    Link {
                                        key: "{module.label}",
                                        to: target,
                                        class: "{class}",
                                        title: "{module.label}",
                                        aria_label: "{accessible}",
                                        aria_current: if active { "page" } else { "false" },
                                        Icon { svg: module.icon, size: 20 }
                                        if new_leads > 0 {
                                            span { class: "rail-count", "{badge_count_label(new_leads)}" }
                                        }
                                    }
                                }
                            } else {
                                rsx! {
                                    button {
                                        key: "{module.label}",
                                        r#type: "button",
                                        class: "{class}",
                                        title: "{module.label}",
                                        aria_label: "{module.label}",
                                        aria_current: if active { "true" } else { "false" },
                                        Icon { svg: module.icon, size: 20 }
                                    }
                                }
                            }
                        }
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
                        button {
                            r#type: "button",
                            class: "round-btn shell-drawer-close",
                            "aria-label": "Close menu",
                            onclick: move |_: MouseEvent| drawer_open.set(false),
                            Icon { svg: icons::X, size: 18 }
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
                            for item in menu.into_iter() {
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

                    Topbar {
                        drawer_open: drawer_open(),
                        has_unread,
                        on_menu: move |_: ()| drawer_open.set(true),
                    }

                    // role "main" keeps the landmark a <main> would give.
                    ScrollArea {
                        axis: ScrollAxis::Both,
                        class: "shell-content",
                        role: "main",
                        p { class: "visually-hidden", "{greeting_sub}" }
                        if access.allows(&route) {
                            Outlet::<Route> {}
                        } else {
                            Unauthorized {}
                        }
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
