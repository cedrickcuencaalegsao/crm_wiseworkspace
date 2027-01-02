//! Rules for staff messaging with portal clients.

pub const MAX_BODY_CHARS: usize = 4000;
/// Lists return at most 50 rows.
pub const LIST_LIMIT: i64 = 50;
/// A thread shows its newest 200 messages.
pub const THREAD_LIMIT: i64 = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodyError {
    Empty,
    TooLong,
}

/// Trims a message and checks its length.
pub fn clean_body(raw: &str) -> Result<String, BodyError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BodyError::Empty);
    }
    if trimmed.chars().count() > MAX_BODY_CHARS {
        return Err(BodyError::TooLong);
    }
    Ok(trimmed.to_owned())
}

/// True for an administrator.
pub fn is_admin(audience: &str, role: &str, roles: &[String]) -> bool {
    audience.eq_ignore_ascii_case("admin")
        || role == "admin"
        || roles.iter().any(|item| item == "admin")
}

/// True for a department manager role (sales_manager, marketing_manager, ...).
pub fn is_manager(role: &str, roles: &[String]) -> bool {
    let manager = |item: &str| item == "manager" || item.ends_with("_manager");
    manager(role) || roles.iter().any(|item| manager(item))
}

/// How far a staff member can see portal conversations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// Every branch.
    AllBranches,
    /// Every conversation in the staff member's branches.
    Branch,
    /// Only conversations of clients assigned to the staff member.
    Assigned,
}

/// Administrators see every branch, managers see their branches, and other
/// staff see only the clients assigned to them.
pub fn visibility(audience: &str, role: &str, roles: &[String]) -> Visibility {
    if is_admin(audience, role, roles) {
        Visibility::AllBranches
    } else if is_manager(role, roles) {
        Visibility::Branch
    } else {
        Visibility::Assigned
    }
}

/// True when the value looks like a UUID.
pub fn is_uuid(raw: &str) -> bool {
    let raw = raw.trim();
    raw.len() == 36
        && raw.char_indices().all(|(index, ch)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                ch == '-'
            } else {
                ch.is_ascii_hexdigit()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_rules() {
        assert_eq!(clean_body("  "), Err(BodyError::Empty));
        assert_eq!(clean_body(" hi ").unwrap(), "hi");
        assert_eq!(clean_body(&"a".repeat(4001)), Err(BodyError::TooLong));
    }

    #[test]
    fn visibility_rules() {
        assert_eq!(visibility("admin", "admin", &[]), Visibility::AllBranches);
        assert_eq!(
            visibility("staff", "case_officer", &["sales_manager".into()]),
            Visibility::Branch
        );
        assert_eq!(
            visibility("staff", "case_officer", &[]),
            Visibility::Assigned
        );
    }
}
