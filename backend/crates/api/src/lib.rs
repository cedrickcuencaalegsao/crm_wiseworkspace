pub mod graphql;
pub mod lead_scope;
pub mod middleware;
pub mod rest;
pub mod sse;
pub mod websocket;

pub use middleware::guard;
pub use rest::router;

use redis::aio::ConnectionManager;
use sqlx::PgPool;

// Everything here is either a connection or read-only config.
// No per-instance data, so any instance can be stopped or restarted at any time.
pub struct ApiState {
    pub app_name: String,
    pub instance: String,
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub live: sse::LiveHub,
    pub login: auth::StaffLogin,
}
