use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct ProposalItem {
    pub name: String,
    pub amount: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProposalVersion {
    pub version: u32,
    pub note: String,
    pub at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct ProposalComment {
    pub id: String,
    pub author: String,
    pub body: String,
    pub at: String,
    /// True when the client asked for a revision with this comment.
    #[serde(default)]
    pub is_revision_request: bool,
    /// Proposal section the client asked to revise (title, service, pricing, summary, items, milestones).
    #[serde(default)]
    pub section: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct ProposalRecord {
    pub id: String,
    pub proposal_no: String,
    pub client_id: String,
    pub client_name: String,
    pub title: String,
    pub template: String,
    pub status: String,
    pub currency: String,
    pub price: i64,
    pub discount_pct: u32,
    pub items: Vec<ProposalItem>,
    pub versions: Vec<ProposalVersion>,
    pub comments: Vec<ProposalComment>,
    pub signature: String,
    pub approvals_needed: u8,
    pub approvals_done: u8,
    pub confirmed: bool,
    /// Set only on the approval response: "queued", "skipped_no_email", or none.
    #[serde(default)]
    pub approval_email_status: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct ClientOption {
    pub id: String,
    pub client_no: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct ApiFailure {
    pub status: u16,
    pub message: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: String,
}

pub async fn list_proposals(token: &str) -> Result<Vec<ProposalRecord>, ApiFailure> {
    read_json(reqwest::Method::GET, token, "/api/proposals", None).await
}

pub async fn get_proposal(token: &str, id: &str) -> Result<ProposalRecord, ApiFailure> {
    read_json(
        reqwest::Method::GET,
        token,
        &format!("/api/proposals/{id}"),
        None,
    )
    .await
}

pub async fn create_proposal(
    token: &str,
    body: serde_json::Value,
) -> Result<ProposalRecord, ApiFailure> {
    read_json(reqwest::Method::POST, token, "/api/proposals", Some(body)).await
}

pub async fn patch_proposal(
    token: &str,
    id: &str,
    body: serde_json::Value,
) -> Result<ProposalRecord, ApiFailure> {
    read_json(
        reqwest::Method::PATCH,
        token,
        &format!("/api/proposals/{id}"),
        Some(body),
    )
    .await
}

pub async fn list_clients(token: &str) -> Result<Vec<ClientOption>, ApiFailure> {
    read_json(reqwest::Method::GET, token, "/api/clients", None).await
}

async fn read_json<T: serde::de::DeserializeOwned>(
    method: reqwest::Method,
    token: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<T, ApiFailure> {
    let request = reqwest::Client::new()
        .request(method, crate::api_url(path))
        .bearer_auth(token);
    let request = if let Some(body) = body {
        request.json(&body)
    } else {
        request
    };
    let response = request.send().await.map_err(|_| unreachable_failure())?;
    if !response.status().is_success() {
        return Err(failure_from(response).await);
    }
    response.json().await.map_err(|_| ApiFailure {
        status: 500,
        message: "The response could not be read.".to_owned(),
    })
}

async fn failure_from(response: reqwest::Response) -> ApiFailure {
    let status = response.status().as_u16();
    let message = response
        .json::<ErrorBody>()
        .await
        .map(|body| body.message)
        .unwrap_or_else(|_| match status {
            401 => "Sign in to continue.".to_owned(),
            403 => "You cannot change proposals.".to_owned(),
            404 => "Proposal not found.".to_owned(),
            _ => "Something went wrong. Please try again.".to_owned(),
        });
    ApiFailure { status, message }
}

fn unreachable_failure() -> ApiFailure {
    ApiFailure {
        status: 0,
        message: "Can't reach the server. Please try again.".to_owned(),
    }
}
/// Proposal shown on the lead profile (the lead's proposal).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LeadProposal {
    pub id: String,
    pub proposal_no: String,
    #[serde(default)]
    pub lead_id: String,
    #[serde(default)]
    pub client_id: String,
    pub title: String,
    #[serde(default)]
    pub template: String,
    pub status: String,
    pub currency: String,
    /// Amount in minor units.
    pub price: i64,
    #[serde(default)]
    pub discount_pct: u32,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub approvals_needed: u8,
    #[serde(default)]
    pub approvals_done: i64,
    #[serde(default)]
    pub updated_at: String,
}

/// Proposal linked to a lead, or none when the lead has no proposal yet.
pub async fn get_lead_proposal(
    token: &str,
    lead_id: &str,
) -> Result<Option<LeadProposal>, ApiFailure> {
    read_json(
        reqwest::Method::GET,
        token,
        &format!("/api/leads/{lead_id}/proposal"),
        None,
    )
    .await
}

/// Creates or updates the lead's proposal. `submit: true` sends it for internal approval.
pub async fn save_lead_proposal(
    token: &str,
    lead_id: &str,
    body: serde_json::Value,
) -> Result<LeadProposal, ApiFailure> {
    read_json(
        reqwest::Method::PUT,
        token,
        &format!("/api/leads/{lead_id}/proposal"),
        Some(body),
    )
    .await
}
