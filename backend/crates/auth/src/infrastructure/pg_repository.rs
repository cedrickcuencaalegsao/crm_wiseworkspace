use sqlx::PgPool;

use crate::domain::{Email, NewSession, RepositoryError, StaffAccount, StaffAccountRepository};

use super::mappers::{map_staff_rows, StaffRow};

/// Runtime queries, same as the health check, so this crate compiles without `DATABASE_URL`.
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
        let rows = sqlx::query_as::<_, StaffRow>(
            "SELECT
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
             WHERE u.email = $1",
        )
        .bind(email.as_str())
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
}

fn store_err(error: sqlx::Error) -> RepositoryError {
    tracing::error!(%error, "staff account store failed");
    RepositoryError
}
