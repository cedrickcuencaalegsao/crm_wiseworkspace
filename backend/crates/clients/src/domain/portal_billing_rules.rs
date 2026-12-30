//! Business rules and types that do not touch the database or HTTP.

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

pub type HmacSha256 = Hmac<Sha256>;

#[derive(Deserialize)]
pub struct CreateCheckoutRequest {
    pub(crate) invoice_id: String,
}

#[derive(Serialize)]
pub struct CreateCheckoutResponse {
    pub(crate) checkout_url: String,
    pub(crate) session_id: String,
}

#[derive(Serialize)]
pub struct WebhookAck {
    pub(crate) received: bool,
}

pub fn verify_stripe_signature(secret: &str, sig_header: &str, payload: &[u8]) -> bool {
    let mut timestamp: Option<&str> = None;
    let mut signatures: Vec<&str> = Vec::new();
    for part in sig_header.split(',') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        match k.trim() {
            "t" => timestamp = Some(v.trim()),
            "v1" => signatures.push(v.trim()),
            _ => {}
        }
    }
    let Some(ts) = timestamp else {
        return false;
    };
    if signatures.is_empty() {
        return false;
    }
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(ts.as_bytes());
    mac.update(b".");
    mac.update(payload);
    let expected = hex::encode(mac.finalize().into_bytes());
    signatures
        .iter()
        .any(|sig| constant_time_eq(sig.as_bytes(), expected.as_bytes()))
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Proposal sections a client can ask to revise.
pub const PROPOSAL_SECTIONS: [(&str, &str); 6] = [
    ("title", "Title"),
    ("service", "Service"),
    ("pricing", "Pricing"),
    ("summary", "Summary"),
    ("items", "Included Items"),
    ("milestones", "Payment Milestones"),
];

pub fn section_label(section: &str) -> Option<&'static str> {
    PROPOSAL_SECTIONS
        .iter()
        .find(|(key, _)| *key == section)
        .map(|(_, label)| *label)
}

/// First non-empty string among the given keys of a proposal version's content.
pub fn content_text(content: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|key| content.get(*key).and_then(|val| val.as_str()))
        .map(str::trim)
        .find(|text| !text.is_empty())
        .map(str::to_owned)
}

#[derive(Deserialize)]
pub struct AddProposalCommentRequest {
    pub(crate) body: String,
    #[serde(default)]
    pub(crate) request_revision: bool,
    /// Alias accepted from clients that send the column name instead.
    #[serde(default)]
    pub(crate) is_revision_request: bool,
    /// Optional proposal section the revision request is about.
    #[serde(default)]
    pub(crate) section: Option<String>,
}

#[derive(Serialize)]
pub struct ConfirmProposalResponse {
    pub(crate) id: String,
    pub(crate) status: String,
    pub(crate) accepted_at: String,
}

#[derive(Deserialize, Default)]
pub struct ConfirmProposalRequest {
    #[serde(default)]
    pub(crate) signer_name: String,
    #[serde(default)]
    pub(crate) signature_data: Option<String>,
    #[serde(default)]
    pub(crate) consent_accepted: bool,
}

#[derive(Deserialize)]
pub struct SignContractRequest {
    pub(crate) signer_name: String,
    #[serde(default)]
    pub(crate) signature_data: Option<String>,
    pub(crate) consent_accepted: bool,
}

#[derive(Serialize)]
pub struct SignContractResponse {
    pub(crate) contract_id: String,
    pub(crate) status: String,
    pub(crate) signed_at: String,
    pub(crate) signer_name: String,
    pub(crate) evidence_hash: String,
}
