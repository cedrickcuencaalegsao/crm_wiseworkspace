use shared_kernel::{Error, Uuid};

/// Login email, stored and compared in lowercase.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Email(String);

impl Email {
    pub(crate) fn parse(raw: &str) -> Result<Self, Error> {
        let normalized = raw.trim().to_lowercase();
        if normalized.is_empty() {
            return Err(Error::Invalid("email is empty"));
        }
        Ok(Self(normalized))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AccountStatus {
    Invited,
    Active,
    Suspended,
}

impl AccountStatus {
    pub(crate) fn from_db(value: &str) -> Option<Self> {
        match value {
            "invited" => Some(Self::Invited),
            "active" => Some(Self::Active),
            "suspended" => Some(Self::Suspended),
            _ => None,
        }
    }
}

/// Token audience. Admin only when the primary role code is `admin`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Audience {
    Admin,
    Staff,
}

impl Audience {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Staff => "staff",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Assignment {
    pub(crate) role_code: String,
    pub(crate) department_id: Uuid,
    pub(crate) branch_id: Uuid,
    pub(crate) is_primary: bool,
}
