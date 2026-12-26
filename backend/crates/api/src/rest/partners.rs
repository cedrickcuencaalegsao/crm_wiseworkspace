use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

use super::leads::{authorize, invalid, unexpected, ErrorBody};

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/", get(list))
}

#[derive(Deserialize)]
struct PartnerQuery {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    q: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct PartnerRow {
    id: String,
    kind: String,
    name: String,
    city: String,
    country_id: String,
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<PartnerQuery>,
) -> Result<Json<Vec<PartnerRow>>, (StatusCode, Json<ErrorBody>)> {
    authorize(&state, &headers).await?;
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
    let rows = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               kind,
               name,
               COALESCE(city, '') AS city,
               COALESCE(country_id::text, '') AS country_id
        FROM partner_institutions
        WHERE is_active
          AND kind = $1
          AND ($2 = '' OR name ILIKE '%' || $2 || '%' ESCAPE '\')
        ORDER BY name
        LIMIT 100
        "#,
    )
    .bind(kind)
    .bind(&q)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "partner search failed");
        unexpected()
    })?;
    Ok(Json(rows))
}
