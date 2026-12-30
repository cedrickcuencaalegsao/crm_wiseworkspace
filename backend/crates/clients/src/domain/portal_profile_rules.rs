//! Business rules and types that do not touch the database or HTTP.

use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct PortalActivityItem {
    pub(crate) id: String,
    /// stage_change | assignment | schedule | engagement | event | client_stage_change
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) detail: String,
    /// UTC, formatted like the staff lead activity list: YYYY-MM-DD HH24:MI:SS.
    pub(crate) occurred_at: String,
}

/// Mirrors the staff lead page helpers: blank values show as an em dash and
/// underscores become spaces.
pub fn shown(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.replace('_', " ")
    }
}

pub fn shown_time(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.trim_end_matches('Z').replace('T', " ")
    }
}

pub fn schedule_title(starts_at: &str, ends_at: &str) -> String {
    let start = shown_time(starts_at);
    let end = shown_time(ends_at);
    match (start.split_once(' '), end.split_once(' ')) {
        (Some((start_date, start_clock)), Some((end_date, end_clock)))
            if start_date == end_date =>
        {
            format!("{start_clock} – {end_clock}")
        }
        _ => format!("{start} – {end}"),
    }
}

pub fn stage_detail(reason: &str, changed_by: &str) -> String {
    if reason.trim().is_empty() {
        format!("Stage changed · by {}", shown(changed_by))
    } else {
        format!("{} · by {}", reason.trim(), shown(changed_by))
    }
}

// ---------------------------------------------------------------------------
// C.13 Preferences: language, currency, date format, phone region, timezone
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct UpdatePreferencesRequest {
    #[serde(default)]
    pub(crate) preferred_language: Option<String>,
    #[serde(default)]
    pub(crate) preferred_currency: Option<String>,
    #[serde(default)]
    pub(crate) date_format: Option<String>,
    #[serde(default)]
    pub(crate) phone_region: Option<String>,
    #[serde(default)]
    pub(crate) timezone: Option<String>,
    #[serde(default)]
    pub(crate) phone: Option<String>,
}

#[derive(Serialize)]
pub struct PreferencesBody {
    pub(crate) preferred_language: Option<String>,
    pub(crate) preferred_currency: Option<String>,
    pub(crate) date_format: String,
    pub(crate) phone_region: String,
    pub(crate) timezone: Option<String>,
    pub(crate) phone: Option<String>,
}

#[derive(Deserialize)]
pub struct SendMessageRequest {
    pub(crate) body: String,
}
