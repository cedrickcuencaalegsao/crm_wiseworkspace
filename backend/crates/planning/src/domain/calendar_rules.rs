//! Business rules and types that do not touch the database or HTTP.

use http::{header::AUTHORIZATION, HeaderMap};
use platform::Failure;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct AbsenceBody {
    #[serde(default)]
    pub(crate) officer: String,
    #[serde(default)]
    pub(crate) date: String,
}

#[derive(Deserialize)]
pub struct AbsenceQuery {
    pub(crate) officer: String,
    pub(crate) date: String,
}

#[derive(serde::Serialize)]
pub struct ErrorBody {
    pub(crate) error: String,
    pub(crate) message: String,
}

pub struct Caller {
    pub(crate) staff_id: String,
    pub(crate) branch_id: String,
    pub(crate) manages: bool,
}

#[derive(Deserialize)]
pub struct SlotRange {
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
}

#[derive(Deserialize)]
pub struct SaveSlotsBody {
    #[serde(default)]
    pub(crate) date: String,
    #[serde(default)]
    pub(crate) starts: Vec<String>,
}

#[derive(serde::Serialize)]
pub struct SlotChoice {
    pub(crate) start: String,
    pub(crate) end: String,
    /// "before" or "after" lunch.
    pub(crate) period: &'static str,
}

pub fn slot_choices() -> Vec<SlotChoice> {
    use leads::application::leads::{
        clock_text_pub, SLOT_CHOICES_AFTER_LUNCH, SLOT_CHOICES_BEFORE_LUNCH,
    };
    let mut out = Vec::new();
    for start in SLOT_CHOICES_BEFORE_LUNCH {
        out.push(SlotChoice {
            start: clock_text_pub(start),
            end: clock_text_pub(start + 60),
            period: "before",
        });
    }
    for start in SLOT_CHOICES_AFTER_LUNCH {
        out.push(SlotChoice {
            start: clock_text_pub(start),
            end: clock_text_pub(start + 60),
            period: "after",
        });
    }
    out
}

pub fn calendar_day(raw: &str) -> Result<String, Failure> {
    let raw = raw.trim();
    let mut parts = raw.split('-');
    let year = parts.next().and_then(|part| part.parse::<i32>().ok());
    let month = parts.next().and_then(|part| part.parse::<u32>().ok());
    let day = parts.next().and_then(|part| part.parse::<u32>().ok());
    let Some((year, month, day)) = year.zip(month).zip(day).map(|((y, m), d)| (y, m, d)) else {
        return Err(invalid("Date must be YYYY-MM-DD.".into()));
    };
    if parts.next().is_some()
        || !(2000..=2100).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > 31
    {
        return Err(invalid("Date must be YYYY-MM-DD.".into()));
    }
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

pub fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_owned())
    }
}

pub fn staff_id(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut groups = raw.split('-');
    for width in [8, 4, 4, 4, 12] {
        let group = groups.next()?;
        if group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
    }
    if groups.next().is_some() {
        return None;
    }
    Some(raw.to_owned())
}

pub fn invalid(message: String) -> Failure {
    Failure::new(
        422,
        ErrorBody {
            error: "invalid_request".into(),
            message,
        },
    )
}

pub fn unauthorized() -> Failure {
    Failure::new(
        401,
        ErrorBody {
            error: "unauthorized".into(),
            message: "Sign in to continue.".into(),
        },
    )
}

pub fn forbidden() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change the calendar.".into(),
        },
    )
}

pub fn unexpected() -> Failure {
    Failure::new(
        500,
        ErrorBody {
            error: "unexpected".into(),
            message: "Something went wrong.".into(),
        },
    )
}
