use crate::hooks::use_auth::use_auth;
use crate::routes::Route;

/// Where a signed-in account starts. Overview is the admin company dashboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Home {
    Overview,
    Marketing,
    Sales,
    Finance,
    Documentation,
}

/// Departments a staff account can open. Admin is a role, not a department.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Access {
    pub marketing: bool,
    pub sales: bool,
    pub finance: bool,
    pub documentation: bool,
    pub admin: bool,
    /// Reassign, proposal approval, and team rankings.
    pub sales_manager: bool,
    /// Marketing manager. With admin and sales manager, may edit a converted lead.
    pub marketing_manager: bool,
    /// Administrator or any department manager role. Opens Client management.
    pub manager: bool,
    pub signed_in: bool,
    home: Home,
}

impl Access {
    pub fn from_session(session: Option<&crate::hooks::use_auth::Session>) -> Self {
        let Some(session) = session else {
            return Self {
                marketing: false,
                sales: false,
                finance: false,
                documentation: false,
                admin: false,
                sales_manager: false,
                marketing_manager: false,
                manager: false,
                signed_in: false,
                home: Home::Overview,
            };
        };
        let roles: Vec<&str> = session
            .staff
            .assignments
            .iter()
            .map(|a| a.role.as_str())
            .collect();
        if session.staff.audience == "admin" || roles.iter().any(|r| *r == "admin") {
            return Self {
                marketing: true,
                sales: true,
                finance: true,
                documentation: true,
                admin: true,
                sales_manager: true,
                marketing_manager: true,
                manager: true,
                signed_in: true,
                home: Home::Overview,
            };
        }
        let mut access = Self {
            marketing: false,
            sales: false,
            finance: false,
            documentation: false,
            admin: false,
            sales_manager: false,
            marketing_manager: false,
            manager: roles.iter().any(|r| is_manager_role(r)),
            signed_in: true,
            home: home_for(session),
        };
        for role in roles {
            match role {
                "marketing_officer" => access.marketing = true,
                "marketing_manager" => {
                    access.marketing = true;
                    access.marketing_manager = true;
                }
                "sales_manager" => {
                    access.sales = true;
                    access.sales_manager = true;
                }
                "case_officer" => access.sales = true,
                "accountant" | "accounting_manager" => access.finance = true,
                "documentation_officer" | "documentation_manager" => access.documentation = true,
                _ => {}
            }
        }
        access
    }

    /// Administrator or a department manager. Client management is for these accounts.
    pub fn manages_clients(self) -> bool {
        self.admin || self.manager
    }

    /// Admin, sales manager, or marketing manager.
    pub fn manages_leads(self) -> bool {
        self.admin || self.sales_manager || self.marketing_manager
    }

    /// Company overview for an admin account. A department assignment opens
    /// that department instead. The primary assignment wins when a person
    /// belongs to more than one.
    pub fn home(&self) -> Route {
        match self.home {
            Home::Overview => Route::Dashboard {},
            Home::Marketing => Route::MarketingDashboard {},
            Home::Sales => Route::SalesDashboard {},
            Home::Finance => Route::FinanceDashboard {},
            Home::Documentation => Route::DocumentationDashboard {},
        }
    }

    pub fn allows(&self, route: &Route) -> bool {
        if !self.signed_in {
            return false;
        }
        match route {
            Route::Dashboard {} => self.admin || self.home == Home::Overview,
            Route::Notifications {}
            | Route::Tasks {}
            | Route::Calendar {}
            | Route::Chats { .. }
            | Route::Security {} => true,
            Route::LeadManagementLeads {}
            | Route::LeadManagementRecentlyEncoded {}
            | Route::LeadManagementRecentlyAssigned {}
            | Route::LeadManagementCoAssignmentCount {}
            | Route::LeadManagementCoEngagementCount {}
            | Route::LeadManagementTop50 {}
            | Route::LeadManagementMyTop50 {}
            | Route::LeadManagementRecentEngagement {}
            | Route::LeadManagementMyRecentEngagement {}
            | Route::LeadManagementUnassigned {}
            | Route::LeadManagementReassignment {} => self.marketing || self.sales,
            Route::LeadManagementMyAssigned {} => self.sales,
            Route::ClientManagement {}
            | Route::ClientManagementAllClients {}
            | Route::ClientManagementConfirmedClients {}
            | Route::ClientManagementAssignDocuOfficer {}
            | Route::ClientManagementAssignments {}
            | Route::ClientManagementPoClients {}
            | Route::ClientManagementAoClients {}
            | Route::ClientManagementReassignment {} => self.manages_clients(),
            Route::MarketingDashboard {}
            | Route::MarketingLeads {}
            | Route::MarketingLead { .. }
            | Route::MarketingEvents {}
            | Route::MarketingEvent { .. }
            | Route::MarketingFsw {}
            | Route::MarketingForms {}
            | Route::MarketingWalkIn {} => self.marketing,
            Route::SalesDashboard {}
            | Route::SalesLeads {}
            | Route::SalesLead { .. }
            | Route::SalesPipeline {}
            | Route::SalesClients {}
            | Route::SalesClient { .. }
            | Route::SalesAppointments {}
            | Route::SalesFollowUps {}
            | Route::SalesLookups {} => self.sales,
            Route::SalesProposals {} | Route::SalesProposal { .. } => self.sales || self.marketing_manager,
            Route::SalesApprovals {} => (self.sales && self.sales_manager) || self.marketing_manager,
            Route::SalesRankings {} => self.sales && self.sales_manager,
            Route::FinanceDashboard {}
            | Route::FinanceClients {}
            | Route::FinancePayments {}
            | Route::FinanceContracts {}
            | Route::FinanceInvoices {}
            | Route::FinanceRenewals {}
            | Route::FinanceReports {} => self.finance,
            Route::DocumentationDashboard {}
            | Route::DocumentationClients {}
            | Route::DocumentationClient { .. }
            | Route::DocumentationDocuments {}
            | Route::DocumentationStages {}
            | Route::DocumentationReminders {} => self.documentation,
            Route::SystemDashboard {}
            | Route::AdminHome {}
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
            | Route::AdminClients {} => self.admin,
            _ => true,
        }
    }
}

/// A department manager role, such as `sales_manager` or `documentation_manager`.
fn is_manager_role(role: &str) -> bool {
    let role = role.trim().to_ascii_lowercase();
    role.ends_with("_manager") || role == "manager"
}

/// Primary assignment first, then the rest in the order they were stored.
fn home_for(session: &crate::hooks::use_auth::Session) -> Home {
    let mut ordered: Vec<_> = session.staff.assignments.iter().collect();
    ordered.sort_by_key(|assignment| !assignment.is_primary);
    for assignment in ordered {
        match assignment.role.as_str() {
            "marketing_officer" | "marketing_manager" => return Home::Marketing,
            "sales_manager" | "case_officer" => return Home::Sales,
            "accountant" | "accounting_manager" => return Home::Finance,
            "documentation_officer" | "documentation_manager" => return Home::Documentation,
            _ => {}
        }
    }
    Home::Overview
}

pub fn use_access() -> Access {
    let auth = use_auth();
    Access::from_session(auth.session().as_ref())
}
