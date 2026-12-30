//! Staff contracts and their e-signatures (S.15, S.F3, D.3, C.12).
//!
//! Finance, sales, documentation and admin can look up contracts and see the
//! electronic signatures the client recorded in the portal. Staff who manage
//! contracts can create one (draft or sent) and send a draft to the client so
//! the client can sign it. Nothing in the app created contracts before this.

use std::sync::Arc;

use sha2::{Digest, Sha256};

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::ApiState;

use super::leads::{invalid, unexpected, ErrorBody};

type ApiError = (StatusCode, Json<ErrorBody>);
type ApiResult<T> = Result<Json<T>, ApiError>;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/clients", get(client_options))
        .route("/{id}", get(one))
        .route("/{id}/send", post(send))
        .route("/{id}/sign", post(admin_sign))
}

const KINDS: [&str; 4] = [
    "initial_consultation",
    "moa_education",
    "moa_generic",
    "retainer",
];

struct Caller {
    staff_id: String,
    branch_id: String,
    role: String,
}

impl Caller {
    /// Admin sees every branch.
    fn all_branches(&self) -> bool {
        self.role == "admin"
    }

    fn can_write(&self) -> bool {
        matches!(
            self.role.as_str(),
            "admin" | "accountant" | "accounting_manager" | "sales_manager" | "case_officer"
        )
    }
}

async fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<Caller, ApiError> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state.login.verify_access(&token).map_err(|_| unauthorized())?;
    let staff_id = identity.staff_id.to_string();
    let row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT a.branch_id::text, r.code::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
          AND r.code IN (
            'admin', 'accountant', 'accounting_manager', 'sales_manager', 'case_officer',
            'documentation_officer', 'documentation_manager'
          )
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'accounting_manager' THEN 1
                   WHEN 'sales_manager' THEN 2
                   WHEN 'documentation_manager' THEN 3
                   WHEN 'accountant' THEN 4
                   WHEN 'case_officer' THEN 5
                   ELSE 6
                 END,
                 a.is_primary DESC
        LIMIT 1
        "#,
    )
    .bind(&staff_id)
    .fetch_optional(&state.db)
    .await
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
pub(super) struct ContractRow {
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
pub(super) struct SignatureRow {
    id: String,
    signer_type: String,
    signer_name: Option<String>,
    signature_data: Option<String>,
    signed_at: String,
    evidence_hash: String,
    ip_address: Option<String>,
}

#[derive(Serialize)]
struct ContractDetail {
    #[serde(flatten)]
    contract: ContractRow,
    content: serde_json::Value,
    signatures: Vec<SignatureRow>,
}

#[derive(Deserialize, Default)]
struct ListQuery {
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

const CONTRACT_SELECT: &str = r#"
    SELECT k.id::text AS id,
           k.contract_no,
           k.client_id::text AS client_id,
           trim(c.first_name || ' ' || c.last_name) AS client_name,
           k.proposal_id::text AS proposal_id,
           p.proposal_no,
           k.kind,
           k.status,
           k.version_no,
           to_char(k.starts_on, 'YYYY-MM-DD') AS starts_on,
           to_char(k.expires_on, 'YYYY-MM-DD') AS expires_on,
           to_char(k.signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
           to_char(k.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
           COALESCE(b.name, '') AS branch,
           (SELECT COUNT(*) FROM contract_signatures s WHERE s.contract_id = k.id) AS signature_count,
           (SELECT s.signer_name FROM contract_signatures s WHERE s.contract_id = k.id
             ORDER BY s.signed_at ASC LIMIT 1) AS signer_name
    FROM contracts k
    JOIN clients c ON c.id = k.client_id
    LEFT JOIN proposals p ON p.id = k.proposal_id
    LEFT JOIN branches b ON b.id = COALESCE(k.branch_id, c.branch_id)
"#;

async fn load(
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
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(caller.all_branches())
        .bind(&caller.branch_id)
        .bind(id)
        .bind(client_id)
        .bind(kind)
        .bind(status)
        .fetch_all(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "contract list failed");
            unexpected()
        })
}

fn clean(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "all")
        .map(str::to_owned)
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<ContractRow>> {
    let caller = authorize(&state, &headers).await?;
    let client_id = clean(&query.client_id);
    if let Some(client_id) = &client_id {
        if uuid_id(client_id).is_none() {
            return Err(invalid("Invalid client id.".to_owned()));
        }
    }
    let rows = load(
        &state,
        &caller,
        None,
        client_id.as_deref(),
        clean(&query.kind).as_deref(),
        clean(&query.status).as_deref(),
    )
    .await?;
    Ok(Json(rows))
}

async fn signatures(state: &ApiState, id: &str) -> Result<Vec<SignatureRow>, ApiError> {
    sqlx::query_as(
        r#"
        SELECT id::text AS id,
               signer_type,
               signer_name,
               signature_data,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               evidence_hash,
               host(ip_address) AS ip_address
        FROM contract_signatures
        WHERE contract_id::text = $1
        ORDER BY signed_at ASC
        "#,
    )
    .bind(id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "contract signatures failed");
        unexpected()
    })
}

async fn detail(state: &ApiState, caller: &Caller, id: &str) -> Result<ContractDetail, ApiError> {
    let contract = load(state, caller, Some(id), None, None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    let content: serde_json::Value =
        sqlx::query_scalar("SELECT content FROM contracts WHERE id::text = $1")
            .bind(id)
            .fetch_one(&state.db)
            .await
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

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ContractDetail> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    Ok(Json(detail(&state, &caller, &id).await?))
}

#[derive(Serialize, sqlx::FromRow)]
struct ClientOption {
    id: String,
    name: String,
    email: Option<String>,
}

/// Clients a contract can be issued to, in the caller's branch (all for admin).
async fn client_options(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<Vec<ClientOption>> {
    let caller = authorize(&state, &headers).await?;
    let rows: Vec<ClientOption> = sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               trim(c.first_name || ' ' || c.last_name) AS name,
               c.email::text AS email
        FROM clients c
        WHERE ($1 OR c.branch_id::text = $2)
        ORDER BY name ASC, c.id ASC
        LIMIT 1000
        "#,
    )
    .bind(caller.all_branches())
    .bind(&caller.branch_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "contract client options failed");
        unexpected()
    })?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct CreateContract {
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    terms: String,
    #[serde(default)]
    proposal_id: Option<String>,
    #[serde(default)]
    starts_on: Option<String>,
    #[serde(default)]
    expires_on: Option<String>,
    /// Send to the client right away so they can sign it.
    #[serde(default)]
    send: bool,
}

fn date_or_none(value: &Option<String>, label: &str) -> Result<Option<String>, ApiError> {
    let Some(value) = clean(value) else {
        return Ok(None);
    };
    let ok = value.len() == 10
        && value.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !ok {
        return Err(invalid(format!("{label} must be a date (YYYY-MM-DD).")));
    }
    Ok(Some(value))
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateContract>,
) -> ApiResult<ContractDetail> {
    let caller = authorize(&state, &headers).await?;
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
        return Err(invalid("Write the contract terms the client will sign.".to_owned()));
    }
    if terms.chars().count() > 20000 {
        return Err(invalid("The contract terms are too long.".to_owned()));
    }
    let starts_on = date_or_none(&body.starts_on, "Start date")?;
    let expires_on = date_or_none(&body.expires_on, "Expiry date")?;
    if let (Some(s), Some(e)) = (&starts_on, &expires_on) {
        if e < s {
            return Err(invalid("The expiry date cannot be before the start date.".to_owned()));
        }
    }
    let proposal_id = match clean(&body.proposal_id) {
        Some(value) => Some(uuid_id(&value).ok_or_else(|| invalid("Invalid proposal.".to_owned()))?),
        None => None,
    };

    let client_ok: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM clients WHERE id = $1::uuid AND ($2 OR branch_id::text = $3)",
    )
    .bind(&client_id)
    .bind(caller.all_branches())
    .bind(&caller.branch_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "contract client lookup failed");
        unexpected()
    })?;
    if client_ok.is_none() {
        return Err(invalid("Unknown client.".to_owned()));
    }
    if let Some(proposal_id) = &proposal_id {
        let ok: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM proposals WHERE id = $1::uuid AND client_id = $2::uuid",
        )
        .bind(proposal_id)
        .bind(&client_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "contract proposal lookup failed");
            unexpected()
        })?;
        if ok.is_none() {
            return Err(invalid("That proposal does not belong to this client.".to_owned()));
        }
    }

    let status = if body.send { "sent" } else { "draft" };
    let content = serde_json::json!({ "body": terms });
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(contract_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM contracts
          WHERE contract_no ~ ('^CT-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-[0-9]+$')
        )
        INSERT INTO contracts (contract_no, client_id, proposal_id, kind, status, content, starts_on, expires_on, created_by)
        SELECT 'CT-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid, $2::uuid, $3, $4, $5, $6::date, $7::date, $8::uuid
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(&client_id)
    .bind(&proposal_id)
    .bind(kind)
    .bind(status)
    .bind(&content)
    .bind(&starts_on)
    .bind(&expires_on)
    .bind(&caller.staff_id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "contract create failed");
        unexpected()
    })?;

    if body.send {
        notify_client(&state, &id).await;
    }
    Ok(Json(detail(&state, &caller, &id).await?))
}

async fn send(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ContractDetail> {
    let caller = authorize(&state, &headers).await?;
    if !caller.can_write() {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    // Make sure the contract is visible to this caller first.
    let current = load(&state, &caller, Some(&id), None, None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    if current.status != "draft" {
        return Err(invalid("Only a draft contract can be sent.".to_owned()));
    }
    sqlx::query("UPDATE contracts SET status = 'sent' WHERE id::text = $1 AND status = 'draft'")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "contract send failed");
            unexpected()
        })?;
    notify_client(&state, &id).await;
    Ok(Json(detail(&state, &caller, &id).await?))
}

/// Tells the client's portal account that a contract is ready to sign.
async fn notify_client(state: &ApiState, contract_id: &str) {
    let result = sqlx::query(
        r#"
        INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
        SELECT 'portal', pu.id, 'contract_sent',
               'Contract ' || k.contract_no || ' is ready for your signature',
               'Please review and sign your contract in the client portal.',
               '/portal/contracts/' || k.id::text
        FROM contracts k
        JOIN portal_users pu ON pu.client_id = k.client_id
        WHERE k.id::text = $1
        "#,
    )
    .bind(contract_id)
    .execute(&state.db)
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "contract notification failed");
    }
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_owned())
    }
}

fn uuid_id(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut groups = raw.split('-');
    for width in [8, 4, 4, 4, 12] {
        let group = groups.next()?;
        if group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
    }
    if groups.next().is_some() {
        return None;
    }
    Some(raw.to_owned())
}

fn unauthorized() -> ApiError {
    (
        StatusCode::UNAUTHORIZED,
        Json(ErrorBody {
            error: "unauthorized".to_owned(),
            message: "Sign in to continue.".to_owned(),
        }),
    )
}

fn cannot_view() -> ApiError {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".to_owned(),
            message: "You cannot view contracts.".to_owned(),
        }),
    )
}

fn cannot_change() -> ApiError {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".to_owned(),
            message: "You cannot create or send contracts.".to_owned(),
        }),
    )
}

fn not_found() -> ApiError {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".to_owned(),
            message: "Contract not found.".to_owned(),
        }),
    )
}

// ---------------------------------------------------------------------------
// Admin e-signature (countersignature) on a contract
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct StaffSignRequest {
    #[serde(default)]
    signer_name: String,
    #[serde(default)]
    signature_data: Option<String>,
    #[serde(default)]
    consent_accepted: bool,
}

fn client_ip(headers: &HeaderMap, peer: std::net::SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string())
}

fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(300)
        .collect()
}

fn forbidden_sign(message: &str) -> ApiError {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".to_owned(),
            message: message.to_owned(),
        }),
    )
}

fn conflict(code: &str, message: &str) -> ApiError {
    (
        StatusCode::CONFLICT,
        Json(ErrorBody {
            error: code.to_owned(),
            message: message.to_owned(),
        }),
    )
}

/// POST /api/contracts/{id}/sign — the admin signs the contract electronically.
/// The admin signature is stored next to the client's signature and does not
/// change the contract status, so the client can still sign afterwards.
async fn admin_sign(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<StaffSignRequest>,
) -> ApiResult<ContractDetail> {
    let caller = authorize(&state, &headers).await?;
    if caller.role != "admin" {
        return Err(forbidden_sign("Only an administrator can sign for the agency."));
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
        return Err(invalid("Please type your full legal name to sign.".to_owned()));
    }
    let current = load(&state, &caller, Some(&id), None, None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    if !matches!(current.status.as_str(), "sent" | "signed" | "active") {
        return Err(invalid(
            "Send the contract to the client before signing it for the agency.".to_owned(),
        ));
    }
    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contract_signatures WHERE contract_id::text = $1 AND signer_type = 'staff')",
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(false);
    if already {
        return Err(conflict(
            "already_signed",
            "An administrator has already signed this contract.",
        ));
    }

    let content: serde_json::Value =
        sqlx::query_scalar("SELECT content FROM contracts WHERE id::text = $1")
            .bind(&id)
            .fetch_one(&state.db)
            .await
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

    sqlx::query(
        r#"
        INSERT INTO contract_signatures (
            contract_id, signer_type, signer_id, ip_address, user_agent,
            evidence_hash, signer_name, signature_data
        )
        VALUES ($1::uuid, 'staff', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7)
        ON CONFLICT (contract_id, signer_type, signer_id) DO NOTHING
        "#,
    )
    .bind(&id)
    .bind(&caller.staff_id)
    .bind(client_ip(&headers, peer))
    .bind(user_agent(&headers))
    .bind(&evidence_hash)
    .bind(&signer_name)
    .bind(&signature_data)
    .execute(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "admin contract signature failed");
        unexpected()
    })?;

    Ok(Json(detail(&state, &caller, &id).await?))
}
