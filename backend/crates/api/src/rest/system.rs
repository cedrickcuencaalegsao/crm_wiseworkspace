use std::sync::Arc;

use axum::{extract::State, http::StatusCode, routing::get, Router};
use tracing::{error, info};

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/hello", get(hello))
        .route("/health", get(health))
}

/// The counter lives in Redis, so api1 and api2 share it.
async fn hello(State(s): State<Arc<ApiState>>) -> Result<String, StatusCode> {
    let mut redis = s.redis.clone();
    let hits: i64 = redis::cmd("INCR")
        .arg("hello:hits")
        .query_async(&mut redis)
        .await
        .map_err(|e| {
            error!(error = %e, "redis INCR failed");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    info!(instance = %s.instance, hits, "handling hello");
    Ok(format!(
        "Hello World from {} (served by {}, total hits across all instances: {})",
        s.app_name, s.instance, hits
    ))
}

/// Healthy only if both databases answer.
async fn health(State(s): State<Arc<ApiState>>) -> Result<&'static str, StatusCode> {
    sqlx::query("SELECT 1").execute(&s.db).await.map_err(|e| {
        error!(error = %e, "postgres health check failed");
        StatusCode::SERVICE_UNAVAILABLE
    })?;

    let mut redis = s.redis.clone();
    let _: String = redis::cmd("PING")
        .query_async(&mut redis)
        .await
        .map_err(|e| {
            error!(error = %e, "redis health check failed");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    Ok("ok")
}
