mod admin;
mod audit;
mod auth;
mod calendar;
mod client_management;
mod contracts;
mod countries;
mod events;
mod invoices;
pub(crate) mod leads;
mod lookups;
mod maintenance;
mod messaging;
mod partners;
mod payments;
mod portal;
mod proposals;
mod staff_recovery;
mod system;

pub use maintenance::maintenance_gate;

use std::sync::Arc;

use axum::Router;

use crate::ApiState;

/// Every HTTP route, grouped by category.
pub fn router() -> Router<Arc<ApiState>> {
    Router::new().nest(
        "/api",
        Router::new()
            .merge(system::routes())
            .merge(maintenance::routes())
            .merge(admin::routes())
            .merge(client_management::routes())
            .merge(messaging::routes())
            .merge(crate::graphql::routes())
            .merge(crate::sse::routes())
            .merge(crate::websocket::routes())
            .nest("/auth", auth::routes().merge(staff_recovery::routes()))
            .nest("/audit", audit::routes())
            .nest("/leads", leads::routes())
            .nest("/marketing-events", events::routes())
            .nest("/partners", partners::routes())
            .nest("/countries", countries::routes())
            .merge(lookups::routes())
            .nest("/clients", leads::client_routes())
            .nest("/proposals", proposals::routes())
            .nest("/contracts", contracts::routes())
            .nest("/invoices", invoices::routes())
            .nest("/payments", payments::routes())
            .nest("/portal", portal::routes())
            .nest("/webhooks", portal::webhook_routes())
            .nest("/calendar", calendar::routes()),
    )
}
