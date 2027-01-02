//! Client management assignment rules: assignment kinds and officer eligibility.
//!
//! `client_assignments.assignment_role` allows `case_officer`, `admission` and
//! `processing`. In this CRM the admission assignment is the Admission Officer
//! (AO) and the processing assignment is the Processing Officer (PO); both are
//! documentation officers. The case officer assignment is the sales case officer.
//!
//! Pure domain rules: no database, HTTP, or serialization.

/// Maximum length of a reassignment reason, matching the lead reassignment rule.
pub const MAX_REASON_CHARS: usize = 500;

/// Role code of a documentation officer (admission and processing work).
pub const DOCUMENTATION_OFFICER_ROLE: &str = "documentation_officer";
/// Role code of a sales case officer.
pub const CASE_OFFICER_ROLE: &str = "case_officer";

/// The kind of officer a client assignment is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignmentKind {
    CaseOfficer,
    /// Admission Officer (AO).
    Admission,
    /// Processing Officer (PO).
    Processing,
}

impl AssignmentKind {
    /// Parse the stored `assignment_role` value.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "case_officer" => Some(Self::CaseOfficer),
            "admission" | "ao" => Some(Self::Admission),
            "processing" | "po" => Some(Self::Processing),
            _ => None,
        }
    }

    /// The stored `assignment_role` value.
    pub fn code(self) -> &'static str {
        match self {
            Self::CaseOfficer => "case_officer",
            Self::Admission => "admission",
            Self::Processing => "processing",
        }
    }

    /// Label shown to staff.
    pub fn label(self) -> &'static str {
        match self {
            Self::CaseOfficer => "Case officer",
            Self::Admission => "Admission officer (AO)",
            Self::Processing => "Processing officer (PO)",
        }
    }

    /// Staff role code an officer must hold to receive this kind of assignment.
    pub fn officer_role(self) -> &'static str {
        match self {
            Self::CaseOfficer => CASE_OFFICER_ROLE,
            Self::Admission | Self::Processing => DOCUMENTATION_OFFICER_ROLE,
        }
    }

    /// True for the two documentation assignments (AO and PO).
    pub fn is_documentation(self) -> bool {
        matches!(self, Self::Admission | Self::Processing)
    }
}

/// Why an assignment or reassignment request is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignmentRuleError {
    UnknownKind,
    /// "Assign to Docu Officer" only covers admission and processing.
    NotDocumentationKind,
    SameOfficer,
    ReasonTooLong,
}

/// "Assign to Docu Officer" accepts only the admission and processing kinds.
pub fn documentation_kind(value: &str) -> Result<AssignmentKind, AssignmentRuleError> {
    let kind = AssignmentKind::parse(value).ok_or(AssignmentRuleError::UnknownKind)?;
    if kind.is_documentation() {
        Ok(kind)
    } else {
        Err(AssignmentRuleError::NotDocumentationKind)
    }
}

/// Any assignment kind, for reassignment.
pub fn any_kind(value: &str) -> Result<AssignmentKind, AssignmentRuleError> {
    AssignmentKind::parse(value).ok_or(AssignmentRuleError::UnknownKind)
}

/// A reassignment must move the client to a different officer.
pub fn check_different_officer(
    current_officer: Option<&str>,
    new_officer: &str,
) -> Result<(), AssignmentRuleError> {
    match current_officer {
        Some(current) if current.eq_ignore_ascii_case(new_officer) => {
            Err(AssignmentRuleError::SameOfficer)
        }
        _ => Ok(()),
    }
}

/// Trim a reason; empty becomes none. Longer than 500 characters is rejected.
pub fn clean_reason(reason: Option<&str>) -> Result<Option<String>, AssignmentRuleError> {
    let Some(reason) = reason.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if reason.chars().count() > MAX_REASON_CHARS {
        return Err(AssignmentRuleError::ReasonTooLong);
    }
    Ok(Some(reason.to_owned()))
}

/// True when `value` is a UUID in the canonical 8-4-4-4-12 form.
pub fn is_uuid(value: &str) -> bool {
    let value = value.trim();
    let groups = [8usize, 4, 4, 4, 12];
    let parts: Vec<&str> = value.split('-').collect();
    parts.len() == groups.len()
        && parts
            .iter()
            .zip(groups)
            .all(|(part, len)| part.len() == len && part.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_parse_from_codes_and_short_names() {
        assert_eq!(
            AssignmentKind::parse("processing"),
            Some(AssignmentKind::Processing)
        );
        assert_eq!(
            AssignmentKind::parse("PO"),
            Some(AssignmentKind::Processing)
        );
        assert_eq!(
            AssignmentKind::parse("admission"),
            Some(AssignmentKind::Admission)
        );
        assert_eq!(
            AssignmentKind::parse("case_officer"),
            Some(AssignmentKind::CaseOfficer)
        );
        assert_eq!(AssignmentKind::parse("documentation"), None);
    }

    #[test]
    fn docu_assignment_rejects_case_officer_kind() {
        assert_eq!(
            documentation_kind("admission"),
            Ok(AssignmentKind::Admission)
        );
        assert_eq!(
            documentation_kind("case_officer"),
            Err(AssignmentRuleError::NotDocumentationKind)
        );
        assert_eq!(
            AssignmentKind::Processing.officer_role(),
            DOCUMENTATION_OFFICER_ROLE
        );
        assert_eq!(
            AssignmentKind::CaseOfficer.officer_role(),
            CASE_OFFICER_ROLE
        );
    }

    #[test]
    fn reassignment_needs_a_different_officer_and_short_reason() {
        assert_eq!(
            check_different_officer(Some("abc"), "ABC"),
            Err(AssignmentRuleError::SameOfficer)
        );
        assert_eq!(check_different_officer(Some("abc"), "def"), Ok(()));
        assert_eq!(check_different_officer(None, "def"), Ok(()));
        assert_eq!(clean_reason(Some("  ")), Ok(None));
        assert_eq!(clean_reason(Some(" moved ")), Ok(Some("moved".to_owned())));
        let long = "x".repeat(MAX_REASON_CHARS + 1);
        assert_eq!(
            clean_reason(Some(&long)),
            Err(AssignmentRuleError::ReasonTooLong)
        );
    }

    #[test]
    fn uuid_check() {
        assert!(is_uuid("0b2447aa-1a8f-4d81-9c3d-003a97808e78"));
        assert!(!is_uuid("not-a-uuid"));
        assert!(!is_uuid(""));
    }
}
