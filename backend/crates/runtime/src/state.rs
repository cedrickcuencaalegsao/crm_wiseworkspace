use redis::aio::ConnectionManager;
use sqlx::PgPool;

use platform::live::LiveHub;
use platform::staff_mail::StaffMailer;
use platform::StripeSettings;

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
    pub live: LiveHub,
    pub login: auth::StaffLogin,
    pub portal: auth::PortalAuth,
    /// SMTP sender for staff password-reset codes. None when [mail] is not configured.
    pub staff_mail: Option<StaffMailer>,
}
