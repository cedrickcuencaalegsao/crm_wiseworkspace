use shared_kernel::{OffsetDateTime, StaffId, Uuid};

/// Live session looked up by refresh-token hash.
pub(crate) struct ActiveSession {
    pub(crate) staff_id: StaffId,
    pub(crate) active_department_id: Option<Uuid>,
}

/// Session row written on a successful login. The refresh token hash is opaque here.
pub(crate) struct NewSession {
    pub(crate) staff_id: StaffId,
    pub(crate) refresh_token_hash: String,
    pub(crate) active_department_id: Option<Uuid>,
    pub(crate) ip_address: Option<String>,
    pub(crate) user_agent: Option<String>,
    pub(crate) expires_at: OffsetDateTime,
}
