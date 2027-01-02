//! Ports for the Client management submenu: confirmed, PO and AO client lists,
//! assignments, reassignment history, officer choices, and assignment writes.
//!
//! The infrastructure layer implements them with PostgreSQL.

use std::future::Future;

use super::client_management_repository::ClientManagementStoreError;

/// Which clients a list returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientListScope {
    /// Every client.
    All,
    /// Clients with at least one confirmed (accepted) proposal.
    Confirmed,
    /// Clients with an active processing assignment (Processing Officer, PO).
    Processing,
    /// Clients with an active admission assignment (Admission Officer, AO).
    Admission,
}

/// One client row, with the extra columns the submenu lists show.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientManagementEntry {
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
    /// Number of the latest confirmed proposal, when the client has one.
    pub confirmed_proposal: String,
    /// Date the latest proposal was confirmed (accepted), Manila time.
    pub confirmed_at: String,
    pub admission_officer_id: Option<String>,
    pub admission_officer: String,
    pub processing_officer_id: Option<String>,
    pub processing_officer: String,
}

/// One active client assignment.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentEntry {
    pub id: String,
    pub client_id: String,
    pub client_no: String,
    pub client_name: String,
    pub branch: String,
    /// `case_officer`, `admission` or `processing`.
    pub assignment_role: String,
    pub officer_id: String,
    pub officer: String,
    pub department: String,
    pub assigned_by: String,
    pub assigned_at: String,
}

/// One finished assignment that was followed by another officer (a reassignment).
#[derive(Clone, Debug, PartialEq)]
pub struct ReassignmentEntry {
    pub id: String,
    pub client_id: String,
    pub client_no: String,
    pub client_name: String,
    pub assignment_role: String,
    pub from_officer: String,
    pub to_officer: String,
    pub assigned_by: String,
    pub reason: String,
    pub reassigned_at: String,
}

/// An officer who can receive a client.
#[derive(Clone, Debug, PartialEq)]
pub struct OfficerEntry {
    pub id: String,
    pub name: String,
    pub email: String,
    pub branch: String,
}

/// A write to `client_assignments`.
#[derive(Clone, Debug)]
pub struct AssignmentWrite {
    pub client_id: String,
    pub officer_id: String,
    /// `case_officer`, `admission` or `processing`.
    pub assignment_role: String,
    /// Staff role code the officer must hold.
    pub officer_role: String,
    pub assigned_by: String,
    pub reason: Option<String>,
}

/// Result of an assignment write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssignmentWriteOutcome {
    Saved,
    ClientNotFound,
    /// The officer is not active or does not hold the required role.
    OfficerNotEligible,
    /// Assign: the client already has an active assignment of this kind.
    AlreadyAssigned,
    /// Reassign: the client has no active assignment of this kind.
    NotAssigned,
    /// Reassign: the chosen officer already holds this assignment.
    SameOfficer,
}

/// Reads for the Client management submenu.
pub trait ClientManagementDirectory: Send + Sync {
    fn list_clients_in_scope(
        &self,
        scope: ClientListScope,
    ) -> impl Future<Output = Result<Vec<ClientManagementEntry>, ClientManagementStoreError>> + Send;

    fn list_active_assignments(
        &self,
    ) -> impl Future<Output = Result<Vec<AssignmentEntry>, ClientManagementStoreError>> + Send;

    fn list_reassignments(
        &self,
    ) -> impl Future<Output = Result<Vec<ReassignmentEntry>, ClientManagementStoreError>> + Send;

    /// Active staff holding `role_code`.
    fn list_officers(
        &self,
        role_code: &str,
    ) -> impl Future<Output = Result<Vec<OfficerEntry>, ClientManagementStoreError>> + Send;
}

/// Writes for the Client management submenu. Each write is one transaction.
pub trait ClientManagementAssignmentStore: Send + Sync {
    /// Create an assignment of this kind. Fails when one is already active.
    fn assign(
        &self,
        write: &AssignmentWrite,
    ) -> impl Future<Output = Result<AssignmentWriteOutcome, ClientManagementStoreError>> + Send;

    /// End the active assignment of this kind and give it to another officer.
    fn reassign(
        &self,
        write: &AssignmentWrite,
    ) -> impl Future<Output = Result<AssignmentWriteOutcome, ClientManagementStoreError>> + Send;
}
