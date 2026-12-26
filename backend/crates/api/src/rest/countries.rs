use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

use super::leads::{authorize, unexpected, ErrorBody};

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/", get(list))
}

#[derive(Deserialize)]
struct CountryQuery {
    /// `student` keeps only destination countries that have an active school.
    #[serde(default)]
    inquiry: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct CountryRow {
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
async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CountryQuery>,
) -> Result<Json<Vec<CountryRow>>, (StatusCode, Json<ErrorBody>)> {
    authorize(&state, &headers).await?;
    let student = query.inquiry.trim().eq_ignore_ascii_case("student");
    let rows = sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.iso2::text AS iso2,
               c.name,
               COALESCE(c.dial_code, '') AS dial_code,
               c.is_destination,
               (c.is_destination AND EXISTS (
                  SELECT 1 FROM schools s WHERE s.country_id = c.id AND s.is_active
               )) AS student_available
        FROM countries c
        WHERE c.is_active
          AND (NOT $1 OR (c.is_destination AND EXISTS (
                SELECT 1 FROM schools s WHERE s.country_id = c.id AND s.is_active)))
        ORDER BY c.name
        "#,
    )
    .bind(student)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "country list failed");
        unexpected()
    })?;
    Ok(Json(rows))
}
