//! Business rules and types that do not touch the database or HTTP.

use http::{header::AUTHORIZATION, HeaderMap};
use platform::Failure;
use serde::Deserialize;
use leads::application::leads::{invalid, ErrorBody};

pub const APPROVAL_DISCOUNT: i32 = 15;

pub const APPROVAL_PRICE: i64 = 15_000_000;

#[derive(Deserialize)]
pub struct CreateProposal {
    #[serde(default)]
    pub(crate) client_id: String,
    #[serde(default)]
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) template: String,
    #[serde(default)]
    pub(crate) currency: String,
    #[serde(default)]
    pub(crate) price: i64,
    #[serde(default)]
    pub(crate) discount_pct: u32,
}

#[derive(Deserialize)]
pub struct ItemIn {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) amount: i64,
}

#[derive(Deserialize)]
pub struct PatchProposal {
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) template: Option<String>,
    #[serde(default)]
    pub(crate) currency: Option<String>,
    #[serde(default)]
    pub(crate) discount_pct: Option<u32>,
    #[serde(default)]
    pub(crate) items: Option<Vec<ItemIn>>,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) decision: Option<String>,
    #[serde(default)]
    pub(crate) signature: Option<String>,
    #[serde(default)]
    pub(crate) note: Option<String>,
    #[serde(default)]
    pub(crate) save_version: bool,
}

#[derive(Clone, serde::Serialize)]
pub struct ItemBody {
    pub(crate) name: String,
    pub(crate) amount: i64,
}

#[derive(Clone, serde::Serialize)]
pub struct VersionBody {
    pub(crate) version: u32,
    pub(crate) note: String,
    pub(crate) at: String,
}

#[derive(Clone, serde::Serialize)]
pub struct CommentBody {
    pub(crate) id: String,
    pub(crate) author: String,
    pub(crate) body: String,
    pub(crate) at: String,
    /// True when the client asked for a revision with this comment.
    pub(crate) is_revision_request: bool,
    /// Proposal section the client asked to revise, if the request names one.
    pub(crate) section: Option<String>,
}

/// A note (lead comment) or engagement logged on the linked lead.
#[derive(Clone, serde::Serialize)]
pub struct ProposalLeadNote {
    pub(crate) author: String,
    pub(crate) kind: String,
    pub(crate) body: String,
    pub(crate) at: String,
}

/// Lead data shown as part of the proposal content.
#[derive(Clone, serde::Serialize)]
pub struct ProposalLeadBody {
    pub(crate) id: String,
    pub(crate) lead_no: String,
    pub(crate) first_name: String,
    pub(crate) middle_name: String,
    pub(crate) last_name: String,
    pub(crate) email: String,
    pub(crate) phone: String,
    pub(crate) date_of_birth: String,
    pub(crate) nationality: String,
    pub(crate) residence: String,
    pub(crate) home_address: String,
    pub(crate) preferred_language: String,
    pub(crate) timezone: String,
    pub(crate) facebook: String,
    pub(crate) instagram: String,
    pub(crate) tiktok: String,
    pub(crate) linkedin: String,
    pub(crate) source: String,
    pub(crate) interest: String,
    pub(crate) inquiry_type: String,
    pub(crate) inquiry_other: String,
    pub(crate) destination: String,
    pub(crate) stage: String,
    pub(crate) status: String,
    pub(crate) is_fsw: bool,
    pub(crate) score: i32,
    pub(crate) assignee_name: String,
    pub(crate) created_by_name: String,
    pub(crate) client_no: String,
    pub(crate) partner_name: String,
    pub(crate) partner_kind: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) notes: Vec<ProposalLeadNote>,
    pub(crate) engagements: Vec<ProposalLeadNote>,
}

pub struct Caller {
    pub(crate) staff_id: String,
    pub(crate) branch_id: String,
    pub(crate) role: String,
}

pub struct Stored {
    pub(crate) status: String,
    pub(crate) currency: String,
    pub(crate) price: i64,
    pub(crate) discount_pct: i32,
    pub(crate) title: String,
    pub(crate) template: String,
    pub(crate) signature: String,
    pub(crate) version_id: String,
    pub(crate) is_locked: bool,
}

/// Optional filters for the proposal list. The search term matches the proposal
/// number, title, client (or lead) name, template, and displayed status.
#[derive(Deserialize, Default)]
pub struct ListQuery {
    #[serde(default)]
    pub(crate) search: Option<String>,
}

pub fn can_write(role: &str) -> bool {
    matches!(
        role,
        "admin" | "sales_manager" | "case_officer" | "marketing_manager" | "marketing_officer"
    )
}

pub fn can_approve(role: &str) -> bool {
    matches!(role, "admin" | "sales_manager" | "marketing_manager")
}

/// Sales and marketing managers review proposals sent for internal approval.
pub fn reviews_proposals(role: &str) -> bool {
    matches!(role, "sales_manager" | "marketing_manager")
}

pub fn approvals_needed(_discount_pct: i32, _price: i64) -> u8 {
    // One approval is enough. A second approval is not required.
    1
}

pub fn content_json(
    title: &str,
    template: &str,
    discount_pct: i32,
    signature: &str,
    note: &str,
) -> serde_json::Value {
    serde_json::json!({
        "title": title,
        "template": template,
        "discount_pct": discount_pct,
        "signature": signature,
        "note": note,
    })
}

/// Wraps a search term for a case-insensitive partial ILIKE match, escaping
/// the LIKE wildcards so percent, underscore, and backslash match literally.
pub fn like_pattern(term: &str) -> String {
    let mut out = String::with_capacity(term.len() + 2);
    out.push('%');
    for ch in term.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

pub fn ui_status(status: &str) -> String {
    match status {
        "pending_approval" => "pending".to_owned(),
        "accepted" => "confirmed".to_owned(),
        "negotiation" => "revision".to_owned(),
        other => other.to_owned(),
    }
}

pub fn db_status(status: &str) -> Result<&'static str, Failure> {
    match status.trim() {
        "draft" => Ok("draft"),
        "pending" => Ok("pending_approval"),
        "approved" => Ok("approved"),
        "sent" => Ok("sent"),
        "viewed" => Ok("viewed"),
        "confirmed" => Ok("accepted"),
        "rejected" => Ok("rejected"),
        "revision" => Ok("negotiation"),
        "expired" => Ok("expired"),
        _ => Err(invalid("Unknown proposal status.".into())),
    }
}

pub fn required_title(value: &str) -> Result<String, Failure> {
    let value = value.trim();
    if value.is_empty() {
        return Err(invalid("Enter a title.".into()));
    }
    if value.chars().count() > 200 {
        return Err(invalid("Title must be 200 characters or fewer.".into()));
    }
    Ok(value.to_owned())
}

pub fn label(value: &str, field: &str) -> Result<String, Failure> {
    let value = value.trim();
    if value.chars().count() > 200 {
        return Err(invalid(format!("{field} must be 200 characters or fewer.")));
    }
    Ok(value.to_owned())
}

pub fn currency_code(value: &str) -> Result<String, Failure> {
    let value = value.trim().to_ascii_uppercase();
    if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(invalid("Choose a currency.".into()));
    }
    Ok(value)
}

pub fn discount_pct(value: u32) -> Result<i32, Failure> {
    if value > 100 {
        return Err(invalid("Discount must be between 0 and 100.".into()));
    }
    Ok(value as i32)
}

pub fn line_items(rows: &[ItemIn]) -> Result<Vec<(String, i64)>, Failure> {
    if rows.is_empty() {
        return Err(invalid("Add at least one line.".into()));
    }
    let mut items = Vec::with_capacity(rows.len());
    let mut total: i64 = 0;
    for row in rows {
        let name = required_title(&row.name).map_err(|_| invalid("Enter a line name.".into()))?;
        if row.amount <= 0 {
            return Err(invalid("Enter a line amount.".into()));
        }
        total = total
            .checked_add(row.amount)
            .ok_or_else(|| invalid("The proposal total is too large.".into()))?;
        items.push((name, row.amount));
    }
    if total <= 0 {
        return Err(invalid("Enter a valid amount.".into()));
    }
    Ok(items)
}

pub fn bearer(headers: &HeaderMap) -> Option<String> {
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

pub fn uuid_id(raw: &str) -> Option<String> {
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

pub fn unauthorized() -> Failure {
    Failure::new(
        401,
        ErrorBody {
            error: "unauthorized".into(),
            message: "Sign in to continue.".into(),
        },
    )
}

pub fn cannot_view() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".into(),
            message: "You cannot view proposals.".into(),
        },
    )
}

pub fn cannot_change() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change proposals.".into(),
        },
    )
}

pub fn cannot_approve() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".into(),
            message: "You cannot approve proposals.".into(),
        },
    )
}

pub fn not_found() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Proposal not found.".into(),
        },
    )
}

impl Stored {
    pub(crate) fn clone(&self) -> Self {
        Self {
            status: self.status.clone(),
            currency: self.currency.clone(),
            price: self.price,
            discount_pct: self.discount_pct,
            title: self.title.clone(),
            template: self.template.clone(),
            signature: self.signature.clone(),
            version_id: self.version_id.clone(),
            is_locked: self.is_locked,
        }
    }
}

// ---------------------------------------------------------------------------
// Lead profile proposal: GET/PUT /api/leads/{id}/proposal
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct LeadProposalIn {
    #[serde(default)]
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) template: String,
    #[serde(default)]
    pub(crate) currency: String,
    /// Amount in minor units (for example centavos).
    #[serde(default)]
    pub(crate) price: i64,
    #[serde(default)]
    pub(crate) discount_pct: u32,
    #[serde(default)]
    pub(crate) summary: String,
    /// True saves the proposal and submits it for internal approval.
    #[serde(default)]
    pub(crate) submit: bool,
    /// True saves only the summary / notes and keeps the proposal's status.
    #[serde(default)]
    pub(crate) notes_only: bool,
}

#[derive(serde::Serialize)]
pub struct LeadProposalBody {
    pub(crate) id: String,
    pub(crate) proposal_no: String,
    pub(crate) lead_id: String,
    pub(crate) client_id: String,
    pub(crate) title: String,
    pub(crate) template: String,
    /// UI status: draft, pending, approved, sent, viewed, revision, confirmed, rejected, expired.
    pub(crate) status: String,
    pub(crate) currency: String,
    pub(crate) price: i64,
    pub(crate) discount_pct: i32,
    pub(crate) summary: String,
    pub(crate) approvals_needed: u8,
    pub(crate) approvals_done: i64,
    pub(crate) updated_at: String,
}

pub fn lead_not_found() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Lead not found.".into(),
        },
    )
}

pub fn summary_text(raw: &str) -> Result<String, Failure> {
    let value = raw.trim();
    if value.chars().count() > 4000 {
        return Err(invalid("Summary must be 4000 characters or fewer.".into()));
    }
    Ok(value.to_owned())
}

// ---------------------------------------------------------------------------
// Admin e-signature (countersignature) on a proposal
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct StaffSignRequest {
    #[serde(default)]
    pub(crate) signer_name: String,
    #[serde(default)]
    pub(crate) signature_data: Option<String>,
    #[serde(default)]
    pub(crate) consent_accepted: bool,
}
