pub use crate::domain::countries_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;


use leads::application::leads::{authorize, unexpected};

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct CountryRow {
    id: String,
    iso2: String,
    name: String,
    dial_code: String,
    is_destination: bool,
    /// Destination country with at least one active school.
    student_available: bool,
}

/// Active countries from the masterlist, with their dial codes.
/// `?inquiry=student` returns only destinations available for student inquiries.
pub async fn list(
    state: &ApiState,
    headers: HeaderMap,
    query: CountryQuery,
) -> Result<Vec<CountryRow>, Failure> {
    authorize(state, &headers).await?;
    let student = query.inquiry.trim().eq_ignore_ascii_case("student");
    let rows = crate::infrastructure::countries_queries::countries_1(&state.db, student).await
    .map_err(|error| {
        tracing::error!(%error, "country list failed");
        unexpected()
    })?;
    Ok(rows)
}
