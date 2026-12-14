use serde::Serialize;
use shared_kernel::Uuid;

use crate::domain::{Assignment, Audience};

#[derive(Serialize)]
pub struct LoginResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub refresh_token: String,
    pub staff: StaffProfile,
}

#[derive(Serialize)]
pub struct StaffProfile {
    pub id: Uuid,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub audience: &'static str,
    pub assignments: Vec<AssignmentProfile>,
}

#[derive(Serialize)]
pub struct AssignmentProfile {
    pub role: String,
    pub department_id: Uuid,
    pub branch_id: Uuid,
    pub is_primary: bool,
}

impl StaffProfile {
    pub(crate) fn from_account(
        id: Uuid,
        email: &str,
        first_name: &str,
        last_name: &str,
        audience: Audience,
        assignments: &[Assignment],
    ) -> Self {
        Self {
            id,
            email: email.to_owned(),
            first_name: first_name.to_owned(),
            last_name: last_name.to_owned(),
            audience: audience.as_str(),
            assignments: assignments
                .iter()
                .map(|assignment| AssignmentProfile {
                    role: assignment.role_code.clone(),
                    department_id: assignment.department_id,
                    branch_id: assignment.branch_id,
                    is_primary: assignment.is_primary,
                })
                .collect(),
        }
    }
}
