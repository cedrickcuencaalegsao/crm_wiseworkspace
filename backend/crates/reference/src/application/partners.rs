pub use crate::domain::partners_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;


use leads::application::leads::{authorize, invalid, unexpected};

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct PartnerRow {
    id: String,
    kind: String,
    name: String,
    city: String,
    country_id: String,
}

pub async fn list(
    state: &ApiState,
    headers: HeaderMap,
    query: PartnerQuery,
) -> Result<Vec<PartnerRow>, Failure> {
    authorize(state, &headers).await?;
    let kind = query.kind.trim();
    if kind != "school" && kind != "company" {
        return Err(invalid("Partner kind must be school or company.".into()));
    }
    let q = query
        .q
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let rows = crate::infrastructure::partners_queries::partners_1(&state.db, kind, &q).await
    .map_err(|error| {
        tracing::error!(%error, "partner search failed");
        unexpected()
    })?;
    Ok(rows)
}
