//! GraphQL endpoint (`POST /api/graphql`). The dashboard read models live in the `reporting` crate.

use std::sync::Arc;

use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
    Router,
};

use crate::ApiState;

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/graphql", post(graphql))
}

async fn graphql(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    request: GraphQLRequest,
) -> Result<GraphQLResponse, StatusCode> {
    reporting::infrastructure::graphql::graphql(&state, headers, request.into_inner())
        .await
        .map(GraphQLResponse::from)
        .map_err(|status| StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
}
