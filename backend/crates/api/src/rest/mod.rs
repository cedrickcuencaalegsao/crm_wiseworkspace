mod audit;
mod auth;
mod calendar;
mod leads;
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
            .merge(crate::graphql::routes())
            .merge(crate::sse::routes())
            .merge(crate::websocket::routes())
            .nest("/auth", auth::routes())
            .nest("/audit", audit::routes())
            .nest("/leads", leads::routes())
            .nest("/clients", leads::client_routes())
            .nest("/calendar", calendar::routes()),
    )
}
