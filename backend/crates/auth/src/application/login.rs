use std::net::IpAddr;

use shared_kernel::Clock;

use super::dto::{LoginResponse, StaffProfile};
use super::ports::{AccessTokenClaims, AccessTokenIssuer, PasswordVerifier};
use crate::domain::{
    Email, LoginRejection, NewSession, StaffAccountRepository, ACCESS_TOKEN_TTL, REFRESH_TOKEN_TTL,
};

pub struct LoginCommand {
    pub email: String,
    pub password: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

impl LoginCommand {
    pub fn from_parts(
        email: Option<String>,
        password: Option<String>,
        forwarded_for: Option<&str>,
        peer_ip: IpAddr,
        user_agent: Option<&str>,
    ) -> Self {
        Self {
            email: email.unwrap_or_default(),
            password: password.unwrap_or_default(),
            ip_address: client_ip(forwarded_for, peer_ip),
            user_agent: user_agent.and_then(normalize_user_agent),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoginFailure {
    MissingCredentials,
    InvalidCredentials,
    AccountInactive,
    AccountLocked,
    MfaRequired,
    Unexpected,
}

impl LoginFailure {
    pub fn status_code(&self) -> u16 {
        match self {
            Self::MissingCredentials => 422,
            Self::InvalidCredentials => 401,
            Self::AccountInactive | Self::AccountLocked | Self::MfaRequired => 403,
            Self::Unexpected => 500,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::MissingCredentials => "missing_credentials",
            Self::InvalidCredentials => "invalid_credentials",
            Self::AccountInactive => "account_inactive",
            Self::AccountLocked => "account_locked",
            Self::MfaRequired => "mfa_required",
            Self::Unexpected => "internal_error",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::MissingCredentials => "Email and password are required.",
            Self::InvalidCredentials => "Email or password is incorrect.",
            Self::AccountInactive => "This account cannot sign in.",
            Self::AccountLocked => "This account is temporarily locked.",
            Self::MfaRequired => "Multi-factor authentication is required.",
            Self::Unexpected => "Something went wrong.",
        }
    }
}

fn client_ip(forwarded_for: Option<&str>, peer_ip: IpAddr) -> Option<String> {
    if let Some(forwarded) = forwarded_for {
        if let Some(first) = forwarded.split(',').next() {
            let candidate = first.trim();
            if candidate.parse::<IpAddr>().is_ok() {
                return Some(candidate.to_owned());
            }
        }
    }
    Some(peer_ip.to_string())
}

fn normalize_user_agent(agent: &str) -> Option<String> {
    let agent = agent.trim();
    if agent.is_empty() {
        return None;
    }
    let mut agent = agent.to_owned();
    const MAX_LEN: usize = 1024;
    if agent.len() > MAX_LEN {
        agent.truncate(MAX_LEN);
    }
    Some(agent)
}

pub(crate) struct LoginHandler<R, P, T, C> {
    repo: R,
    passwords: P,
    tokens: T,
    clock: C,
}

impl<R, P, T, C> LoginHandler<R, P, T, C>
where
    R: StaffAccountRepository,
    P: PasswordVerifier,
    T: AccessTokenIssuer,
    C: Clock,
{
    pub fn new(repo: R, passwords: P, tokens: T, clock: C) -> Self {
        Self {
            repo,
            passwords,
            tokens,
            clock,
        }
    }

    pub async fn handle(&self, command: LoginCommand) -> Result<LoginResponse, LoginFailure> {
        let LoginCommand {
            email,
            password,
            ip_address,
            user_agent,
        } = command;

        if email.trim().is_empty() || password.is_empty() {
            return Err(LoginFailure::MissingCredentials);
        }

        let email = match Email::parse(&email) {
            Ok(email) => email,
            Err(_) => return Err(LoginFailure::MissingCredentials),
        };
        let now = self.clock.now();

        let Some(mut account) = self
            .repo
            .find_by_email(&email)
            .await
            .map_err(|_| LoginFailure::Unexpected)?
        else {
            let _matched = self
                .passwords
                .verify(password, self.passwords.dummy_encoded_hash())
                .await;
            return Err(LoginFailure::InvalidCredentials);
        };

        let password_matches = self
            .passwords
            .verify(password, account.password_hash().to_owned())
            .await;

        match account.authenticate(password_matches, now) {
            Ok(authenticated) => {
                let audience = authenticated.audience;
                let department_id = authenticated.department_id;
                let branch_id = authenticated.branch_id;
                let refresh = self.tokens.issue_refresh();
                let access_token = self
                    .tokens
                    .issue(&AccessTokenClaims {
                        staff_id: account.id(),
                        audience,
                        email: account.email().as_str().to_owned(),
                        role: authenticated.role,
                        department_id,
                        branch_id,
                        issued_at: now,
                        expires_at: now + ACCESS_TOKEN_TTL,
                    })
                    .map_err(|_| LoginFailure::Unexpected)?;
                let session = NewSession {
                    staff_id: account.id(),
                    refresh_token_hash: refresh.hash,
                    active_department_id: department_id,
                    ip_address,
                    user_agent,
                    expires_at: now + REFRESH_TOKEN_TTL,
                };
                self.repo
                    .save_successful_login(&account, &session)
                    .await
                    .map_err(|_| LoginFailure::Unexpected)?;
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
                        audience,
                        account.assignments(),
                    ),
                })
            }
            Err(LoginRejection::InvalidCredentials) => {
                self.repo
                    .save_failed_attempt(&account)
                    .await
                    .map_err(|_| LoginFailure::Unexpected)?;
                Err(LoginFailure::InvalidCredentials)
            }
            Err(LoginRejection::Inactive) => Err(LoginFailure::AccountInactive),
            Err(LoginRejection::Locked { .. }) => Err(LoginFailure::AccountLocked),
            Err(LoginRejection::MfaRequired) => Err(LoginFailure::MfaRequired),
        }
    }
}
