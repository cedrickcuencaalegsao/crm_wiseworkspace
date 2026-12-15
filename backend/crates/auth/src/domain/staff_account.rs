use shared_kernel::{Duration, OffsetDateTime, StaffId, Uuid};

use super::values::{AccountStatus, Assignment, Audience, Email};

/// Wrong passwords in a row before `locked_until` is set. The schema stores the count; it does not set the limit.
pub(crate) const MAX_FAILED_ATTEMPTS: i32 = 5;
pub(crate) const LOCKOUT_DURATION: Duration = Duration::minutes(15);
pub(crate) const ACCESS_TOKEN_TTL: Duration = Duration::minutes(15);
pub(crate) const REFRESH_TOKEN_TTL: Duration = Duration::days(14);

#[derive(Debug)]
pub(crate) struct AuthenticatedStaff {
    pub(crate) audience: Audience,
    pub(crate) role: String,
    pub(crate) department_id: Option<Uuid>,
    pub(crate) branch_id: Option<Uuid>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LoginRejection {
    Inactive,
    Locked { until: OffsetDateTime },
    MfaRequired,
    InvalidCredentials,
}

/// Staff account aggregate. A successful login also records one session, in the same transaction.
pub(crate) struct StaffAccount {
    id: StaffId,
    email: Email,
    password_hash: String,
    first_name: String,
    last_name: String,
    status: AccountStatus,
    mfa_enabled: bool,
    failed_login_count: i32,
    locked_until: Option<OffsetDateTime>,
    last_login_at: Option<OffsetDateTime>,
    assignments: Vec<Assignment>,
}

impl StaffAccount {
    pub(crate) fn restore(
        id: StaffId,
        email: Email,
        password_hash: String,
        first_name: String,
        last_name: String,
        status: AccountStatus,
        mfa_enabled: bool,
        failed_login_count: i32,
        locked_until: Option<OffsetDateTime>,
        last_login_at: Option<OffsetDateTime>,
        assignments: Vec<Assignment>,
    ) -> Self {
        Self {
            id,
            email,
            password_hash,
            first_name,
            last_name,
            status,
            mfa_enabled,
            failed_login_count,
            locked_until,
            last_login_at,
            assignments,
        }
    }

    pub(crate) fn id(&self) -> StaffId {
        self.id
    }

    pub(crate) fn email(&self) -> &Email {
        &self.email
    }

    pub(crate) fn password_hash(&self) -> &str {
        &self.password_hash
    }

    pub(crate) fn first_name(&self) -> &str {
        &self.first_name
    }

    pub(crate) fn last_name(&self) -> &str {
        &self.last_name
    }

    pub(crate) fn failed_login_count(&self) -> i32 {
        self.failed_login_count
    }

    pub(crate) fn locked_until(&self) -> Option<OffsetDateTime> {
        self.locked_until
    }

    pub(crate) fn last_login_at(&self) -> Option<OffsetDateTime> {
        self.last_login_at
    }

    pub(crate) fn assignments(&self) -> &[Assignment] {
        &self.assignments
    }

    /// Decides the login. `password_matches` is computed outside the domain so this type stays free of Argon2.
    pub(crate) fn authenticate(
        &mut self,
        password_matches: bool,
        now: OffsetDateTime,
    ) -> Result<AuthenticatedStaff, LoginRejection> {
        if let Some(until) = self.locked_until {
            if until > now {
                return Err(LoginRejection::Locked { until });
            }
        }

        if self.status != AccountStatus::Active {
            return Err(LoginRejection::Inactive);
        }

        if !password_matches {
            // An expired lock starts a fresh run of attempts.
            if self.locked_until.is_some_and(|until| until <= now) {
                self.failed_login_count = 0;
                self.locked_until = None;
            }
            self.failed_login_count = self.failed_login_count.saturating_add(1);
            if self.failed_login_count >= MAX_FAILED_ATTEMPTS {
                self.locked_until = Some(now + LOCKOUT_DURATION);
            }
            return Err(LoginRejection::InvalidCredentials);
        }

        if self.mfa_enabled {
            return Err(LoginRejection::MfaRequired);
        }

        self.failed_login_count = 0;
        self.locked_until = None;
        self.last_login_at = Some(now);
        Ok(self.authenticated_view())
    }

    /// A refresh keeps the session when the account is active and not locked.
    /// It does not check the password or MFA again.
    pub(crate) fn can_continue_session(
        &self,
        now: OffsetDateTime,
    ) -> Result<AuthenticatedStaff, LoginRejection> {
        if let Some(until) = self.locked_until {
            if until > now {
                return Err(LoginRejection::Locked { until });
            }
        }
        if self.status != AccountStatus::Active {
            return Err(LoginRejection::Inactive);
        }
        Ok(self.authenticated_view())
    }

    fn primary_assignment(&self) -> Option<&Assignment> {
        self.assignments
            .iter()
            .find(|assignment| assignment.is_primary)
    }

    fn authenticated_view(&self) -> AuthenticatedStaff {
        let primary = self.primary_assignment();
        let audience = match primary {
            Some(assignment) if assignment.role_code.eq_ignore_ascii_case("admin") => {
                Audience::Admin
            }
            _ => Audience::Staff,
        };
        AuthenticatedStaff {
            audience,
            role: primary
                .map(|assignment| assignment.role_code.clone())
                .unwrap_or_default(),
            department_id: primary.map(|assignment| assignment.department_id),
            branch_id: primary.map(|assignment| assignment.branch_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::values::{AccountStatus, Assignment, Audience, Email};
    use super::{LoginRejection, StaffAccount, LOCKOUT_DURATION};
    use shared_kernel::{OffsetDateTime, StaffId, Uuid};

    fn now() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_700_000_000).unwrap()
    }

    fn account(
        status: AccountStatus,
        mfa_enabled: bool,
        failed_login_count: i32,
        locked_until: Option<OffsetDateTime>,
        role_code: &str,
    ) -> StaffAccount {
        StaffAccount::restore(
            StaffId::new(Uuid::from_u128(1)),
            Email::parse("person@wizeworkspace.local").unwrap(),
            "hash".to_owned(),
            "Elena".to_owned(),
            "Cruz".to_owned(),
            status,
            mfa_enabled,
            failed_login_count,
            locked_until,
            None,
            vec![Assignment {
                role_code: role_code.to_owned(),
                department_id: Uuid::from_u128(2),
                branch_id: Uuid::from_u128(3),
                is_primary: true,
            }],
        )
    }

    #[test]
    fn successful_login_clears_failures_and_sets_last_login() {
        let now = now();
        let mut account = account(
            AccountStatus::Active,
            false,
            3,
            Some(now - LOCKOUT_DURATION),
            "case_officer",
        );

        let authenticated = account.authenticate(true, now).unwrap();

        assert_eq!(authenticated.audience, Audience::Staff);
        assert_eq!(account.failed_login_count(), 0);
        assert_eq!(account.locked_until(), None);
        assert_eq!(account.last_login_at(), Some(now));
    }

    #[test]
    fn wrong_password_increments_the_failure_count() {
        let now = now();
        let mut account = account(AccountStatus::Active, false, 0, None, "case_officer");

        let rejection = account.authenticate(false, now).unwrap_err();

        assert_eq!(rejection, LoginRejection::InvalidCredentials);
        assert_eq!(account.failed_login_count(), 1);
        assert_eq!(account.locked_until(), None);
        assert_eq!(account.last_login_at(), None);
    }

    #[test]
    fn fifth_failure_locks_the_account() {
        let now = now();
        let mut account = account(AccountStatus::Active, false, 4, None, "case_officer");

        let rejection = account.authenticate(false, now).unwrap_err();

        assert_eq!(rejection, LoginRejection::InvalidCredentials);
        assert_eq!(account.failed_login_count(), 5);
        assert_eq!(account.locked_until(), Some(now + LOCKOUT_DURATION));
    }

    #[test]
    fn existing_lock_rejects_without_counting() {
        let now = now();
        let until = now + LOCKOUT_DURATION;
        let mut account = account(AccountStatus::Active, false, 5, Some(until), "case_officer");

        let rejection = account.authenticate(true, now).unwrap_err();

        assert_eq!(rejection, LoginRejection::Locked { until });
        assert_eq!(account.failed_login_count(), 5);
        assert_eq!(account.locked_until(), Some(until));
        assert_eq!(account.last_login_at(), None);
    }

    #[test]
    fn expired_lock_starts_a_fresh_failure_count() {
        let now = now();
        let mut account = account(
            AccountStatus::Active,
            false,
            5,
            Some(now - LOCKOUT_DURATION),
            "case_officer",
        );

        let rejection = account.authenticate(false, now).unwrap_err();

        assert_eq!(rejection, LoginRejection::InvalidCredentials);
        assert_eq!(account.failed_login_count(), 1);
        assert_eq!(account.locked_until(), None);
    }

    #[test]
    fn inactive_accounts_cannot_sign_in() {
        let now = now();
        for status in [AccountStatus::Invited, AccountStatus::Suspended] {
            let mut account = account(status, false, 1, None, "case_officer");
            assert_eq!(
                account.authenticate(true, now).unwrap_err(),
                LoginRejection::Inactive
            );
            assert_eq!(account.failed_login_count(), 1);
            assert_eq!(account.last_login_at(), None);
        }
    }

    #[test]
    fn mfa_required_does_not_open_a_session() {
        let now = now();
        let mut account = account(AccountStatus::Active, true, 2, None, "admin");

        let rejection = account.authenticate(true, now).unwrap_err();

        assert_eq!(rejection, LoginRejection::MfaRequired);
        assert_eq!(account.failed_login_count(), 2);
        assert_eq!(account.last_login_at(), None);
        assert_eq!(account.locked_until(), None);
    }

    #[test]
    fn refresh_keeps_an_active_session_without_a_password() {
        let now = now();
        let account = account(AccountStatus::Active, true, 2, None, "admin");

        let view = account.can_continue_session(now).unwrap();

        assert_eq!(view.audience, Audience::Admin);
        assert_eq!(view.role, "admin");
        assert_eq!(account.failed_login_count(), 2);
        assert_eq!(account.last_login_at(), None);
    }

    #[test]
    fn refresh_rejects_a_locked_or_inactive_account() {
        let now = now();
        let locked = account(
            AccountStatus::Active,
            false,
            5,
            Some(now + LOCKOUT_DURATION),
            "case_officer",
        );
        assert!(matches!(
            locked.can_continue_session(now),
            Err(LoginRejection::Locked { .. })
        ));

        let suspended = account(AccountStatus::Suspended, false, 0, None, "case_officer");
        assert_eq!(
            suspended.can_continue_session(now).unwrap_err(),
            LoginRejection::Inactive
        );
    }

    #[test]
    fn audience_follows_the_primary_role() {
        let now = now();
        let mut admin = account(AccountStatus::Active, false, 0, None, "admin");
        let mut staff = account(AccountStatus::Active, false, 0, None, "marketing_officer");

        assert_eq!(
            admin.authenticate(true, now).unwrap().audience,
            Audience::Admin
        );
        assert_eq!(
            staff.authenticate(true, now).unwrap().audience,
            Audience::Staff
        );
    }
}
