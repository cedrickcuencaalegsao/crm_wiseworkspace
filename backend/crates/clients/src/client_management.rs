//! Client management entry points for the API layer.
//!
//! `lib.rs` is the public facade of the clients context. These functions wire
//! the PostgreSQL adapters to the client management use cases, so the `api`
//! crate calls use cases only and never names an infrastructure type.
//! Authorization stays in the application layer.

use sqlx::PgPool;

use crate::application::client_management::{
    list_clients, ClientManagementCaller, ClientManagementError, ClientManagementList,
};
use crate::application::client_management_submenu::{
    assign_documentation_officer, list_assignments, list_clients_in_scope, list_officers,
    list_reassignments, reassign_client, AssignmentListResponse, AssignmentRequest,
    AssignmentSaved, ClientManagementFailure, ClientManagementListResponse, OfficerListResponse,
    ReassignmentListResponse,
};
use crate::domain::client_management_directory::ClientListScope;
use crate::infrastructure::client_management_directory::PgClientManagementDirectory;
use crate::infrastructure::client_management_read_model::PgClientManagementReadModel;

/// GET /api/client-management/clients
pub async fn clients(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementList, ClientManagementError> {
    let reads = PgClientManagementReadModel::new(db);
    list_clients(&reads, caller).await
}

async fn scoped(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
    scope: ClientListScope,
) -> Result<ClientManagementListResponse, ClientManagementFailure> {
    let reads = PgClientManagementReadModel::new(db.clone());
    let directory = PgClientManagementDirectory::new(db);
    list_clients_in_scope(&reads, &directory, caller, scope).await
}

/// List All Clients.
pub async fn all_clients(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementListResponse, ClientManagementFailure> {
    scoped(db, caller, ClientListScope::All).await
}

/// List Confirmed Clients.
pub async fn confirmed_clients(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementListResponse, ClientManagementFailure> {
    scoped(db, caller, ClientListScope::Confirmed).await
}

/// PO Clients (processing officer).
pub async fn po_clients(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementListResponse, ClientManagementFailure> {
    scoped(db, caller, ClientListScope::Processing).await
}

/// AO Clients (admission officer).
pub async fn ao_clients(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementListResponse, ClientManagementFailure> {
    scoped(db, caller, ClientListScope::Admission).await
}

/// List Client Assignments.
pub async fn assignments(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<AssignmentListResponse, ClientManagementFailure> {
    let reads = PgClientManagementReadModel::new(db.clone());
    let directory = PgClientManagementDirectory::new(db);
    list_assignments(&reads, &directory, caller).await
}

/// Clients Reassignment history.
pub async fn reassignment_history(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
) -> Result<ReassignmentListResponse, ClientManagementFailure> {
    let reads = PgClientManagementReadModel::new(db.clone());
    let directory = PgClientManagementDirectory::new(db);
    list_reassignments(&reads, &directory, caller).await
}

/// Officers for the assignment forms.
pub async fn officers(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
    kind: Option<&str>,
) -> Result<OfficerListResponse, ClientManagementFailure> {
    let reads = PgClientManagementReadModel::new(db.clone());
    let directory = PgClientManagementDirectory::new(db);
    list_officers(&reads, &directory, caller, kind).await
}

/// Assign to Docu Officer.
pub async fn assign_docu_officer(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
    request: AssignmentRequest,
) -> Result<AssignmentSaved, ClientManagementFailure> {
    let reads = PgClientManagementReadModel::new(db.clone());
    let store = PgClientManagementDirectory::new(db);
    assign_documentation_officer(&reads, &store, caller, request).await
}

/// Clients Reassignment.
pub async fn reassign(
    db: PgPool,
    caller: Option<ClientManagementCaller>,
    request: AssignmentRequest,
) -> Result<AssignmentSaved, ClientManagementFailure> {
    let reads = PgClientManagementReadModel::new(db.clone());
    let store = PgClientManagementDirectory::new(db);
    reassign_client(&reads, &store, caller, request).await
}
