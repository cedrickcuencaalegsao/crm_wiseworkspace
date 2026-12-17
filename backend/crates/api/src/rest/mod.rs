mod audit;
mod auth;
mod calendar;
mod events;
mod invoices;
mod leads;
mod partners;
mod payments;
mod proposals;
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
            .nest("/marketing-events", events::routes())
            .nest("/partners", partners::routes())
            .nest("/clients", leads::client_routes())
            .nest("/proposals", proposals::routes())
            .nest("/invoices", invoices::routes())
            .nest("/payments", payments::routes())
            .nest("/calendar", calendar::routes()),
    )
}
