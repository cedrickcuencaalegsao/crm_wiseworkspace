mod auth;
mod system;

use std::sync::Arc;

use axum::Router;

use crate::ApiState;

/// Every HTTP route, grouped by category.
pub fn router() -> Router<Arc<ApiState>> {
    Router::new().nest(
        "/api",
        Router::new()
            .merge(system::routes())
            .nest("/auth", auth::routes()),
    )
}
