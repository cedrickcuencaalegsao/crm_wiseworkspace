use super::session::NewSession;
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
}
