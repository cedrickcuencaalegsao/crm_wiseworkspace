use shared_kernel::{OffsetDateTime, StaffId, Uuid};
use sqlx::{FromRow, PgPool};

use crate::domain::{
    ActiveSession, Email, NewSession, RepositoryError, StaffAccount, StaffAccountRepository,
};

use super::mappers::{map_staff_rows, StaffRow};

const STAFF_BY_EMAIL: &str = "
SELECT
    u.id,
    u.email::text AS email,
    u.password_hash,
    u.first_name,
    u.last_name,
    u.status,
    u.mfa_enabled,
    u.failed_login_count,
    u.locked_until,
    u.last_login_at,
    a.department_id,
    a.branch_id,
    a.is_primary,
    r.code::text AS role_code
 FROM staff_users u
 LEFT JOIN staff_assignments a ON a.staff_id = u.id
 LEFT JOIN roles r ON r.id = a.role_id
 WHERE u.email = $1
";

const STAFF_BY_ID: &str = "
SELECT
    u.id,
    u.email::text AS email,
    u.password_hash,
    u.first_name,
    u.last_name,
    u.status,
    u.mfa_enabled,
    u.failed_login_count,
    u.locked_until,
    u.last_login_at,
    a.department_id,
    a.branch_id,
    a.is_primary,
    r.code::text AS role_code
 FROM staff_users u
 LEFT JOIN staff_assignments a ON a.staff_id = u.id
 LEFT JOIN roles r ON r.id = a.role_id
 WHERE u.id = $1
";

/// Runtime queries, same as the health check, so this crate compiles without `DATABASE_URL`.
#[derive(Clone)]
pub struct PgStaffRepository {
    pool: PgPool,
}

impl PgStaffRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl StaffAccountRepository for PgStaffRepository {
    async fn find_by_email(&self, email: &Email) -> Result<Option<StaffAccount>, RepositoryError> {
        let rows = sqlx::query_as::<_, StaffRow>(STAFF_BY_EMAIL)
            .bind(email.as_str())
            .fetch_all(&self.pool)
            .await
            .map_err(store_err)?;
        map_staff_rows(rows)
    }

    async fn find_by_id(&self, id: StaffId) -> Result<Option<StaffAccount>, RepositoryError> {
        let rows = sqlx::query_as::<_, StaffRow>(STAFF_BY_ID)
            .bind(id.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(store_err)?;
        map_staff_rows(rows)
    }

    async fn save_failed_attempt(&self, account: &StaffAccount) -> Result<(), RepositoryError> {
        let result = sqlx::query(
            "UPDATE staff_users
             SET failed_login_count = $2, locked_until = $3
             WHERE id = $1",
        )
        .bind(account.id().as_uuid())
        .bind(account.failed_login_count())
        .bind(account.locked_until())
        .execute(&self.pool)
        .await
        .map_err(store_err)?;

        if result.rows_affected() != 1 {
            tracing::error!("staff account disappeared while recording a failed login");
            return Err(RepositoryError);
        }
        Ok(())
    }

    async fn save_successful_login(
        &self,
        account: &StaffAccount,
        session: &NewSession,
    ) -> Result<(), RepositoryError> {
        let mut tx = self.pool.begin().await.map_err(store_err)?;

        let updated = sqlx::query(
            "UPDATE staff_users
             SET failed_login_count = $2, locked_until = $3, last_login_at = $4
             WHERE id = $1",
        )
        .bind(account.id().as_uuid())
        .bind(account.failed_login_count())
        .bind(account.locked_until())
        .bind(account.last_login_at())
        .execute(&mut *tx)
        .await
        .map_err(store_err)?;

        if updated.rows_affected() != 1 {
            tracing::error!("staff account disappeared during login");
            return Err(RepositoryError);
        }

        sqlx::query(
            "INSERT INTO staff_sessions (
                staff_id, refresh_token_hash, active_department_id, ip_address, user_agent, expires_at
             ) VALUES ($1, $2, $3, CAST(CAST($4 AS text) AS inet), $5, $6)",
        )
        .bind(session.staff_id.as_uuid())
        .bind(&session.refresh_token_hash)
        .bind(session.active_department_id)
        .bind(&session.ip_address)
        .bind(&session.user_agent)
        .bind(session.expires_at)
        .execute(&mut *tx)
        .await
        .map_err(store_err)?;

        tx.commit().await.map_err(store_err)?;
        Ok(())
    }

    async fn find_active_session(
        &self,
        refresh_token_hash: &str,
        now: OffsetDateTime,
    ) -> Result<Option<ActiveSession>, RepositoryError> {
        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT staff_id, active_department_id
             FROM staff_sessions
             WHERE refresh_token_hash = $1
               AND revoked_at IS NULL
               AND expires_at > $2",
        )
        .bind(refresh_token_hash)
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(row.map(SessionRow::into_session))
    }

    async fn rotate_session(
        &self,
        old_hash: &str,
        new_hash: &str,
        expires_at: OffsetDateTime,
        now: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        let result = sqlx::query(
            "UPDATE staff_sessions
             SET refresh_token_hash = $2, expires_at = $3
             WHERE refresh_token_hash = $1
               AND revoked_at IS NULL
               AND expires_at > $4",
        )
        .bind(old_hash)
        .bind(new_hash)
        .bind(expires_at)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(result.rows_affected() == 1)
    }

    async fn revoke_session(
        &self,
        refresh_token_hash: &str,
        revoked_at: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query(
            "UPDATE staff_sessions
             SET revoked_at = $2
             WHERE refresh_token_hash = $1
               AND revoked_at IS NULL",
        )
        .bind(refresh_token_hash)
        .bind(revoked_at)
        .execute(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(())
    }
}

#[derive(FromRow)]
struct SessionRow {
    staff_id: Uuid,
    active_department_id: Option<Uuid>,
}

impl SessionRow {
    fn into_session(self) -> ActiveSession {
        ActiveSession {
            staff_id: StaffId::new(self.staff_id),
            active_department_id: self.active_department_id,
        }
    }
}

fn store_err(error: sqlx::Error) -> RepositoryError {
    tracing::error!(%error, "staff account store failed");
    RepositoryError
}
