pub mod graphql;
pub mod lead_scope;
pub mod middleware;
pub mod rest;
pub mod sse;
pub mod staff_mail;
pub mod websocket;

pub use middleware::guard;
pub use rest::router;

use redis::aio::ConnectionManager;
use sqlx::PgPool;

/// Optional Stripe settings passed from `config.toml`'s `[stripe]` section.
/// Deliberately has no `Debug` derive so keys cannot leak into logs.
#[derive(Clone, Default)]
pub struct StripeSettings {
    pub secret_key: Option<String>,
    pub publishable_key: Option<String>,
    pub webhook_secret: Option<String>,
    pub success_url: Option<String>,
    pub cancel_url: Option<String>,
}

impl StripeSettings {
    pub fn is_configured(&self) -> bool {
        self.secret_key
            .as_deref()
            .map(str::trim)
            .is_some_and(|k| !k.is_empty() && !k.starts_with("CHANGE_ME"))
    }
}

// Everything here is either a connection or read-only config.
// No per-instance data, so any instance can be stopped or restarted at any time.
pub struct ApiState {
    pub app_name: String,
    pub instance: String,
    pub public_base_url: String,
    pub upload_dir: String,
    pub stripe: StripeSettings,
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub live: sse::LiveHub,
    pub login: auth::StaffLogin,
    pub portal: auth::PortalAuth,
    /// SMTP sender for staff password-reset codes. None when [mail] is not configured.
    pub staff_mail: Option<staff_mail::StaffMailer>,
}
