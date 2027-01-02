//! Client management submenu use cases: confirmed, PO and AO client lists,
//! assignments, reassignment history, officer choices, assign to documentation
//! officer, and reassignment.
//!
//! Every use case checks that the caller is an administrator or a department
//! manager, the same rule as the client list.

use serde::{Deserialize, Serialize};

use crate::domain::client_management_assignment_rules::{
    any_kind, check_different_officer, clean_reason, documentation_kind, is_uuid, AssignmentKind,
    AssignmentRuleError, CASE_OFFICER_ROLE, DOCUMENTATION_OFFICER_ROLE,
};
use crate::domain::client_management_directory::{
    AssignmentWrite, AssignmentWriteOutcome, ClientListScope, ClientManagementAssignmentStore,
    ClientManagementDirectory, ClientManagementEntry,
};
use crate::domain::client_management_repository::ClientManagementReadModel;
use crate::domain::client_management_rules::{caller_may_manage_clients, CallerRoles};

use super::client_management::ClientManagementCaller;

/// Why a Client management request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientManagementFailure {
    /// No valid access token.
    Unauthorized,
    /// Signed in, but not an administrator or manager.
    Forbidden,
    /// The request is malformed or breaks an assignment rule.
    Invalid(String),
    /// The client does not exist.
    NotFound(String),
    /// The request conflicts with the current assignment.
    Conflict(String),
    /// A read or write failed.
    Unexpected,
}

async fn authorize<R: ClientManagementReadModel>(
    reads: &R,
    caller: Option<ClientManagementCaller>,
) -> Result<ClientManagementCaller, ClientManagementFailure> {
    let Some(caller) = caller else {
        return Err(ClientManagementFailure::Unauthorized);
    };
    let assigned_roles = reads
        .active_staff_roles(&caller.staff_id)
        .await
        .map_err(|error| {
            tracing::error!(?error, "client management role lookup failed");
            ClientManagementFailure::Unexpected
        })?;
    let roles = CallerRoles {
        admin_audience: caller.audience.eq_ignore_ascii_case("admin"),
        token_role: caller.role.clone(),
        assigned_roles,
    };
    if !caller_may_manage_clients(&roles) {
        return Err(ClientManagementFailure::Forbidden);
    }
    Ok(caller)
}

fn unexpected(
    context: &str,
) -> impl FnOnce(
    crate::domain::client_management_repository::ClientManagementStoreError,
) -> ClientManagementFailure
       + '_ {
    move |error| {
        tracing::error!(?error, context, "client management request failed");
        ClientManagementFailure::Unexpected
    }
}

/// One client row of a Client management submenu list.
#[derive(Clone, Debug, Serialize)]
pub struct ClientManagementListRow {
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
    pub confirmed_proposal: String,
    pub confirmed_at: String,
    pub admission_officer_id: Option<String>,
    pub admission_officer: String,
    pub processing_officer_id: Option<String>,
    pub processing_officer: String,
}

impl From<ClientManagementEntry> for ClientManagementListRow {
    fn from(entry: ClientManagementEntry) -> Self {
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
            confirmed_proposal: entry.confirmed_proposal,
            confirmed_at: entry.confirmed_at,
            admission_officer_id: entry.admission_officer_id,
            admission_officer: entry.admission_officer,
            processing_officer_id: entry.processing_officer_id,
            processing_officer: entry.processing_officer,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ClientManagementListResponse {
    pub rows: Vec<ClientManagementListRow>,
}

/// List All Clients, List Confirmed Clients, PO Clients, AO Clients.
pub async fn list_clients_in_scope<R, D>(
    reads: &R,
    directory: &D,
    caller: Option<ClientManagementCaller>,
    scope: ClientListScope,
) -> Result<ClientManagementListResponse, ClientManagementFailure>
where
    R: ClientManagementReadModel,
    D: ClientManagementDirectory,
{
    authorize(reads, caller).await?;
    let entries = directory
        .list_clients_in_scope(scope)
        .await
        .map_err(unexpected("client management scoped list"))?;
    Ok(ClientManagementListResponse {
        rows: entries
            .into_iter()
            .map(ClientManagementListRow::from)
            .collect(),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct AssignmentRow {
    pub id: String,
    pub client_id: String,
    #[serde(rename = "ref")]
    pub client_no: String,
    pub client_name: String,
    pub branch: String,
    pub assignment_role: String,
    pub assignment_label: String,
    pub officer_id: String,
    pub officer: String,
    pub department: String,
    pub assigned_by: String,
    pub assigned_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AssignmentListResponse {
    pub rows: Vec<AssignmentRow>,
}

fn kind_label(code: &str) -> String {
    AssignmentKind::parse(code)
        .map(|kind| kind.label().to_owned())
        .unwrap_or_else(|| code.to_owned())
}

/// List Client Assignments: every active assignment.
pub async fn list_assignments<R, D>(
    reads: &R,
    directory: &D,
    caller: Option<ClientManagementCaller>,
) -> Result<AssignmentListResponse, ClientManagementFailure>
where
    R: ClientManagementReadModel,
    D: ClientManagementDirectory,
{
    authorize(reads, caller).await?;
    let entries = directory
        .list_active_assignments()
        .await
        .map_err(unexpected("client management assignments"))?;
    Ok(AssignmentListResponse {
        rows: entries
            .into_iter()
            .map(|entry| AssignmentRow {
                id: entry.id,
                client_id: entry.client_id,
                client_no: entry.client_no,
                client_name: entry.client_name,
                branch: entry.branch,
                assignment_label: kind_label(&entry.assignment_role),
                assignment_role: entry.assignment_role,
                officer_id: entry.officer_id,
                officer: entry.officer,
                department: entry.department,
                assigned_by: entry.assigned_by,
                assigned_at: entry.assigned_at,
            })
            .collect(),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct ReassignmentRow {
    pub id: String,
    pub client_id: String,
    #[serde(rename = "ref")]
    pub client_no: String,
    pub client_name: String,
    pub assignment_role: String,
    pub assignment_label: String,
    pub from_officer: String,
    pub to_officer: String,
    pub assigned_by: String,
    pub reason: String,
    pub reassigned_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReassignmentListResponse {
    pub rows: Vec<ReassignmentRow>,
}

/// Clients Reassignment: history of clients moved from one officer to another.
pub async fn list_reassignments<R, D>(
    reads: &R,
    directory: &D,
    caller: Option<ClientManagementCaller>,
) -> Result<ReassignmentListResponse, ClientManagementFailure>
where
    R: ClientManagementReadModel,
    D: ClientManagementDirectory,
{
    authorize(reads, caller).await?;
    let entries = directory
        .list_reassignments()
        .await
        .map_err(unexpected("client management reassignments"))?;
    Ok(ReassignmentListResponse {
        rows: entries
            .into_iter()
            .map(|entry| ReassignmentRow {
                id: entry.id,
                client_id: entry.client_id,
                client_no: entry.client_no,
                client_name: entry.client_name,
                assignment_label: kind_label(&entry.assignment_role),
                assignment_role: entry.assignment_role,
                from_officer: entry.from_officer,
                to_officer: entry.to_officer,
                assigned_by: entry.assigned_by,
                reason: entry.reason,
                reassigned_at: entry.reassigned_at,
            })
            .collect(),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct OfficerRow {
    pub id: String,
    pub name: String,
    pub email: String,
    pub branch: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct OfficerListResponse {
    pub rows: Vec<OfficerRow>,
}

/// Officers for the assignment forms. `kind` is `documentation` (default) or `case_officer`.
pub async fn list_officers<R, D>(
    reads: &R,
    directory: &D,
    caller: Option<ClientManagementCaller>,
    kind: Option<&str>,
) -> Result<OfficerListResponse, ClientManagementFailure>
where
    R: ClientManagementReadModel,
    D: ClientManagementDirectory,
{
    authorize(reads, caller).await?;
    let role = match kind.map(str::trim).unwrap_or("documentation") {
        "" | "documentation" | "admission" | "processing" => DOCUMENTATION_OFFICER_ROLE,
        "case_officer" => CASE_OFFICER_ROLE,
        _ => {
            return Err(ClientManagementFailure::Invalid(
                "Choose documentation or case_officer officers.".to_owned(),
            ))
        }
    };
    let entries = directory
        .list_officers(role)
        .await
        .map_err(unexpected("client management officers"))?;
    Ok(OfficerListResponse {
        rows: entries
            .into_iter()
            .map(|entry| OfficerRow {
                id: entry.id,
                name: entry.name,
                email: entry.email,
                branch: entry.branch,
            })
            .collect(),
    })
}

/// Body of Assign to Docu Officer and Clients Reassignment.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct AssignmentRequest {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub officer_id: String,
    /// `admission` or `processing` for documentation assignment; also `case_officer` for reassignment.
    #[serde(default)]
    pub assignment_role: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AssignmentSaved {
    pub ok: bool,
    pub message: String,
}

fn rule_message(error: AssignmentRuleError) -> ClientManagementFailure {
    let message = match error {
        AssignmentRuleError::UnknownKind => {
            "Choose the assignment type: admission, processing, or case officer."
        }
        AssignmentRuleError::NotDocumentationKind => {
            "Assign to Docu Officer uses the admission (AO) or processing (PO) assignment."
        }
        AssignmentRuleError::SameOfficer => "Choose a different officer.",
        AssignmentRuleError::ReasonTooLong => "The reason must be 500 characters or fewer.",
    };
    ClientManagementFailure::Invalid(message.to_owned())
}

fn check_ids(request: &AssignmentRequest) -> Result<(), ClientManagementFailure> {
    if !is_uuid(&request.client_id) {
        return Err(ClientManagementFailure::Invalid(
            "Choose a client.".to_owned(),
        ));
    }
    if !is_uuid(&request.officer_id) {
        return Err(ClientManagementFailure::Invalid(
            "Choose an officer.".to_owned(),
        ));
    }
    Ok(())
}

fn outcome(
    outcome: AssignmentWriteOutcome,
    kind: AssignmentKind,
    saved_message: String,
) -> Result<AssignmentSaved, ClientManagementFailure> {
    match outcome {
        AssignmentWriteOutcome::Saved => Ok(AssignmentSaved {
            ok: true,
            message: saved_message,
        }),
        AssignmentWriteOutcome::ClientNotFound => Err(ClientManagementFailure::NotFound(
            "That client was not found.".to_owned(),
        )),
        AssignmentWriteOutcome::OfficerNotEligible => Err(ClientManagementFailure::Invalid(
            if kind.is_documentation() {
                "Choose an active documentation officer.".to_owned()
            } else {
                "Choose an active case officer.".to_owned()
            },
        )),
        AssignmentWriteOutcome::AlreadyAssigned => Err(ClientManagementFailure::Conflict(format!(
            "This client already has a {}. Use Clients Reassignment to move it.",
            kind.label().to_lowercase()
        ))),
        AssignmentWriteOutcome::NotAssigned => Err(ClientManagementFailure::Conflict(format!(
            "This client has no {} yet, so there is nothing to reassign.",
            kind.label().to_lowercase()
        ))),
        AssignmentWriteOutcome::SameOfficer => Err(ClientManagementFailure::Invalid(
            "Choose a different officer.".to_owned(),
        )),
    }
}

/// Assign to Docu Officer: give a client an admission (AO) or processing (PO) officer.
pub async fn assign_documentation_officer<R, S>(
    reads: &R,
    store: &S,
    caller: Option<ClientManagementCaller>,
    request: AssignmentRequest,
) -> Result<AssignmentSaved, ClientManagementFailure>
where
    R: ClientManagementReadModel,
    S: ClientManagementAssignmentStore,
{
    let caller = authorize(reads, caller).await?;
    check_ids(&request)?;
    let kind = documentation_kind(&request.assignment_role).map_err(rule_message)?;
    let write = AssignmentWrite {
        client_id: request.client_id.trim().to_owned(),
        officer_id: request.officer_id.trim().to_owned(),
        assignment_role: kind.code().to_owned(),
        officer_role: kind.officer_role().to_owned(),
        assigned_by: caller.staff_id,
        reason: None,
    };
    let result = store
        .assign(&write)
        .await
        .map_err(unexpected("client management assign"))?;
    outcome(result, kind, format!("{} assigned.", kind.label()))
}

/// Clients Reassignment: move a client's assignment to a different officer.
pub async fn reassign_client<R, S>(
    reads: &R,
    store: &S,
    caller: Option<ClientManagementCaller>,
    request: AssignmentRequest,
) -> Result<AssignmentSaved, ClientManagementFailure>
where
    R: ClientManagementReadModel,
    S: ClientManagementAssignmentStore,
{
    let caller = authorize(reads, caller).await?;
    check_ids(&request)?;
    let kind = any_kind(&request.assignment_role).map_err(rule_message)?;
    let reason = clean_reason(request.reason.as_deref()).map_err(rule_message)?;
    check_different_officer(None, &request.officer_id).map_err(rule_message)?;
    let write = AssignmentWrite {
        client_id: request.client_id.trim().to_owned(),
        officer_id: request.officer_id.trim().to_owned(),
        assignment_role: kind.code().to_owned(),
        officer_role: kind.officer_role().to_owned(),
        assigned_by: caller.staff_id,
        reason,
    };
    let result = store
        .reassign(&write)
        .await
        .map_err(unexpected("client management reassign"))?;
    outcome(result, kind, format!("{} reassigned.", kind.label()))
}
