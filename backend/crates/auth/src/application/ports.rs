use shared_kernel::{OffsetDateTime, StaffId, Uuid};

use crate::domain::{ActiveSession, Audience};

pub(crate) struct AccessTokenClaims {
    pub(crate) staff_id: StaffId,
    pub(crate) audience: Audience,
    pub(crate) email: String,
    pub(crate) role: String,
    pub(crate) department_id: Option<Uuid>,
    pub(crate) branch_id: Option<Uuid>,
    pub(crate) issued_at: OffsetDateTime,
    pub(crate) expires_at: OffsetDateTime,
}

pub(crate) struct RefreshToken {
    pub(crate) token: String,
    pub(crate) hash: String,
}

#[derive(Debug)]
pub(crate) struct TokenError;

pub(crate) trait PasswordVerifier: Send + Sync {
    fn verify(
        &self,
        password: String,
        encoded_hash: String,
    ) -> impl std::future::Future<Output = bool> + Send;

    /// Hash used when the email is unknown, so the Argon2 work still runs.
    fn dummy_encoded_hash(&self) -> String;
}

pub(crate) trait AccessTokenIssuer: Send + Sync {
    fn issue(&self, claims: &AccessTokenClaims) -> Result<String, TokenError>;

    fn issue_refresh(&self) -> RefreshToken;

    fn hash_refresh(&self, token: &str) -> String;
}

/// Hot index of refresh-token hashes. A miss is not an error; Postgres is the record.
pub(crate) trait SessionIndex: Send + Sync {
    fn get(&self, hash: &str) -> impl std::future::Future<Output = Option<ActiveSession>> + Send;

    fn put(
        &self,
        hash: &str,
        session: &ActiveSession,
    ) -> impl std::future::Future<Output = ()> + Send;

    fn replace(
        &self,
        old_hash: &str,
        new_hash: &str,
        session: &ActiveSession,
    ) -> impl std::future::Future<Output = ()> + Send;

    fn forget(
        &self,
        hash: &str,
        staff_id: Option<StaffId>,
    ) -> impl std::future::Future<Output = ()> + Send;
}
