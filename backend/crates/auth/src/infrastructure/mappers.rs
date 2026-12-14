use shared_kernel::{OffsetDateTime, StaffId, Uuid};
use sqlx::FromRow;

use crate::domain::{AccountStatus, Assignment, Email, RepositoryError, StaffAccount};

#[derive(FromRow)]
pub(crate) struct StaffRow {
    id: Uuid,
    email: String,
    password_hash: String,
    first_name: String,
    last_name: String,
    status: String,
    mfa_enabled: bool,
    failed_login_count: i32,
    locked_until: Option<OffsetDateTime>,
    last_login_at: Option<OffsetDateTime>,
    department_id: Option<Uuid>,
    branch_id: Option<Uuid>,
    is_primary: Option<bool>,
    role_code: Option<String>,
}

pub(crate) fn map_staff_rows(rows: Vec<StaffRow>) -> Result<Option<StaffAccount>, RepositoryError> {
    let Some(first) = rows.first() else {
        return Ok(None);
    };

    let id = first.id;
    let email_raw = first.email.clone();
    let password_hash = first.password_hash.clone();
    let first_name = first.first_name.clone();
    let last_name = first.last_name.clone();
    let status_raw = first.status.clone();
    let mfa_enabled = first.mfa_enabled;
    let failed_login_count = first.failed_login_count;
    let locked_until = first.locked_until;
    let last_login_at = first.last_login_at;

    let status = AccountStatus::from_db(&status_raw).ok_or_else(|| {
        tracing::error!(status = %status_raw, "staff account has an unknown status");
        RepositoryError
    })?;
    let email = Email::parse(&email_raw).map_err(|_| {
        tracing::error!("staff account email is empty");
        RepositoryError
    })?;

    let mut assignments = Vec::new();
    for row in &rows {
        let (Some(department_id), Some(branch_id), Some(role_code)) =
            (row.department_id, row.branch_id, row.role_code.clone())
        else {
            continue;
        };
        assignments.push(Assignment {
            role_code,
            department_id,
            branch_id,
            is_primary: row.is_primary.unwrap_or(false),
        });
    }

    Ok(Some(StaffAccount::restore(
        StaffId::new(id),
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
    )))
}
