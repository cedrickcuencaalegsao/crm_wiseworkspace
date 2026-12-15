use shared_kernel::Clock;

use super::dto::{LoginResponse, StaffProfile};
use super::ports::{AccessTokenClaims, AccessTokenIssuer, SessionIndex};
use crate::domain::{
    ActiveSession, LoginRejection, StaffAccountRepository, ACCESS_TOKEN_TTL, REFRESH_TOKEN_TTL,
};

#[derive(Debug, PartialEq, Eq)]
pub enum SessionFailure {
    Rejected,
    Inactive,
    Locked,
    Unexpected,
}

impl SessionFailure {
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Rejected => 401,
            Self::Inactive | Self::Locked => 403,
            Self::Unexpected => 500,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Rejected => "invalid_session",
            Self::Inactive => "account_inactive",
            Self::Locked => "account_locked",
            Self::Unexpected => "internal_error",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::Rejected => "This session is no longer valid.",
            Self::Inactive => "This account cannot sign in.",
            Self::Locked => "This account is temporarily locked.",
            Self::Unexpected => "Something went wrong.",
        }
    }
}

pub(crate) struct SessionHandler<'a, R, T, I, C> {
    repo: &'a R,
    tokens: &'a T,
    index: &'a I,
    clock: C,
}

impl<'a, R, T, I, C> SessionHandler<'a, R, T, I, C>
where
    R: StaffAccountRepository,
    T: AccessTokenIssuer,
    I: SessionIndex,
    C: Clock,
{
    pub(crate) fn new(repo: &'a R, tokens: &'a T, index: &'a I, clock: C) -> Self {
        Self {
            repo,
            tokens,
            index,
            clock,
        }
    }

    pub(crate) async fn refresh(
        &self,
        refresh_token: String,
    ) -> Result<LoginResponse, SessionFailure> {
        let refresh_token = refresh_token.trim().to_owned();
        if refresh_token.is_empty() {
            return Err(SessionFailure::Rejected);
        }
        let hash = self.tokens.hash_refresh(&refresh_token);
        let now = self.clock.now();

        let session = if let Some(session) = self.index.get(&hash).await {
            session
        } else {
            match self.repo.find_active_session(&hash, now).await {
                Ok(Some(session)) => {
                    self.index.put(&hash, &session).await;
                    session
                }
                Ok(None) => return Err(SessionFailure::Rejected),
                Err(_) => return Err(SessionFailure::Unexpected),
            }
        };

        let account = match self.repo.find_by_id(session.staff_id).await {
            Ok(Some(account)) => account,
            Ok(None) => {
                self.revoke(&hash, Some(session.staff_id), now).await?;
                return Err(SessionFailure::Rejected);
            }
            Err(_) => return Err(SessionFailure::Unexpected),
        };

        let authenticated = match account.can_continue_session(now) {
            Ok(view) => view,
            Err(LoginRejection::Inactive) => {
                self.revoke(&hash, Some(session.staff_id), now).await?;
                return Err(SessionFailure::Inactive);
            }
            Err(LoginRejection::Locked { .. }) => {
                self.revoke(&hash, Some(session.staff_id), now).await?;
                return Err(SessionFailure::Locked);
            }
            Err(_) => {
                self.revoke(&hash, Some(session.staff_id), now).await?;
                return Err(SessionFailure::Rejected);
            }
        };

        let refresh = self.tokens.issue_refresh();
        let access_token = self
            .tokens
            .issue(&AccessTokenClaims {
                staff_id: account.id(),
                audience: authenticated.audience,
                email: account.email().as_str().to_owned(),
                role: authenticated.role,
                department_id: authenticated.department_id,
                branch_id: authenticated.branch_id,
                issued_at: now,
                expires_at: now + ACCESS_TOKEN_TTL,
            })
            .map_err(|_| SessionFailure::Unexpected)?;

        let rotated = self
            .repo
            .rotate_session(&hash, &refresh.hash, now + REFRESH_TOKEN_TTL, now)
            .await
            .map_err(|_| SessionFailure::Unexpected)?;
        if !rotated {
            self.index.forget(&hash, Some(session.staff_id)).await;
            return Err(SessionFailure::Rejected);
        }

        self.index
            .replace(
                &hash,
                &refresh.hash,
                &ActiveSession {
                    staff_id: session.staff_id,
                    active_department_id: session.active_department_id,
                },
            )
            .await;

        Ok(LoginResponse {
            access_token,
            token_type: "Bearer",
            expires_in: ACCESS_TOKEN_TTL.whole_seconds(),
            refresh_token: refresh.token,
            staff: StaffProfile::from_account(
                account.id().as_uuid(),
                account.email().as_str(),
                account.first_name(),
                account.last_name(),
                authenticated.audience,
                account.assignments(),
            ),
        })
    }

    pub(crate) async fn logout(&self, refresh_token: String) -> Result<(), SessionFailure> {
        let refresh_token = refresh_token.trim().to_owned();
        if refresh_token.is_empty() {
            return Ok(());
        }
        let hash = self.tokens.hash_refresh(&refresh_token);
        let now = self.clock.now();
        let staff_id = if let Some(session) = self.index.get(&hash).await {
            Some(session.staff_id)
        } else {
            match self.repo.find_active_session(&hash, now).await {
                Ok(session) => session.map(|session| session.staff_id),
                Err(_) => return Err(SessionFailure::Unexpected),
            }
        };
        self.revoke(&hash, staff_id, now).await
    }

    async fn revoke(
        &self,
        hash: &str,
        staff_id: Option<shared_kernel::StaffId>,
        now: shared_kernel::OffsetDateTime,
    ) -> Result<(), SessionFailure> {
        self.repo
            .revoke_session(hash, now)
            .await
            .map_err(|_| SessionFailure::Unexpected)?;
        self.index.forget(hash, staff_id).await;
        Ok(())
    }
}
