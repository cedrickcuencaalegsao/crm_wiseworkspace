//! Business rules and types that do not touch the database or HTTP.

use http::{header::AUTHORIZATION, HeaderMap};
use platform::Failure;
use serde::{Deserialize, Deserializer};

#[derive(Deserialize, Default)]
pub struct CreateLead {
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub interest: String,
    #[serde(default)]
    pub is_fsw: bool,
    /// Appointment day, `YYYY-MM-DD`. Empty means today in Asia/Manila.
    #[serde(default)]
    pub schedule_on: String,
    /// Appointment start, `HH:MM`. Empty means 09:00.
    #[serde(default)]
    pub starts_at: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub confirm_duplicate: bool,
    #[serde(default)]
    pub partner_institution_id: String,
    // Web form details. Empty when the lead is captured from another screen.
    #[serde(default)]
    pub middle_name: String,
    #[serde(default)]
    pub home_address: String,
    #[serde(default)]
    pub home_latitude: Option<f64>,
    #[serde(default)]
    pub home_longitude: Option<f64>,
    #[serde(default)]
    pub inquiry_type: String,
    #[serde(default)]
    pub inquiry_other: String,
    #[serde(default)]
    pub destination_country_id: String,
    /// True when the lead comes from the web form capture card, which requires
    /// a valid email, a phone with country code, an inquiry type and a destination.
    #[serde(default)]
    pub webform: bool,
    /// Birthday, `YYYY-MM-DD`. Empty when not given.
    #[serde(default)]
    pub date_of_birth: String,
    /// Social media accounts or links: facebook, instagram, tiktok, linkedin.
    #[serde(default)]
    pub social_media: SocialMedia,
}

#[derive(Deserialize, Default)]
pub struct SocialMedia {
    #[serde(default)]
    pub(crate) facebook: String,
    #[serde(default)]
    pub(crate) instagram: String,
    #[serde(default)]
    pub(crate) tiktok: String,
    #[serde(default)]
    pub(crate) linkedin: String,
}

#[derive(Deserialize)]
pub struct PatchLead {
    #[serde(default)]
    pub(crate) first_name: Option<String>,
    #[serde(default)]
    pub(crate) last_name: Option<String>,
    #[serde(default)]
    pub(crate) email: Option<String>,
    #[serde(default)]
    pub(crate) phone: Option<String>,
    #[serde(default)]
    pub(crate) source: Option<String>,
    #[serde(default)]
    pub(crate) interest: Option<String>,
    #[serde(default)]
    pub(crate) is_fsw: Option<bool>,
    #[serde(default)]
    pub(crate) stage: Option<String>,
    #[serde(default, deserialize_with = "optional_clear")]
    pub(crate) assigned_to: Option<Option<String>>,
    #[serde(default)]
    pub(crate) confirm_duplicate: bool,
    #[serde(default)]
    pub(crate) middle_name: Option<String>,
    #[serde(default)]
    pub(crate) partner_institution_id: Option<String>,
    #[serde(default)]
    pub(crate) nationality_country_id: Option<String>,
    #[serde(default)]
    pub(crate) residence_country_id: Option<String>,
    #[serde(default)]
    pub(crate) preferred_language: Option<String>,
    #[serde(default)]
    pub(crate) timezone: Option<String>,
    #[serde(default)]
    pub(crate) home_address: Option<String>,
    #[serde(default)]
    pub(crate) score: Option<i32>,
}

#[derive(Deserialize)]
pub struct CommentBody {
    #[serde(default)]
    pub(crate) body: String,
}

#[derive(Deserialize)]
pub struct ReassignBody {
    #[serde(default)]
    pub(crate) to_staff_id: String,
    #[serde(default)]
    pub(crate) reason: String,
}

#[derive(Deserialize)]
pub struct ScheduleBody {
    #[serde(default)]
    pub(crate) slot: String,
}

#[derive(Deserialize)]
pub struct EngagementBody {
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) summary: String,
}

#[derive(serde::Serialize)]
pub struct ConvertedBody {
    pub(crate) id: String,
    pub(crate) client_no: String,
    /// "queued", "skipped_no_email", or null when no welcome email applies.
    pub(crate) welcome_email_status: Option<String>,
}

#[derive(serde::Serialize)]
pub struct ErrorBody {
    pub error: String,
    pub message: String,
}

pub struct Caller {
    pub staff_id: String,
    pub branch_id: String,
    pub role: String,
    pub sees_all: bool,
}

pub struct Draft {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: Option<String>,
    pub source_id: Option<String>,
    pub interest: String,
    pub is_fsw: bool,
    pub schedule_on: Option<String>,
    /// Start time sent by the capture form. Kept for compatibility; the calendar
    /// slot is now chosen by automatic distribution.
    #[allow(dead_code)]
    pub starts_at: String,
    pub partner_institution_id: Option<String>,
    pub middle_name: Option<String>,
    pub home_address: String,
    pub home_pin: Option<(f64, f64)>,
    pub inquiry_type: String,
    pub inquiry_other: String,
    pub destination_country_id: Option<String>,
    pub date_of_birth: Option<String>,
    pub social_media: serde_json::Value,
}

/// Map pin of the home address: latitude and longitude.
pub type Pin = (f64, f64);

/// Inquiry types offered on the web form.
pub const INQUIRY_TYPES: [&str; 5] = ["student", "tourist", "owp", "eeprofile", "other"];

pub enum WriteError {
    Http(Failure),
    Unique,
}

#[derive(Deserialize)]
pub struct LeadListQuery {
    #[serde(default)]
    pub(crate) sort: String,
    #[serde(default)]
    pub(crate) scope: String,
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) stage: String,
    #[serde(default)]
    pub(crate) source: String,
    #[serde(default)]
    pub(crate) date_from: String,
    #[serde(default)]
    pub(crate) date_to: String,
    #[serde(default)]
    pub(crate) page: Option<u32>,
    #[serde(default)]
    pub(crate) limit: Option<u32>,
    /// Rows per page (10, 25, 50, 100). Takes precedence over `limit`.
    #[serde(default)]
    pub(crate) per_page: Option<u32>,
    /// Staff id of the person who encoded (created) the lead.
    #[serde(default)]
    pub(crate) encoded_by: String,
    /// Staff id of the assignee, or `unassigned`.
    #[serde(default)]
    pub(crate) assigned_to: String,
    #[serde(default)]
    pub(crate) min_score: String,
    #[serde(default)]
    pub(crate) max_score: String,
}

pub fn looks_like_uuid(value: &str) -> bool {
    let groups: Vec<&str> = value.split('-').collect();
    groups.len() == 5
        && [8usize, 4, 4, 4, 12]
            .iter()
            .zip(groups.iter())
            .all(|(width, group)| {
                group.len() == *width && group.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
}

pub fn optional_staff_filter(
    raw: &str,
    label: &str,
    allow_unassigned: bool,
) -> Result<Option<String>, Failure> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    if allow_unassigned && trimmed.eq_ignore_ascii_case("unassigned") {
        return Ok(Some("unassigned".to_owned()));
    }
    if !looks_like_uuid(trimmed) {
        return Err(invalid(format!("{label} must be a staff id.")));
    }
    Ok(Some(trimmed.to_ascii_lowercase()))
}

pub fn optional_score_filter(raw: &str, label: &str) -> Result<Option<String>, Failure> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<i32>()
        .map(|value| Some(value.to_string()))
        .map_err(|_| invalid(format!("{label} must be a whole number.")))
}

pub fn escape_like(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('%');
    for ch in value.chars() {
        match ch {
            '%' | '_' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out.push('%');
    out
}

pub fn optional_filter_day(raw: &str, label: &str) -> Result<Option<String>, Failure> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    calendar_day(trimmed).map_err(|_| invalid(format!("{label} must be YYYY-MM-DD.")))
}

#[derive(Deserialize)]
pub struct CoCountQuery {
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) date_from: String,
    #[serde(default)]
    pub(crate) date_to: String,
}

#[derive(Deserialize)]
pub struct EngagementFeedQuery {
    #[serde(default)]
    pub(crate) scope: String,
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) date_from: String,
    #[serde(default)]
    pub(crate) date_to: String,
    #[serde(default)]
    pub(crate) page: Option<u32>,
    #[serde(default)]
    pub(crate) limit: Option<u32>,
}

#[derive(Deserialize)]
pub struct ReassignmentListQuery {
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) date_from: String,
    #[serde(default)]
    pub(crate) date_to: String,
    #[serde(default)]
    pub(crate) page: Option<u32>,
    #[serde(default)]
    pub(crate) limit: Option<u32>,
}

pub fn manager_link(role: &str, lead_id: &str, to_list: bool) -> String {
    let marketing = role == "marketing_manager";
    match (to_list, marketing) {
        (true, true) => "/marketing/leads".to_owned(),
        (true, false) => "/sales/leads".to_owned(),
        (false, true) => format!("/marketing/leads/{lead_id}"),
        (false, false) => format!("/sales/leads/{lead_id}"),
    }
}

/// Simple shape check: one `@`, something before it, and a dotted domain after it.
pub fn email_looks_valid(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && !email.chars().any(char::is_whitespace)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

pub fn home_pin(latitude: Option<f64>, longitude: Option<f64>) -> Result<Option<Pin>, Failure> {
    match (latitude, longitude) {
        (None, None) => Ok(None),
        (Some(lat), Some(lng))
            if lat.is_finite()
                && lng.is_finite()
                && (-90.0..=90.0).contains(&lat)
                && (-180.0..=180.0).contains(&lng) =>
        {
            Ok(Some((lat, lng)))
        }
        _ => Err(invalid("The home address pin is not valid.".into())),
    }
}

pub fn inquiry(
    raw_type: &str,
    raw_other: &str,
    required: bool,
) -> Result<(String, String), Failure> {
    let kind = raw_type.trim().to_ascii_lowercase();
    if kind.is_empty() {
        if required {
            return Err(invalid("Inquiry type is required.".into()));
        }
        return Ok((String::new(), String::new()));
    }
    if !INQUIRY_TYPES.contains(&kind.as_str()) {
        return Err(invalid(
            "Inquiry type must be Student, Tourist, OWP, EE Profile or Other.".into(),
        ));
    }
    if kind != "other" {
        return Ok((kind, String::new()));
    }
    let other = optional_label(raw_other, "Inquiry")?;
    if other.is_empty() {
        return Err(invalid("Please specify the inquiry type.".into()));
    }
    Ok((kind, other))
}

/// Social media accounts as a JSON object, keeping only the non-empty entries.
pub fn social_media(input: &SocialMedia) -> Result<serde_json::Value, Failure> {
    let mut out = serde_json::Map::new();
    for (key, raw) in [
        ("facebook", &input.facebook),
        ("instagram", &input.instagram),
        ("tiktok", &input.tiktok),
        ("linkedin", &input.linkedin),
    ] {
        let value = raw.trim();
        if value.chars().count() > 200 {
            return Err(invalid("A social media account is too long.".into()));
        }
        if !value.is_empty() {
            out.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
        }
    }
    Ok(serde_json::Value::Object(out))
}

pub struct Patched {
    pub(crate) first_name: String,
    pub(crate) last_name: String,
    pub(crate) email: String,
    pub(crate) phone: String,
    pub(crate) source_id: Option<String>,
    pub(crate) stage_id: Option<String>,
    pub(crate) status: String,
    pub(crate) is_fsw: bool,
    pub(crate) interest: String,
    pub(crate) assigned_to: Option<String>,
    pub(crate) middle_name: String,
    pub(crate) partner_institution_id: Option<String>,
    pub(crate) nationality_country_id: Option<String>,
    pub(crate) residence_country_id: Option<String>,
    pub(crate) preferred_language: String,
    pub(crate) timezone: String,
    pub(crate) home_address: String,
    pub(crate) score: i32,
}

#[derive(Deserialize, Default)]
pub struct CheckUniqueQuery {
    #[serde(default)]
    pub(crate) email: String,
    #[serde(default)]
    pub(crate) phone: String,
    #[serde(default)]
    pub(crate) exclude_id: String,
}

#[derive(serde::Serialize)]
pub struct UniqueCheckBody {
    pub(crate) email_taken: bool,
    pub(crate) phone_taken: bool,
}

pub fn slot_parts(raw: &str) -> Result<(i32, String), Failure> {
    let raw = raw.trim();
    let Some((day, time)) = raw.split_once(' ') else {
        return Err(invalid("Schedule must look like Mon 09:00.".into()));
    };
    let dow = match day {
        "Sun" => 0,
        "Mon" => 1,
        "Tue" => 2,
        "Wed" => 3,
        "Thu" => 4,
        "Fri" => 5,
        "Sat" => 6,
        _ => return Err(invalid("Schedule must look like Mon 09:00.".into())),
    };
    Ok((dow, clock_time(time)?))
}

pub fn engagement_kind(raw: &str) -> Result<String, Failure> {
    let kind = raw.trim().to_ascii_lowercase();
    if matches!(
        kind.as_str(),
        "call" | "meeting" | "email" | "chat" | "visit" | "other"
    ) {
        Ok(kind)
    } else {
        Err(invalid("Unknown engagement kind.".into()))
    }
}

pub fn calendar_day(raw: &str) -> Result<Option<String>, Failure> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let mut parts = raw.split('-');
    let year = parts.next().and_then(|part| part.parse::<i32>().ok());
    let month = parts.next().and_then(|part| part.parse::<u32>().ok());
    let day = parts.next().and_then(|part| part.parse::<u32>().ok());
    let Some((year, month, day)) = year
        .zip(month)
        .zip(day)
        .map(|((year, month), day)| (year, month, day))
    else {
        return Err(invalid("Schedule date must be YYYY-MM-DD.".into()));
    };
    if parts.next().is_some()
        || !(2000..=2100).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > 31
    {
        return Err(invalid("Schedule date must be YYYY-MM-DD.".into()));
    }
    Ok(Some(format!("{year:04}-{month:02}-{day:02}")))
}

pub fn clock_time(raw: &str) -> Result<String, Failure> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok("09:00".to_owned());
    }
    let mut parts = raw.split(':');
    let hour = parts.next().and_then(|part| part.parse::<u32>().ok());
    let minute = parts.next().and_then(|part| part.parse::<u32>().ok());
    let Some((hour, minute)) = hour.zip(minute) else {
        return Err(invalid("Start time must be HH:MM.".into()));
    };
    if parts.next().is_some() || hour > 23 || minute > 59 {
        return Err(invalid("Start time must be HH:MM.".into()));
    }
    Ok(format!("{hour:02}:{minute:02}"))
}

/// A lead is flagged when its deadline has passed and it is still open.
pub fn deadline_flagged(passed: bool, status: &str) -> bool {
    passed && !matches!(status, "converted" | "lost")
}

/// Working day used for automatic lead distribution, in minutes after midnight
/// (Asia/Manila). Nothing in the configuration sets these, so they follow the
/// 09:00 default start on the lead capture forms and the 17:00 end of the
/// working day already used by the frontend schedule check.
pub const DIST_DAY_START: u32 = 9 * 60;

pub const DIST_LUNCH_START: u32 = 12 * 60;

pub const DIST_LUNCH_END: u32 = 13 * 60;

pub const DIST_DAY_END: u32 = 17 * 60;

/// Each lead takes about one hour of the case officer's working time.
pub const DIST_INTERVAL: u32 = 60;

/// Where a newly captured lead is placed.
pub struct Placement {
    pub(crate) officer: String,
    pub(crate) day: String,
    pub(crate) start: String,
}

/// One lead block already on an officer's calendar for a day.
#[derive(Clone, Debug)]
pub struct DayBlock {
    pub(crate) officer: String,
    pub(crate) start: u32,
    pub(crate) end: u32,
    /// Position in the day's ordering (by start, then creation), used to find
    /// which officer received the first lead of the day.
    pub(crate) order: usize,
}

pub fn clock_minutes_pub(hhmm: &str) -> u32 {
    clock_minutes(hhmm)
}

pub fn clock_minutes(hhmm: &str) -> u32 {
    let mut parts = hhmm.split(':');
    let hours: u32 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    let minutes: u32 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    hours.min(23) * 60 + minutes.min(59)
}

pub fn clock_text_pub(minutes: u32) -> String {
    clock_text(minutes)
}

pub fn clock_text(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// True when a one-hour lead starting at 'start' fits in working time and not in lunch.
pub fn slot_fits(start: u32) -> bool {
    let end = start + DIST_INTERVAL;
    (start >= DIST_DAY_START && end <= DIST_LUNCH_START)
        || (start >= DIST_LUNCH_END && end <= DIST_DAY_END)
}

/// Start times a case officer may open, in minutes after midnight.
/// Before lunch (09:00-12:00): five one-hour schedules can start at these times.
/// After lunch (13:00-17:00): seven starts fit; five of them make the preferred 5 + 5.
pub const SLOT_CHOICES_BEFORE_LUNCH: [u32; 5] =
    [9 * 60, 9 * 60 + 30, 10 * 60, 10 * 60 + 30, 11 * 60];

pub const SLOT_CHOICES_AFTER_LUNCH: [u32; 7] = [
    13 * 60,
    13 * 60 + 30,
    14 * 60,
    14 * 60 + 30,
    15 * 60,
    15 * 60 + 30,
    16 * 60,
];

/// True when 'start' is one of the start times an officer may open.
pub fn is_slot_choice(start: u32) -> bool {
    SLOT_CHOICES_BEFORE_LUNCH.contains(&start) || SLOT_CHOICES_AFTER_LUNCH.contains(&start)
}

/// Earliest start the officer's next lead may take: one working hour after
/// their latest lead that day, never inside lunch. None when the day is over.
pub fn earliest_next_start(blocks: &[&DayBlock]) -> Option<u32> {
    if blocks.is_empty() {
        return Some(DIST_DAY_START);
    }
    let latest = blocks.iter().map(|block| block.start).max().unwrap_or(0);
    let mut candidate = latest + DIST_INTERVAL;
    if (DIST_LUNCH_START..DIST_LUNCH_END).contains(&candidate) {
        candidate = DIST_LUNCH_END + (candidate - DIST_LUNCH_START);
    }
    if candidate < DIST_DAY_START {
        candidate = DIST_DAY_START;
    }
    if (DIST_LUNCH_START..DIST_LUNCH_END).contains(&candidate) {
        candidate = DIST_LUNCH_END;
    }
    (candidate + DIST_INTERVAL <= DIST_DAY_END).then_some(candidate)
}

/// The earliest slot the officer opened that is still free and keeps their
/// leads one working hour apart. Slots the officer did not open are never used.
pub fn next_open_slot(blocks: &[&DayBlock], opened: &[u32]) -> Option<u32> {
    let earliest = earliest_next_start(blocks)?;
    let mut choices: Vec<u32> = opened.to_vec();
    choices.sort_unstable();
    choices.dedup();
    choices.into_iter().find(|start| {
        let start = *start;
        if start < earliest || !slot_fits(start) || !is_slot_choice(start) {
            return false;
        }
        let end = start + DIST_INTERVAL;
        !blocks
            .iter()
            .any(|block| block.start < end && start < block.end.max(block.start + 1))
    })
}

/// Picks the officer and slot for a new lead on one day.
///
/// Only officers in 'officers' (available that day and with opened slots) are
/// considered, and only slots they opened. The lead goes to an available
/// officer with the fewest leads that day; officers with none yet come first.
/// When every officer has the same number, it goes to the one who received the
/// first lead of the day, then the next in that order. Each officer's leads
/// are one working hour apart. This is the existing round robin: the opened
/// slots only decide which times an officer can take. An officer whose turn it
/// is but who has no opened free slot is passed over, and the next officer in
/// the round-robin order is tried.
pub fn choose_slot(
    officers: &[String],
    blocks: &[DayBlock],
    opened: &std::collections::HashMap<String, Vec<u32>>,
) -> Option<(String, u32)> {
    let mut ranked: Vec<(usize, usize, usize, &String, u32)> = Vec::new();
    for (index, officer) in officers.iter().enumerate() {
        let Some(slots) = opened.get(officer) else {
            continue;
        };
        let own: Vec<&DayBlock> = blocks
            .iter()
            .filter(|block| &block.officer == officer)
            .collect();
        let Some(slot) = next_open_slot(&own, slots) else {
            continue;
        };
        let first = own
            .iter()
            .map(|block| block.order)
            .min()
            .unwrap_or(usize::MAX);
        ranked.push((own.len(), first, index, officer, slot));
    }
    ranked.sort_by_key(|a| (a.0, a.1, a.2));
    ranked
        .first()
        .map(|(_, _, _, officer, slot)| ((*officer).clone(), *slot))
}

pub fn convert_required() -> Failure {
    Failure::new(
        422,
        ErrorBody {
            error: "convert_required".into(),
            message: "Open the lead and convert it to a client folio.".into(),
        },
    )
}

pub fn readonly_lead() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "lead_readonly".into(),
            message: "Converted leads are read-only.".into(),
        },
    )
}

pub fn optional_label(raw: &str, label: &str) -> Result<String, Failure> {
    let value = raw.trim();
    if value.chars().count() > 200 {
        return Err(invalid(format!("{label} is too long.")));
    }
    Ok(value.to_owned())
}

pub fn required_note(raw: &str, label: &str) -> Result<String, Failure> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > 4000 {
        return Err(invalid(format!("{label} is required.")));
    }
    Ok(value.to_owned())
}

pub fn required_name(raw: &str, label: &str) -> Result<String, Failure> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > 200 {
        return Err(invalid(format!("{label} is required.")));
    }
    Ok(value.to_owned())
}

pub fn required_email(raw: &str) -> Result<String, Failure> {
    let value = raw.trim();
    if value.is_empty() || !value.contains('@') || value.chars().count() > 320 {
        return Err(invalid("A valid email is required.".into()));
    }
    Ok(value.to_owned())
}

pub fn optional_phone(raw: &str) -> Result<Option<String>, Failure> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > 40 {
        return Err(invalid("Phone is too long.".into()));
    }
    Ok(Some(value.to_owned()))
}

pub fn empty_as_none(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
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

pub fn optional_clear<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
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
            message: "You cannot change leads.".into(),
        },
    )
}

/// True when the lead's proposal has passed internal approval and is still valid:
/// approved, sent, viewed or accepted. No proposal, draft, pending approval,
/// revision requested (negotiation), rejected or expired is not ready.
pub fn proposal_ready_for_conversion(status: Option<&str>) -> bool {
    matches!(status, Some("approved" | "sent" | "viewed" | "accepted"))
}

pub fn proposal_not_ready() -> Failure {
    Failure::new(422, ErrorBody {
            error: "proposal_not_ready".into(),
            message: "A ready proposal is required before this lead can be converted to a client. The proposal must be approved first.".into(),
        })
}

pub fn already_converted() -> Failure {
    Failure::new(
        422,
        ErrorBody {
            error: "already_converted".into(),
            message: "This lead is already a client.".into(),
        },
    )
}

pub fn not_found_client() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Client not found.".into(),
        },
    )
}

pub fn not_found() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Lead not found.".into(),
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

/// Optional profile text, trimmed and length checked.
pub fn profile_text(raw: &str, label: &str, max: usize) -> Result<String, Failure> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(invalid(format!(
            "{label} must be {max} characters or fewer."
        )));
    }
    Ok(value.to_owned())
}
