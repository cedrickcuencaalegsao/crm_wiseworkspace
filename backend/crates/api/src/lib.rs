pub mod middleware;
pub mod rest;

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
    pub login: auth::StaffLogin,
}
