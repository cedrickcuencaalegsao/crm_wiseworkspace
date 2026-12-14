use uuid::Uuid;

/// Staff member id. Matches `staff_users.id`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StaffId(Uuid);

impl StaffId {
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl std::fmt::Display for StaffId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
