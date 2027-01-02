pub use crate::domain::contracts_rules::*;
use crate::infrastructure::contracts_queries::CONTRACT_SELECT;
use http::HeaderMap;
use runtime::ApiState;

// Staff contracts and their e-signatures (S.15, S.F3, D.3, C.12).
//
// Finance, sales, documentation and admin can look up contracts and see the
// electronic signatures the client recorded in the portal. Staff who manage
// contracts can create one (draft or sent) and send a draft to the client so
// the client can sign it. Nothing in the app created contracts before this.

use serde::Serialize;
use sha2::{Digest, Sha256};

use leads::application::leads::{invalid, unexpected};

const KINDS: [&str; 4] = [
    "initial_consultation",
    "moa_education",
    "moa_generic",
    "retainer",
];

pub async fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<Caller, ApiError> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff_id = identity.staff_id.to_string();
    let row: Option<(String, String)> = crate::infrastructure::contracts_queries::contracts_1(&state.db, &staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "contract role lookup failed");
        unexpected()
    })?;
    let Some((branch_id, role)) = row else {
        return Err(cannot_view());
    };
    Ok(Caller {
        staff_id,
        branch_id,
        role,
    })
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ContractRow {
    id: String,
    contract_no: String,
    client_id: String,
    client_name: String,
    proposal_id: Option<String>,
    proposal_no: Option<String>,
    kind: String,
    status: String,
    version_no: i32,
    starts_on: Option<String>,
    expires_on: Option<String>,
    signed_at: Option<String>,
    created_at: String,
    branch: String,
    signature_count: i64,
    signer_name: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SignatureRow {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
    ip_address: Option<String>,
}

#[derive(Serialize)]
pub struct ContractDetail {
    #[serde(flatten)]
    contract: ContractRow,
    content: serde_json::Value,
    signatures: Vec<SignatureRow>,
}


pub async fn load(
    state: &ApiState,
    caller: &Caller,
    id: Option<&str>,
    client_id: Option<&str>,
    kind: Option<&str>,
    status: Option<&str>,
) -> Result<Vec<ContractRow>, ApiError> {
    let sql = format!(
        "{CONTRACT_SELECT}
         WHERE ($1 OR COALESCE(k.branch_id, c.branch_id)::text = $2)
           AND ($3::text IS NULL OR k.id::text = $3)
           AND ($4::text IS NULL OR k.client_id::text = $4)
           AND ($5::text IS NULL OR k.kind = $5)
           AND ($6::text IS NULL OR k.status = $6)
         ORDER BY k.created_at DESC, k.id DESC
         LIMIT 500"
    );
    crate::infrastructure::contracts_queries::contracts_2(&state.db, &sql, caller.all_branches(), &caller.branch_id, id, client_id, kind, status).await
        .map_err(|error| {
            tracing::error!(%error, "contract list failed");
            unexpected()
        })
}

pub async fn list(
    state: &ApiState,
    headers: HeaderMap,
    query: ListQuery,
) -> DomainApiResult<Vec<ContractRow>> {
    let caller = authorize(state, &headers).await?;
    let client_id = clean(&query.client_id);
    if let Some(client_id) = &client_id {
        if uuid_id(client_id).is_none() {
            return Err(invalid("Invalid client id.".to_owned()));
        }
    }
    let rows = load(
        state,
        &caller,
        None,
        client_id.as_deref(),
        clean(&query.kind).as_deref(),
        clean(&query.status).as_deref(),
    )
    .await?;
    Ok(rows)
}

pub async fn signatures(state: &ApiState, id: &str) -> Result<Vec<SignatureRow>, ApiError> {
    crate::infrastructure::contracts_queries::contracts_3(&state.db, id).await
    .map_err(|error| {
        tracing::error!(%error, "contract signatures failed");
        unexpected()
    })
}

pub async fn detail(
    state: &ApiState,
    caller: &Caller,
    id: &str,
) -> Result<ContractDetail, ApiError> {
    let contract = load(state, caller, Some(id), None, None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    let content: serde_json::Value =
        crate::infrastructure::contracts_queries::contracts_4(&state.db, id).await
            .map_err(|error| {
                tracing::error!(%error, "contract content failed");
                unexpected()
            })?;
    let signatures = signatures(state, id).await?;
    Ok(ContractDetail {
        contract,
        content,
        signatures,
    })
}

pub async fn one(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> DomainApiResult<ContractDetail> {
    let caller = authorize(state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    detail(state, &caller, &id).await
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ClientOption {
    id: String,
    name: String,
    email: Option<String>,
}

/// Clients a contract can be issued to, in the caller's branch (all for admin).
pub async fn client_options(
    state: &ApiState,
    headers: HeaderMap,
) -> DomainApiResult<Vec<ClientOption>> {
    let caller = authorize(state, &headers).await?;
    let rows: Vec<ClientOption> = crate::infrastructure::contracts_queries::contracts_5(&state.db, caller.all_branches(), &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "contract client options failed");
        unexpected()
    })?;
    Ok(rows)
}

pub async fn create(
    state: &ApiState,
    headers: HeaderMap,
    body: CreateContract,
) -> DomainApiResult<ContractDetail> {
    let caller = authorize(state, &headers).await?;
    if !caller.can_write() {
        return Err(cannot_change());
    }
    let Some(client_id) = uuid_id(&body.client_id) else {
        return Err(invalid("Choose a client.".to_owned()));
    };
    let kind = body.kind.trim();
    if !KINDS.contains(&kind) {
        return Err(invalid("Choose a contract type.".to_owned()));
    }
    let terms = body.terms.trim();
    if terms.is_empty() {
        return Err(invalid(
            "Write the contract terms the client will sign.".to_owned(),
        ));
    }
    if terms.chars().count() > 20000 {
        return Err(invalid("The contract terms are too long.".to_owned()));
    }
    let starts_on = date_or_none(&body.starts_on, "Start date")?;
    let expires_on = date_or_none(&body.expires_on, "Expiry date")?;
    if let (Some(s), Some(e)) = (&starts_on, &expires_on) {
        if e < s {
            return Err(invalid(
                "The expiry date cannot be before the start date.".to_owned(),
            ));
        }
    }
    let proposal_id = match clean(&body.proposal_id) {
        Some(value) => {
            Some(uuid_id(&value).ok_or_else(|| invalid("Invalid proposal.".to_owned()))?)
        }
        None => None,
    };

    let client_ok: Option<(i32,)> = crate::infrastructure::contracts_queries::contracts_6(&state.db, &client_id, caller.all_branches(), &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "contract client lookup failed");
        unexpected()
    })?;
    if client_ok.is_none() {
        return Err(invalid("Unknown client.".to_owned()));
    }
    if let Some(proposal_id) = &proposal_id {
        let ok: Option<(i32,)> =
            crate::infrastructure::contracts_queries::contracts_7(&state.db, proposal_id, &client_id).await
                .map_err(|error| {
                    tracing::error!(%error, "contract proposal lookup failed");
                    unexpected()
                })?;
        if ok.is_none() {
            return Err(invalid(
                "That proposal does not belong to this client.".to_owned(),
            ));
        }
    }

    let status = if body.send { "sent" } else { "draft" };
    let content = serde_json::json!({ "body": terms });
    let id: String = crate::infrastructure::contracts_queries::contracts_8(&state.db, &client_id, &proposal_id, kind, status, &content, &starts_on, &expires_on, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "contract create failed");
        unexpected()
    })?;

    if body.send {
        notify_client(state, &id).await;
    }
    detail(state, &caller, &id).await
}

pub async fn send(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> DomainApiResult<ContractDetail> {
    let caller = authorize(state, &headers).await?;
    if !caller.can_write() {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    // Make sure the contract is visible to this caller first.
    let current = load(state, &caller, Some(&id), None, None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    if current.status != "draft" {
        return Err(invalid("Only a draft contract can be sent.".to_owned()));
    }
    crate::infrastructure::contracts_queries::contracts_9(&state.db, &id).await
        .map_err(|error| {
            tracing::error!(%error, "contract send failed");
            unexpected()
        })?;
    notify_client(state, &id).await;
    detail(state, &caller, &id).await
}

/// Tells the client's portal account that a contract is ready to sign.
pub async fn notify_client(state: &ApiState, contract_id: &str) {
    let result: Result<Vec<String>, _> =
        crate::infrastructure::contracts_queries::contracts_10(&state.db, contract_id).await;
    match result {
        // The insert is committed; push each stored portal notification on portal SSE.
        Ok(ids) => {
            platform::live::publish_stored_notifications(&state.db, &state.redis, &ids).await
        }
        Err(error) => tracing::warn!(%error, "contract notification failed"),
    }
}

/// POST /api/contracts/{id}/sign — the admin signs the contract electronically.
/// The admin signature is stored next to the client's signature and does not
/// change the contract status, so the client can still sign afterwards.
pub async fn admin_sign(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    req: StaffSignRequest,
) -> DomainApiResult<ContractDetail> {
    let caller = authorize(state, &headers).await?;
    if caller.role != "admin" {
        return Err(forbidden_sign(
            "Only an administrator can sign for the agency.",
        ));
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    if !req.consent_accepted {
        return Err(invalid(
            "Please confirm that you agree to sign this contract electronically.".to_owned(),
        ));
    }
    let signer_name = req.signer_name.trim().to_owned();
    if signer_name.chars().count() < 2 || signer_name.chars().count() > 160 {
        return Err(invalid(
            "Please type your full legal name to sign.".to_owned(),
        ));
    }
    let current = load(state, &caller, Some(&id), None, None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    if !matches!(current.status.as_str(), "sent" | "signed" | "active") {
        return Err(invalid(
            "Send the contract to the client before signing it for the agency.".to_owned(),
        ));
    }
    let already: bool = crate::infrastructure::contracts_queries::contracts_11(&state.db, &id).await
    .unwrap_or(false);
    if already {
        return Err(conflict(
            "already_signed",
            "An administrator has already signed this contract.",
        ));
    }

    let content: serde_json::Value =
        crate::infrastructure::contracts_queries::contracts_12(&state.db, &id).await
            .map_err(|error| {
                tracing::error!(%error, "contract content failed");
                unexpected()
            })?;
    let signature_data = req
        .signature_data
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(signer_name.as_str())
        .to_owned();

    let mut hasher = Sha256::new();
    hasher.update(id.as_bytes());
    hasher.update(b"|");
    hasher.update(current.contract_no.as_bytes());
    hasher.update(b"|");
    hasher.update(content.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(signer_name.as_bytes());
    hasher.update(b"|");
    hasher.update(caller.staff_id.as_bytes());
    hasher.update(b"|staff");
    let evidence_hash = hex::encode(hasher.finalize());

    crate::infrastructure::contracts_queries::contracts_13(&state.db, &id, &caller.staff_id, client_ip(&headers, peer), user_agent(&headers), &evidence_hash, &signer_name, &signature_data).await
    .map_err(|error| {
        tracing::error!(%error, "admin contract signature failed");
        unexpected()
    })?;

    detail(state, &caller, &id).await
}
