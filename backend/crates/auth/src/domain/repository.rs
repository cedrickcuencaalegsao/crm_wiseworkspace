use shared_kernel::{OffsetDateTime, StaffId};

use super::session::{ActiveSession, NewSession};
use super::staff_account::StaffAccount;
use super::values::Email;

#[derive(Debug)]
pub(crate) struct RepositoryError;

impl std::fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("staff account store failed")
    }
}

impl std::error::Error for RepositoryError {}

pub(crate) trait StaffAccountRepository: Send + Sync {
    async fn find_by_email(&self, email: &Email) -> Result<Option<StaffAccount>, RepositoryError>;

    async fn save_failed_attempt(&self, account: &StaffAccount) -> Result<(), RepositoryError>;

    async fn save_successful_login(
        &self,
        account: &StaffAccount,
        session: &NewSession,
    ) -> Result<(), RepositoryError>;

    async fn find_by_id(&self, id: StaffId) -> Result<Option<StaffAccount>, RepositoryError>;

    /// Open session whose refresh hash matches and whose expiry is still ahead of `now`.
    async fn find_active_session(
        &self,
        refresh_token_hash: &str,
        now: OffsetDateTime,
    ) -> Result<Option<ActiveSession>, RepositoryError>;

    /// One row wins. `false` means the hash was already rotated, revoked, or expired.
    async fn rotate_session(
        &self,
        old_hash: &str,
        new_hash: &str,
        expires_at: OffsetDateTime,
        now: OffsetDateTime,
    ) -> Result<bool, RepositoryError>;

    async fn revoke_session(
        &self,
        refresh_token_hash: &str,
        revoked_at: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}
