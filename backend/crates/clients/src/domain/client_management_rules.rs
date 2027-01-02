//! Client management rules: who may open the client list.
//!
//! Administrators and department managers (marketing, sales, accounting,
//! documentation, or any other role whose code ends in `_manager`) may open it.
//! Officers and other staff may not.
//!
//! Pure domain rules: no database, HTTP, or serialization.

/// The caller's roles, as the identity context knows them.
#[derive(Clone, Debug, Default)]
pub struct CallerRoles {
    /// Token audience is `admin`.
    pub admin_audience: bool,
    /// Role carried by the access token (the primary assignment).
    pub token_role: String,
    /// Role codes of every assignment of the staff account, read from storage.
    pub assigned_roles: Vec<String>,
}

/// True for the administrator role.
pub fn is_admin_role(role: &str) -> bool {
    role.trim().eq_ignore_ascii_case("admin")
}

/// True for a department manager role.
pub fn is_manager_role(role: &str) -> bool {
    let role = role.trim().to_ascii_lowercase();
    role.ends_with("_manager") || role == "manager"
}

/// True when any of the staff member's roles is admin or a manager role.
pub fn may_manage_clients<'a>(roles: impl IntoIterator<Item = &'a str>) -> bool {
    roles
        .into_iter()
        .any(|role| is_admin_role(role) || is_manager_role(role))
}

/// Access policy for client management. A manager role counts even when it is
/// not the primary assignment.
pub fn caller_may_manage_clients(caller: &CallerRoles) -> bool {
    caller.admin_audience
        || may_manage_clients(caller.assigned_roles.iter().map(String::as_str))
        || may_manage_clients([caller.token_role.as_str()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admins_and_managers_may_open_client_management() {
        assert!(may_manage_clients(["admin"]));
        assert!(may_manage_clients(["marketing_manager"]));
        assert!(may_manage_clients(["sales_manager"]));
        assert!(may_manage_clients(["accounting_manager"]));
        assert!(may_manage_clients(["documentation_manager"]));
        assert!(may_manage_clients(["case_officer", "sales_manager"]));
    }

    #[test]
    fn officers_and_other_staff_may_not() {
        assert!(!may_manage_clients(["case_officer"]));
        assert!(!may_manage_clients(["marketing_officer"]));
        assert!(!may_manage_clients(["accountant"]));
        assert!(!may_manage_clients(["documentation_officer"]));
        assert!(!may_manage_clients([]));
    }

    #[test]
    fn policy_checks_audience_assignments_and_token_role() {
        let admin = CallerRoles {
            admin_audience: true,
            ..Default::default()
        };
        assert!(caller_may_manage_clients(&admin));

        let secondary_manager = CallerRoles {
            token_role: "case_officer".into(),
            assigned_roles: vec!["case_officer".into(), "documentation_manager".into()],
            ..Default::default()
        };
        assert!(caller_may_manage_clients(&secondary_manager));

        let officer = CallerRoles {
            token_role: "case_officer".into(),
            assigned_roles: vec!["case_officer".into()],
            ..Default::default()
        };
        assert!(!caller_may_manage_clients(&officer));
    }
}
