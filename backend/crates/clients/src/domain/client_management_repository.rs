//! Ports for client management. The infrastructure layer implements them.

use std::future::Future;

/// A failure while reading client management data.
#[derive(Debug)]
pub struct ClientManagementStoreError;

/// One client in the client management list.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientListEntry {
    pub id: String,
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

/// Reads the roles of a staff account and the client list.
pub trait ClientManagementReadModel: Send + Sync {
    /// Role codes of every assignment of the staff account, when the account is active.
    fn active_staff_roles(
        &self,
        staff_id: &str,
    ) -> impl Future<Output = Result<Vec<String>, ClientManagementStoreError>> + Send;

    /// Every client, newest first.
    fn list_clients(
        &self,
    ) -> impl Future<Output = Result<Vec<ClientListEntry>, ClientManagementStoreError>> + Send;
}
