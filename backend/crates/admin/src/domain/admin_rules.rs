//! Business rules and types that do not touch the database or HTTP.

use platform::Failure;
use serde::Deserialize;
use serde_json::{json, Value};

pub type DomainApiError = Failure;

pub type DomainApiResult = Result<Value, DomainApiError>;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

pub fn err(status: u16, code: &str, message: impl Into<String>) -> DomainApiError {
    Failure::new(status, json!({ "error": code, "message": message.into() }))
}

pub fn unauthorized() -> DomainApiError {
    err(401, "unauthorized", "Sign in to continue.")
}

pub fn invalid(message: impl Into<String>) -> DomainApiError {
    err(422, "invalid_request", message)
}

pub fn not_found() -> DomainApiError {
    err(404, "not_found", "Record not found.")
}

pub struct Admin {
    pub(crate) staff_id: String,
    pub(crate) branch_id: Option<String>,
}

pub fn is_uuid(value: &str) -> bool {
    let mut groups = value.split('-');
    for width in [8, 4, 4, 4, 12] {
        match groups.next() {
            Some(group) if group.len() == width && group.bytes().all(|b| b.is_ascii_hexdigit()) => {
            }
            _ => return false,
        }
    }
    groups.next().is_none()
}

pub fn uuid_or_invalid(value: &str, what: &str) -> Result<String, DomainApiError> {
    let value = value.trim();
    if is_uuid(value) {
        Ok(value.to_owned())
    } else {
        Err(invalid(format!("{what} must be a valid id.")))
    }
}

pub fn text<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body.get(key).and_then(Value::as_str).map(str::trim)
}

pub fn text_or<'a>(body: &'a Value, key: &str, fallback: &'a str) -> &'a str {
    text(body, key).unwrap_or(fallback)
}

pub fn boolean(body: &Value, key: &str) -> Option<bool> {
    body.get(key).and_then(Value::as_bool)
}

pub fn integer(body: &Value, key: &str) -> Option<i64> {
    match body.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        Some(Value::String(s)) if !s.trim().is_empty() => {
            s.trim().parse::<f64>().ok().map(|f| f.round() as i64)
        }
        _ => None,
    }
}

pub fn number(body: &Value, key: &str) -> Option<f64> {
    match body.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Optional id field: missing = None (leave unchanged is decided by caller), "" = clear.
pub fn optional_id(body: &Value, key: &str) -> Result<Option<Option<String>>, DomainApiError> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(Some(None)),
        Some(Value::String(s)) => Ok(Some(Some(uuid_or_invalid(s, key)?))),
        _ => Err(invalid(format!("{key} must be an id."))),
    }
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

pub fn currency_ok(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

pub fn hash_password(password: &str) -> Result<String, DomainApiError> {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
    let salt = SaltString::generate(&mut OsRng);
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| err(500, "unexpected", "The password could not be saved."))
}

pub struct AssignmentInput {
    pub(crate) role_id: String,
    pub(crate) department_id: String,
    pub(crate) branch_id: String,
}

pub fn parse_assignments(body: &Value) -> Result<Option<Vec<AssignmentInput>>, DomainApiError> {
    let Some(list) = body.get("assignments") else {
        return Ok(None);
    };
    let Some(items) = list.as_array() else {
        return Err(invalid("Assignments must be a list."));
    };
    let mut out = Vec::new();
    for item in items {
        let role_id = uuid_or_invalid(text(item, "role_id").unwrap_or(""), "Role")?;
        let department_id =
            uuid_or_invalid(text(item, "department_id").unwrap_or(""), "Department")?;
        let branch_id = uuid_or_invalid(text(item, "branch_id").unwrap_or(""), "Branch")?;
        if !out.iter().any(|a: &AssignmentInput| {
            a.role_id == role_id && a.department_id == department_id && a.branch_id == branch_id
        }) {
            out.push(AssignmentInput {
                role_id,
                department_id,
                branch_id,
            });
        }
    }
    if out.is_empty() {
        return Err(invalid(
            "Give the user at least one role, department and branch.",
        ));
    }
    Ok(Some(out))
}

#[derive(Deserialize)]
pub struct AuditQuery {
    #[serde(default)]
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) entity_type: String,
    #[serde(default)]
    pub(crate) actor: String,
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) limit: Option<i64>,
}


// ---------------------------------------------------------------------------
// A.6 Records: leads, clients, proposals, payments, contracts
// ---------------------------------------------------------------------------

pub struct RecordKind {
    pub(crate) kind: &'static str,
    pub(crate) table: &'static str,
}

pub fn record_kind(kind: &str) -> Result<RecordKind, DomainApiError> {
    let (kind, table) = match kind {
        "leads" => ("leads", "leads"),
        "clients" => ("clients", "clients"),
        "proposals" => ("proposals", "proposals"),
        "payments" => ("payments", "payments"),
        "contracts" => ("contracts", "contracts"),
        "invoices" => ("invoices", "invoices"),
        _ => return Err(not_found()),
    };
    Ok(RecordKind { kind, table })
}


#[derive(Deserialize, Default)]
pub struct RecordQuery {
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) status: String,
}

pub fn allowed_statuses(kind: &str) -> &'static [&'static str] {
    match kind {
        "leads" => &["new", "contacted", "qualified", "converted", "lost"],
        "clients" => &["active", "on_hold", "completed", "closed"],
        "proposals" => &[
            "draft",
            "pending_approval",
            "approved",
            "sent",
            "viewed",
            "negotiation",
            "accepted",
            "rejected",
            "expired",
        ],
        "payments" => &[
            "pending",
            "succeeded",
            "failed",
            "refunded",
            "partially_refunded",
        ],
        "contracts" => &["draft", "sent", "signed", "active", "expired", "cancelled"],
        _ => &["draft", "issued", "partially_paid", "paid", "void"],
    }
}

pub fn price_minor(body: &Value) -> Option<i64> {
    number(body, "price").map(|p| (p * 100.0).round() as i64)
}

// ---------------------------------------------------------------------------
// A.7 Masterlists
// ---------------------------------------------------------------------------

pub struct MasterList {
    pub(crate) list: &'static str,
    pub(crate) table: &'static str,
}

pub fn master_list(list: &str) -> Result<MasterList, DomainApiError> {
    let (list, table) = match list {
        "document_types" => ("document_types", "document_types"),
        "stages" => ("stages", "stages"),
        "programs" => ("programs", "programs"),
        "schools" => ("schools", "schools"),
        "lead_sources" => ("lead_sources", "lead_sources"),
        "countries" => ("countries", "countries"),
        _ => return Err(not_found()),
    };
    Ok(MasterList { list, table })
}


pub fn price_minor_key(body: &Value, key: &str) -> Option<i64> {
    number(body, key).map(|p| (p * 100.0).round() as i64)
}

pub fn commission(body: &Value) -> Result<Option<f64>, DomainApiError> {
    match number(body, "commission_rate") {
        Some(v) if !(0.0..=100.0).contains(&v) => {
            Err(invalid("Commission rate must be between 0 and 100."))
        }
        other => Ok(other),
    }
}

// ---------------------------------------------------------------------------
// A.12 Reports and A.13 branches
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct ReportQuery {
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
}

pub fn restorable(table: &str) -> bool {
    matches!(
        table,
        "staff_users"
            | "leads"
            | "lead_comments"
            | "lead_schedules"
            | "events"
            | "clients"
            | "client_applicants"
            | "client_notes"
            | "client_documents"
            | "proposal_templates"
            | "proposals"
            | "contracts"
            | "invoices"
            | "payments"
            | "conversations"
            | "messages"
            | "message_templates"
            | "tasks"
            | "calendar_events"
            | "schools"
            | "programs"
            | "services"
            | "packages"
            | "document_types"
            | "stages"
            | "lead_sources"
            | "partner_institutions"
    )
}

// ---------------------------------------------------------------------------
// A.11 and A.14 Exports: spreadsheet (CSV), Excel (.xlsx) and PDF
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct ExportQuery {
    #[serde(default)]
    pub(crate) dataset: String,
    #[serde(default)]
    pub(crate) format: String,
    #[serde(default)]
    pub(crate) branch_id: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
}

pub use infrastructure::exports::*;


// ---------------------------------------------------------------------------
// Staff access requests (from /auth/staff/request-access)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct AccessRequestQuery {
    #[serde(default)]
    pub(crate) status: Option<String>,
}

/// Splits the name typed on the request form into first and last name.
pub fn split_name(full_name: &str) -> (String, String) {
    let parts: Vec<&str> = full_name.split_whitespace().collect();
    match parts.len() {
        0 => ("Staff".to_owned(), "-".to_owned()),
        1 => (parts[0].to_owned(), parts[0].to_owned()),
        _ => (parts[0].to_owned(), parts[1..].join(" ")),
    }
}

/// Staff details an administrator edits on an access request before approving.
#[derive(Default)]
pub struct AccessRequestDetails {
    pub(crate) first_name: String,
    pub(crate) middle_name: Option<String>,
    pub(crate) last_name: String,
    pub(crate) email: String,
    pub(crate) phone: Option<String>,
    pub(crate) team: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) role_id: Option<String>,
    pub(crate) department_id: Option<String>,
    pub(crate) branch_id: Option<String>,
}

pub fn clip(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

pub fn looks_like_email(email: &str) -> bool {
    if email.len() > 254
        || email.len() < 5
        || email.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    match email.split_once('@') {
        Some((user, domain)) => !user.is_empty() && !domain.contains('@') && domain.contains('.'),
        None => false,
    }
}

/// What is still missing before the request can be approved, for a new account.
pub fn missing_access_request_details(d: &AccessRequestDetails) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if d.first_name.is_empty() {
        missing.push("first name");
    }
    if d.last_name.is_empty() {
        missing.push("last name");
    }
    if !looks_like_email(&d.email) {
        missing.push("valid email");
    }
    if d.role_id.is_none() {
        missing.push("role");
    }
    if d.department_id.is_none() {
        missing.push("department");
    }
    if d.branch_id.is_none() {
        missing.push("branch");
    }
    missing
}
