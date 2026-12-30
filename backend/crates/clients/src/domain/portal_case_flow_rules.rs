//! Business rules and types that do not touch the database or HTTP.

use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct NextAction {
    pub(crate) id: String,
    pub(crate) kind: String, // "document" | "proposal" | "contract" | "payment" | "message" | "reminder"
    pub(crate) priority: String, // "urgent" | "high" | "normal"
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) route: String,
    pub(crate) cta: String,
}

#[derive(Serialize)]
pub struct DashboardCounts {
    pub(crate) unread_updates: i64,
    pub(crate) pending_documents: i64,
    pub(crate) rejected_documents: i64,
    pub(crate) open_proposals: i64,
    pub(crate) unsigned_contracts: i64,
    pub(crate) unpaid_invoices: i64,
    pub(crate) active_applications: i64,
    pub(crate) active_visa_files: i64,
    pub(crate) upcoming_reminders: i64,
}

#[derive(Serialize)]
pub struct ReadReceipt {
    pub(crate) updated: u64,
}

#[derive(Deserialize)]
pub struct UploadDocumentRequest {
    pub(crate) document_type_id: String,
    pub(crate) file_name: String,
    #[serde(default)]
    pub(crate) mime_type: Option<String>,
    pub(crate) content_base64: String,
    #[serde(default)]
    pub(crate) expires_on: Option<String>,
    #[serde(default)]
    pub(crate) replaces_document_id: Option<String>,
}

pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("document").trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        "document.bin".to_owned()
    } else if trimmed.len() > 140 {
        trimmed[..140].to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn is_allowed_extension(file_name: &str) -> bool {
    let ext = file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "pdf" | "png" | "jpg" | "jpeg" | "webp" | "doc" | "docx" | "xls" | "xlsx" | "txt"
    )
}
