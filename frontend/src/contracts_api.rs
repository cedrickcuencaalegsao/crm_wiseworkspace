//! Staff contracts API: list, detail with e-signatures, create and send.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StaffContract {
    pub id: String,
    pub contract_no: String,
    pub client_id: String,
    pub client_name: String,
    #[serde(default)]
    pub proposal_id: Option<String>,
    #[serde(default)]
    pub proposal_no: Option<String>,
    pub kind: String,
    pub status: String,
    pub version_no: i32,
    #[serde(default)]
    pub starts_on: Option<String>,
    #[serde(default)]
    pub expires_on: Option<String>,
    #[serde(default)]
    pub signed_at: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub signature_count: i64,
    #[serde(default)]
    pub signer_name: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StaffContractSignature {
    pub id: String,
    pub signer_type: String,
    #[serde(default)]
    pub signer_name: Option<String>,
    #[serde(default)]
    pub signature_data: Option<String>,
    pub signed_at: String,
    pub evidence_hash: String,
    #[serde(default)]
    pub ip_address: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StaffContractDetail {
    #[serde(flatten)]
    pub contract: StaffContract,
    #[serde(default)]
    pub content: serde_json::Value,
    #[serde(default)]
    pub signatures: Vec<StaffContractSignature>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ContractClientOption {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ContractsFailure {
    pub message: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: String,
}

async fn call<T: serde::de::DeserializeOwned>(
    method: reqwest::Method,
    token: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<T, ContractsFailure> {
    let request = reqwest::Client::new()
        .request(method, crate::api_url(path))
        .bearer_auth(token);
    let request = match body {
        Some(body) => request.json(&body),
        None => request,
    };
    let response = request.send().await.map_err(|_| ContractsFailure {
        message: "Can't reach the server. Please try again.".to_owned(),
    })?;
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let message = response
            .json::<ErrorBody>()
            .await
            .map(|body| body.message)
            .unwrap_or_else(|_| match status {
                401 => "Sign in to continue.".to_owned(),
                403 => "You cannot open contracts.".to_owned(),
                404 => "Contract not found.".to_owned(),
                _ => "Something went wrong. Please try again.".to_owned(),
            });
        return Err(ContractsFailure { message });
    }
    response.json().await.map_err(|_| ContractsFailure {
        message: "The response could not be read.".to_owned(),
    })
}

pub async fn list_contracts(
    token: &str,
    client_id: Option<&str>,
) -> Result<Vec<StaffContract>, ContractsFailure> {
    let path = match client_id {
        Some(id) if !id.is_empty() => format!("/api/contracts?client_id={id}"),
        _ => "/api/contracts".to_owned(),
    };
    call(reqwest::Method::GET, token, &path, None).await
}

pub async fn contract_detail(token: &str, id: &str) -> Result<StaffContractDetail, ContractsFailure> {
    call(reqwest::Method::GET, token, &format!("/api/contracts/{id}"), None).await
}

pub async fn contract_clients(token: &str) -> Result<Vec<ContractClientOption>, ContractsFailure> {
    call(reqwest::Method::GET, token, "/api/contracts/clients", None).await
}

pub async fn create_contract(
    token: &str,
    body: serde_json::Value,
) -> Result<StaffContractDetail, ContractsFailure> {
    call(reqwest::Method::POST, token, "/api/contracts", Some(body)).await
}

pub async fn send_contract(token: &str, id: &str) -> Result<StaffContractDetail, ContractsFailure> {
    call(
        reqwest::Method::POST,
        token,
        &format!("/api/contracts/{id}/send"),
        Some(serde_json::json!({})),
    )
    .await
}

/// Admin e-signature on a contract.
pub async fn sign_contract(
    token: &str,
    id: &str,
    signer_name: &str,
) -> Result<StaffContractDetail, ContractsFailure> {
    call(
        reqwest::Method::POST,
        token,
        &format!("/api/contracts/{id}/sign"),
        Some(serde_json::json!({
            "signer_name": signer_name,
            "signature_data": signer_name,
            "consent_accepted": true
        })),
    )
    .await
}
