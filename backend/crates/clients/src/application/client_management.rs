//! Client management use case: list clients for administrators and department managers.
//!
//! Authorization lives here, as the DDD guide asks. The API layer only verifies
//! the access token and maps the result and errors to HTTP.

use serde::Serialize;

use crate::domain::client_management_repository::{ClientListEntry, ClientManagementReadModel};
use crate::domain::client_management_rules::{caller_may_manage_clients, CallerRoles};

/// The signed-in staff member, taken from a verified access token.
#[derive(Clone, Debug)]
pub struct ClientManagementCaller {
    pub staff_id: String,
    pub audience: String,
    pub role: String,
}

/// Why the client list could not be returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientManagementError {
    /// No valid access token.
    Unauthorized,
    /// Signed in, but not an administrator or manager.
    Forbidden,
    /// A read failed.
    Unexpected,
}

/// One row of the client management list. Field names are the API contract.
#[derive(Clone, Debug, Serialize)]
pub struct ClientManagementRow {
    pub id: String,
    #[serde(rename = "ref")]
    pub client_no: String,
    pub name: String,
    pub email: String,
    pub status: String,
    pub branch_id: String,
    pub branch: String,
    pub country_id: Option<String>,
    pub country: String,
    pub owner_id: Option<String>,
    pub owner: String,
    pub stage: String,
    pub created: String,
}

impl From<ClientListEntry> for ClientManagementRow {
    fn from(entry: ClientListEntry) -> Self {
        Self {
            id: entry.id,
            client_no: entry.client_no,
            name: entry.name,
            email: entry.email,
            status: entry.status,
            branch_id: entry.branch_id,
            branch: entry.branch,
            country_id: entry.country_id,
            country: entry.country,
            owner_id: entry.owner_id,
            owner: entry.owner,
            stage: entry.stage,
            created: entry.created,
        }
    }
}

/// Response of the client management list.
#[derive(Clone, Debug, Serialize)]
pub struct ClientManagementList {
    pub rows: Vec<ClientManagementRow>,
}

/// GET /api/client-management/clients
///
/// `caller` is `None` when the request has no valid access token.
pub async fn list_clients<R: ClientManagementReadModel>(
    reads: &R,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementList, ClientManagementError> {
    let Some(caller) = caller else {
        return Err(ClientManagementError::Unauthorized);
    };
    let assigned_roles = reads
        .active_staff_roles(&caller.staff_id)
        .await
        .map_err(|error| {
            tracing::error!(?error, "client management role lookup failed");
            ClientManagementError::Unexpected
        })?;
    let roles = CallerRoles {
        admin_audience: caller.audience.eq_ignore_ascii_case("admin"),
        token_role: caller.role,
        assigned_roles,
    };
    if !caller_may_manage_clients(&roles) {
        return Err(ClientManagementError::Forbidden);
    }
    let entries = reads.list_clients().await.map_err(|error| {
        tracing::error!(?error, "client management list failed");
        ClientManagementError::Unexpected
    })?;
    Ok(ClientManagementList {
        rows: entries.into_iter().map(ClientManagementRow::from).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::client_management_repository::ClientManagementStoreError;

    struct FakeReads {
        roles: Vec<String>,
    }

    impl ClientManagementReadModel for FakeReads {
        async fn active_staff_roles(
            &self,
            _staff_id: &str,
        ) -> Result<Vec<String>, ClientManagementStoreError> {
            Ok(self.roles.clone())
        }

        async fn list_clients(&self) -> Result<Vec<ClientListEntry>, ClientManagementStoreError> {
            Ok(vec![ClientListEntry {
                id: "c1".into(),
                client_no: "CL-1".into(),
                name: "Ana Reyes".into(),
                email: String::new(),
                status: "active".into(),
                branch_id: "b1".into(),
                branch: "Cebu".into(),
                country_id: None,
                country: String::new(),
                owner_id: None,
                owner: "Unassigned".into(),
                stage: String::new(),
                created: "2026-12-31".into(),
            }])
        }
    }

    fn caller(role: &str) -> Option<ClientManagementCaller> {
        Some(ClientManagementCaller {
            staff_id: "s1".into(),
            audience: "staff".into(),
            role: role.into(),
        })
    }

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn missing_token_is_unauthorized() {
        let reads = FakeReads { roles: vec![] };
        assert_eq!(
            block_on(list_clients(&reads, None)).unwrap_err(),
            ClientManagementError::Unauthorized
        );
    }

    #[test]
    fn officer_is_forbidden() {
        let reads = FakeReads {
            roles: vec!["case_officer".into()],
        };
        assert_eq!(
            block_on(list_clients(&reads, caller("case_officer"))).unwrap_err(),
            ClientManagementError::Forbidden
        );
    }

    #[test]
    fn manager_gets_rows_with_contract_field_names() {
        let reads = FakeReads {
            roles: vec!["accounting_manager".into()],
        };
        let list = block_on(list_clients(&reads, caller("accountant"))).unwrap();
        let json = serde_json::to_value(&list).unwrap();
        assert_eq!(json["rows"][0]["ref"], "CL-1");
        assert_eq!(json["rows"][0]["owner"], "Unassigned");
    }
}
