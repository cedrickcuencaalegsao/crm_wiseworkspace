//! Business rules and types that do not touch the database or HTTP.

use http::HeaderMap;
use std::sync::OnceLock;
use sqlx::PgPool;
use async_graphql::{EmptyMutation, EmptySubscription, Schema, SimpleObject};

pub struct Ctx {
    pub(crate) db: PgPool,
    pub(crate) branch: Option<String>,
    pub(crate) staff_id: String,
}

pub struct QueryRoot;

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashCard {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) value: String,
    pub(crate) change: String,
    pub(crate) points: Vec<f64>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashSeries {
    pub(crate) name: String,
    pub(crate) points: Vec<f64>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashGroup {
    pub(crate) name: String,
    pub(crate) items: Vec<DashItem>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashItem {
    pub(crate) name: String,
    pub(crate) value: f64,
    pub(crate) points: Vec<f64>,
}

/// Sales board filters, applied in SQL before the per-stage limit.
pub struct BoardFilter {
    pub(crate) search: String,
    pub(crate) officer: String,
    pub(crate) chip: String,
}

impl BoardFilter {
    pub(crate) fn new(search: Option<String>, officer: Option<String>, chip: Option<String>) -> Self {
        Self {
            search: search.unwrap_or_default().trim().to_lowercase(),
            officer: officer.unwrap_or_default().trim().to_string(),
            chip: chip.unwrap_or_default().trim().to_lowercase(),
        }
    }
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashPerson {
    pub(crate) role: String,
    pub(crate) name: String,
    pub(crate) label: String,
    pub(crate) amount: f64,
    pub(crate) count: i32,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashRank {
    pub(crate) label: String,
    pub(crate) value: String,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
pub struct DashLink {
    pub(crate) label: String,
    pub(crate) count: i32,
    pub(crate) detail: String,
}

pub fn schema() -> &'static Schema<QueryRoot, EmptyMutation, EmptySubscription> {
    static SCHEMA: OnceLock<Schema<QueryRoot, EmptyMutation, EmptySubscription>> = OnceLock::new();
    SCHEMA.get_or_init(|| Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish())
}

pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(http::header::AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

pub struct LeadScope {
    pub(crate) branch: String,
    /// Admin, marketing managers, and sales managers see every lead in the
    /// branch. Officers see leads they captured and leads assigned to them.
    pub(crate) sees_all: bool,
}

pub fn card(
    id: &str,
    title: &str,
    value: String,
    current: f64,
    previous: f64,
    points: Vec<f64>,
) -> DashCard {
    DashCard {
        id: id.to_string(),
        title: title.to_string(),
        value,
        change: pct_change(current, previous),
        points,
    }
}

pub fn pct_change(current: f64, previous: f64) -> String {
    if previous == 0.0 {
        return if current == 0.0 {
            "0% from last month".to_string()
        } else {
            "+100% from last month".to_string()
        };
    }
    let pct = (current - previous) / previous * 100.0;
    format!("{pct:+.1}% from last month")
}

pub fn money_text(amount: f64) -> String {
    let sign = if amount < 0.0 { "-" } else { "" };
    let cents = (amount.abs() * 100.0).round() as u64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{sign}${grouped}.{:02}", cents % 100)
}

pub fn count_text(value: f64) -> String {
    format!("{:.0}", value)
}

pub fn rate_text(value: f64) -> String {
    format!("{value:.1}%")
}



/// One pass over every succeeded payment: monthly totals for this year,
/// the previous month for comparison, and the lifetime collected total.
pub struct PaymentYear {
    pub(crate) totals: Vec<f64>,
    pub(crate) averages: Vec<f64>,
    pub(crate) lifetime: f64,
    pub(crate) total_current: f64,
    pub(crate) total_previous: f64,
    pub(crate) avg_current: f64,
    pub(crate) avg_previous: f64,
    pub(crate) methods: DashGroup,
}

pub fn link(label: &str, count: f64, detail: &str) -> DashLink {
    DashLink {
        label: label.to_string(),
        count: count.round() as i32,
        detail: detail.to_string(),
    }
}
