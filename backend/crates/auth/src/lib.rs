pub mod application;
pub(crate) mod domain;
pub(crate) mod infrastructure;

use shared_kernel::SystemClock;

pub use application::{LoginCommand, LoginFailure, LoginResponse};

use infrastructure::{Argon2Verifier, JwtIssuer, PgStaffRepository};

/// Staff and admin login, wired to Postgres, Argon2, and the JWT signer.
pub struct StaffLogin {
    inner: application::LoginHandler<PgStaffRepository, Argon2Verifier, JwtIssuer, SystemClock>,
}

impl StaffLogin {
    pub fn new(pool: sqlx::PgPool, jwt_secret: String) -> Self {
        Self {
            inner: application::LoginHandler::new(
                PgStaffRepository::new(pool),
                Argon2Verifier,
                JwtIssuer::new(jwt_secret),
                SystemClock,
            ),
        }
    }

    pub async fn handle(&self, command: LoginCommand) -> Result<LoginResponse, LoginFailure> {
        self.inner.handle(command).await
    }
}
