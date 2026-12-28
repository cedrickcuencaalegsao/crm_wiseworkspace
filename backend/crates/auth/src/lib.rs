pub mod application;
pub(crate) mod domain;
pub(crate) mod infrastructure;

use redis::aio::ConnectionManager;
use shared_kernel::{StaffId, SystemClock};

pub mod portal;

pub use application::{LoginCommand, LoginFailure, LoginResponse, SessionFailure};
pub use portal::{
    PortalAuth, PortalAuthError, PortalIdentity, PortalInvitePreview, PortalLoginResponse,
    PortalUserDto,
};

/// Staff member taken from a valid access token.
#[derive(Clone, Debug)]
pub struct AccessIdentity {
    pub staff_id: uuid::Uuid,
    pub audience: String,
    pub role: String,
    pub branch_id: Option<uuid::Uuid>,
}

use application::ports::{AccessTokenIssuer, SessionIndex};
use application::{LoginHandler, SessionHandler};
use domain::ActiveSession;
use infrastructure::{Argon2Verifier, JwtIssuer, PgStaffRepository, RedisSessionIndex};

/// Staff and admin login, refresh, and logout.
///
/// Postgres keeps the session row. Redis keeps the live refresh-token index.
pub struct StaffLogin {
    inner: LoginHandler<PgStaffRepository, Argon2Verifier, JwtIssuer, SystemClock>,
    repo: PgStaffRepository,
    tokens: JwtIssuer,
    sessions: RedisSessionIndex,
}

impl StaffLogin {
    pub fn new(pool: sqlx::PgPool, jwt_secret: String, redis: ConnectionManager) -> Self {
        let repo = PgStaffRepository::new(pool);
        let tokens = JwtIssuer::new(jwt_secret);
        let sessions = RedisSessionIndex::new(redis);
        Self {
            inner: LoginHandler::new(repo.clone(), Argon2Verifier, tokens.clone(), SystemClock),
            repo,
            tokens,
            sessions,
        }
    }

    pub async fn handle(&self, command: LoginCommand) -> Result<LoginResponse, LoginFailure> {
        let response = self.inner.handle(command).await?;
        let department = response
            .staff
            .assignments
            .iter()
            .find(|assignment| assignment.is_primary)
            .map(|assignment| assignment.department_id);
        self.sessions
            .put(
                &self.tokens.hash_refresh(&response.refresh_token),
                &ActiveSession {
                    staff_id: StaffId::new(response.staff.id),
                    active_department_id: department,
                },
            )
            .await;
        Ok(response)
    }

    pub async fn refresh(&self, refresh_token: String) -> Result<LoginResponse, SessionFailure> {
        SessionHandler::new(&self.repo, &self.tokens, &self.sessions, SystemClock)
            .refresh(refresh_token)
            .await
    }

    pub async fn logout(&self, refresh_token: String) -> Result<(), SessionFailure> {
        SessionHandler::new(&self.repo, &self.tokens, &self.sessions, SystemClock)
            .logout(refresh_token)
            .await
    }

    /// Accepts the bearer access token from login. A bad token is `Rejected`.
    pub fn verify_access(&self, token: &str) -> Result<AccessIdentity, SessionFailure> {
        let token = token.trim();
        if token.is_empty() {
            return Err(SessionFailure::Rejected);
        }
        self.tokens
            .verify_access(token)
            .map_err(|_| SessionFailure::Rejected)
    }
}
