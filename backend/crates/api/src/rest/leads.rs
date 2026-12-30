use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Deserializer};
use sqlx::{PgPool, Postgres, Transaction};

use crate::ApiState;

const LEAD_SQL: &str = r#"
SELECT l.id::text AS id,
       l.lead_no,
       l.first_name,
       COALESCE(l.middle_name, '') AS middle_name,
       l.last_name,
       COALESCE(l.email::text, '') AS email,
       COALESCE(l.phone, '') AS phone,
       COALESCE(nat.name, '') AS nationality,
       COALESCE(res.name, '') AS residence,
       COALESCE(l.preferred_language, '') AS preferred_language,
       COALESCE(l.timezone, '') AS timezone,
       COALESCE(src.name, '') AS source,
       COALESCE(l.interest, '') AS interest,
       COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
       l.status,
       l.is_fsw,
       l.rank_score AS score,
       l.assigned_to::text AS assigned_to,
       COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
       COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
       COALESCE(c.client_no, '') AS client_no,
       COALESCE(partner.name, '') AS partner_name,
       COALESCE(partner.kind, '') AS partner_kind,
       COALESCE(l.partner_institution_id::text, '') AS partner_institution_id,
       COALESCE(l.nationality_country_id::text, '') AS nationality_country_id,
       COALESCE(l.residence_country_id::text, '') AS residence_country_id,
       COALESCE(l.home_address, '') AS home_address,
       to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
       to_char(l.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at,
       COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS deadline_at,
       (l.deadline_at IS NOT NULL AND now() > l.deadline_at) AS deadline_passed
FROM leads l
LEFT JOIN lead_sources src ON src.id = l.source_id
LEFT JOIN partner_institutions partner ON partner.id = l.partner_institution_id
LEFT JOIN stages st ON st.id = l.stage_id
LEFT JOIN staff_users u ON u.id = l.assigned_to
LEFT JOIN staff_users creator ON creator.id = l.created_by
LEFT JOIN countries nat ON nat.id = l.nationality_country_id
LEFT JOIN countries res ON res.id = l.residence_country_id
LEFT JOIN clients c ON c.id = l.converted_client_id
WHERE l.id = $1::uuid AND l.branch_id = $2::uuid
"#;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/check-unique", get(check_unique))
        .route("/co-assignment-counts", get(co_assignment_counts))
        .route("/co-engagement-counts", get(co_engagement_counts))
        .route("/engagements", get(list_engagements))
        .route("/reassignments", get(list_reassignments))
        .route("/{id}/comments", post(add_comment))
        .route("/{id}/assignments", post(reassign))
        .route("/{id}/schedules", post(add_schedule))
        .route("/{id}/engagements", post(add_engagement))
        .route("/{id}/convert", post(convert))
        .route(
            "/{id}/proposal",
            get(super::proposals::lead_proposal).put(super::proposals::save_lead_proposal),
        )
        .route("/{id}", get(one).patch(update).delete(remove))
}

pub(super) fn client_routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(client_list))
        .route("/{id}", get(client_one))
}

#[derive(Deserialize, Default)]
pub(super) struct CreateLead {
    #[serde(default)]
    pub(super) first_name: String,
    #[serde(default)]
    pub(super) last_name: String,
    #[serde(default)]
    pub(super) email: String,
    #[serde(default)]
    pub(super) phone: String,
    #[serde(default)]
    pub(super) source: String,
    #[serde(default)]
    pub(super) interest: String,
    #[serde(default)]
    pub(super) is_fsw: bool,
    /// Appointment day, `YYYY-MM-DD`. Empty means today in Asia/Manila.
    #[serde(default)]
    pub(super) schedule_on: String,
    /// Appointment start, `HH:MM`. Empty means 09:00.
    #[serde(default)]
    pub(super) starts_at: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub(super) confirm_duplicate: bool,
    #[serde(default)]
    pub(super) partner_institution_id: String,
    // Web form details. Empty when the lead is captured from another screen.
    #[serde(default)]
    pub(super) middle_name: String,
    #[serde(default)]
    pub(super) home_address: String,
    #[serde(default)]
    pub(super) home_latitude: Option<f64>,
    #[serde(default)]
    pub(super) home_longitude: Option<f64>,
    #[serde(default)]
    pub(super) inquiry_type: String,
    #[serde(default)]
    pub(super) inquiry_other: String,
    #[serde(default)]
    pub(super) destination_country_id: String,
    /// True when the lead comes from the web form capture card, which requires
    /// a valid email, a phone with country code, an inquiry type and a destination.
    #[serde(default)]
    pub(super) webform: bool,
    /// Birthday, `YYYY-MM-DD`. Empty when not given.
    #[serde(default)]
    pub(super) date_of_birth: String,
    /// Social media accounts or links: facebook, instagram, tiktok, linkedin.
    #[serde(default)]
    pub(super) social_media: SocialMedia,
}

#[derive(Deserialize, Default)]
pub(super) struct SocialMedia {
    #[serde(default)]
    facebook: String,
    #[serde(default)]
    instagram: String,
    #[serde(default)]
    tiktok: String,
    #[serde(default)]
    linkedin: String,
}

#[derive(Deserialize)]
struct PatchLead {
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    last_name: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    phone: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    interest: Option<String>,
    #[serde(default)]
    is_fsw: Option<bool>,
    #[serde(default)]
    stage: Option<String>,
    #[serde(default, deserialize_with = "optional_clear")]
    assigned_to: Option<Option<String>>,
    #[serde(default)]
    confirm_duplicate: bool,
    #[serde(default)]
    middle_name: Option<String>,
    #[serde(default)]
    partner_institution_id: Option<String>,
    #[serde(default)]
    nationality_country_id: Option<String>,
    #[serde(default)]
    residence_country_id: Option<String>,
    #[serde(default)]
    preferred_language: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    home_address: Option<String>,
    #[serde(default)]
    score: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct LeadRow {
    id: String,
    lead_no: String,
    first_name: String,
    middle_name: String,
    last_name: String,
    email: String,
    phone: String,
    nationality: String,
    residence: String,
    preferred_language: String,
    timezone: String,
    source: String,
    interest: String,
    stage: String,
    status: String,
    is_fsw: bool,
    score: i32,
    assigned_to: Option<String>,
    assignee_name: String,
    created_by_name: String,
    client_no: String,
    partner_name: String,
    partner_kind: String,
    created_at: String,
    updated_at: String,
    partner_institution_id: String,
    nationality_country_id: String,
    residence_country_id: String,
    home_address: String,
    deadline_at: String,
    deadline_passed: bool,
}

#[derive(serde::Serialize)]
pub(super) struct LeadBody {
    id: String,
    lead_no: String,
    first_name: String,
    middle_name: String,
    last_name: String,
    email: String,
    phone: String,
    nationality: String,
    residence: String,
    preferred_language: String,
    timezone: String,
    source: String,
    interest: String,
    stage: String,
    status: String,
    is_fsw: bool,
    score: i32,
    assigned_to: Option<String>,
    assignee_name: String,
    created_by_name: String,
    client_no: String,
    partner_name: String,
    partner_kind: String,
    created_at: String,
    updated_at: String,
    /// Set on create. Names the officer, or says nobody was available that day.
    #[serde(default)]
    assignment_note: String,
    comments: Vec<LeadComment>,
    assignments: Vec<LeadAssignment>,
    schedules: Vec<LeadSchedule>,
    events: Vec<LeadEvent>,
    engagements: Vec<LeadEngagement>,
    partner_institution_id: String,
    nationality_country_id: String,
    residence_country_id: String,
    home_address: String,
    stage_changes: Vec<LeadStageChange>,
    /// 3 days after the latest assignment, or after creation when unassigned.
    #[serde(default)]
    deadline_at: String,
    /// True when the deadline has passed and the lead is still open.
    #[serde(default)]
    deadline_flagged: bool,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadStageChange {
    id: String,
    from_stage: String,
    to_stage: String,
    reason: String,
    changed_by: String,
    changed_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadEngagement {
    id: String,
    kind: String,
    summary: String,
    staff: String,
    occurred_at: String,
}

#[derive(Deserialize)]
struct CommentBody {
    #[serde(default)]
    body: String,
}

#[derive(Deserialize)]
struct ReassignBody {
    #[serde(default)]
    to_staff_id: String,
    #[serde(default)]
    reason: String,
}

#[derive(Deserialize)]
struct ScheduleBody {
    #[serde(default)]
    slot: String,
}

#[derive(Deserialize)]
struct EngagementBody {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    summary: String,
}

#[derive(serde::Serialize)]
struct ConvertedBody {
    id: String,
    client_no: String,
    /// "queued", "skipped_no_email", or null when no welcome email applies.
    welcome_email_status: Option<String>,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct ClientBody {
    id: String,
    client_no: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    stage: String,
    case_officer: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadComment {
    author: String,
    body: String,
    created_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadAssignment {
    from_name: String,
    to_name: String,
    reason: String,
    assigned_by: String,
    assigned_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadSchedule {
    officer: String,
    starts_at: String,
    ends_at: String,
    location: String,
    status: String,
    notes: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadEvent {
    name: String,
    registered_at: String,
    attended: bool,
}

#[derive(serde::Serialize)]
pub(super) struct ErrorBody {
    pub(super) error: String,
    pub(super) message: String,
}

pub(super) struct Caller {
    pub(super) staff_id: String,
    pub(super) branch_id: String,
    pub(super) role: String,
    pub(super) sees_all: bool,
}

pub(super) struct Draft {
    pub(super) first_name: String,
    pub(super) last_name: String,
    pub(super) email: String,
    pub(super) phone: Option<String>,
    pub(super) source_id: Option<String>,
    pub(super) interest: String,
    pub(super) is_fsw: bool,
    pub(super) schedule_on: Option<String>,
    /// Start time sent by the capture form. Kept for compatibility; the calendar
    /// slot is now chosen by automatic distribution.
    #[allow(dead_code)]
    pub(super) starts_at: String,
    pub(super) partner_institution_id: Option<String>,
    pub(super) middle_name: Option<String>,
    pub(super) home_address: String,
    pub(super) home_pin: Option<(f64, f64)>,
    pub(super) inquiry_type: String,
    pub(super) inquiry_other: String,
    pub(super) destination_country_id: Option<String>,
    pub(super) date_of_birth: Option<String>,
    pub(super) social_media: serde_json::Value,
}

/// Map pin of the home address: latitude and longitude.
type Pin = (f64, f64);

/// Inquiry types offered on the web form.
const INQUIRY_TYPES: [&str; 5] = ["student", "tourist", "owp", "eeprofile", "other"];

pub(super) enum WriteError {
    Http((StatusCode, Json<ErrorBody>)),
    Unique,
}

#[derive(Deserialize)]
struct LeadListQuery {
    #[serde(default)]
    sort: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    stage: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    date_from: String,
    #[serde(default)]
    date_to: String,
    #[serde(default)]
    page: Option<u32>,
    #[serde(default)]
    limit: Option<u32>,
    /// Rows per page (10, 25, 50, 100). Takes precedence over `limit`.
    #[serde(default)]
    per_page: Option<u32>,
    /// Staff id of the person who encoded (created) the lead.
    #[serde(default)]
    encoded_by: String,
    /// Staff id of the assignee, or `unassigned`.
    #[serde(default)]
    assigned_to: String,
    #[serde(default)]
    min_score: String,
    #[serde(default)]
    max_score: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct LeadListItem {
    id: String,
    lead_no: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    source: String,
    stage: String,
    status: String,
    score: i32,
    is_fsw: bool,
    assigned_to: Option<String>,
    assignee_name: String,
    created_by_name: String,
    assigned_by_name: String,
    created_at: String,
    assigned_at: String,
    assignment_source: String,
    #[serde(default)]
    deadline_at: String,
    #[serde(default)]
    deadline_flagged: bool,
}

#[derive(serde::Serialize)]
struct LeadListResponse {
    items: Vec<LeadListItem>,
    page: u32,
    limit: u32,
    per_page: u32,
    /// Total rows matching the filters and the caller's scope, across all pages.
    total: i64,
    has_more: bool,
}

/// Page sizes offered by the lead management tables.
const LEAD_LIST_PAGE_SIZES: [u32; 4] = [10, 25, 50, 100];

fn looks_like_uuid(value: &str) -> bool {
    let groups: Vec<&str> = value.split('-').collect();
    groups.len() == 5
        && [8usize, 4, 4, 4, 12]
            .iter()
            .zip(groups.iter())
            .all(|(width, group)| {
                group.len() == *width && group.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
}

fn optional_staff_filter(
    raw: &str,
    label: &str,
    allow_unassigned: bool,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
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

fn optional_score_filter(
    raw: &str,
    label: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<i32>()
        .map(|value| Some(value.to_string()))
        .map_err(|_| invalid(format!("{label} must be a whole number.")))
}

fn escape_like(value: &str) -> String {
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

fn optional_filter_day(
    raw: &str,
    label: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    calendar_day(trimmed).map_err(|_| invalid(format!("{label} must be YYYY-MM-DD.")))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<LeadListQuery>,
) -> Result<Json<LeadListResponse>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let sort = match query.sort.trim().to_ascii_lowercase().as_str() {
        "" | "encoded" => "encoded",
        "assigned" => "assigned",
        "top50" => "top50",
        _ => {
            return Err(invalid(
                "Sort must be 'encoded', 'assigned', or 'top50'.".to_owned(),
            ));
        }
    };
    let scope = match query.scope.trim().to_ascii_lowercase().as_str() {
        "" | "all" => "all",
        "mine" => "mine",
        "unassigned" => "unassigned",
        "my_assigned" => "my_assigned",
        _ => {
            return Err(invalid(
                "Scope must be 'all', 'mine', 'unassigned', or 'my_assigned'.".to_owned(),
            ));
        }
    };
    if scope == "my_assigned" && !has_sales_role(&state.db, &caller.staff_id).await? {
        return Err(forbidden());
    }
    let page = if sort == "top50" {
        1
    } else {
        query.page.unwrap_or(1).clamp(1, 1_000_000)
    };
    let limit = if sort == "top50" {
        query.per_page.or(query.limit).unwrap_or(50).clamp(1, 50)
    } else if let Some(per_page) = query.per_page {
        // Snap to the nearest offered page size.
        LEAD_LIST_PAGE_SIZES
            .iter()
            .copied()
            .min_by_key(|size| size.abs_diff(per_page))
            .unwrap_or(25)
    } else {
        query.limit.unwrap_or(50).clamp(1, 100)
    };
    let offset = i64::from(page - 1) * i64::from(limit);
    let limit_plus_one = i64::from(limit) + 1;
    let encoded_by = optional_staff_filter(&query.encoded_by, "Encoded by", false)?;
    let assigned_to = optional_staff_filter(&query.assigned_to, "Assigned to", true)?;
    let min_score = optional_score_filter(&query.min_score, "Minimum score")?;
    let max_score = optional_score_filter(&query.max_score, "Maximum score")?;

    let q_trimmed = query.q.trim();
    let q_pattern = if q_trimmed.is_empty() {
        None
    } else {
        Some(escape_like(q_trimmed))
    };
    let stage = {
        let s = query.stage.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("all") {
            None
        } else {
            Some(s.to_owned())
        }
    };
    let source = {
        let s = query.source.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("all") {
            None
        } else {
            Some(s.to_owned())
        }
    };
    let date_from = optional_filter_day(&query.date_from, "Start date")?;
    let date_to = optional_filter_day(&query.date_to, "End date")?;

    // Parameter slots:
    // $1: branch_id (always)
    // $2: sees_all (always bound; officers are limited to leads they captured or are assigned)
    // $3: staff_id (always bound)
    // Dynamic slots $4.. for optional filters so unused filters are omitted from SQL.
    let mut binds: Vec<String> = Vec::new();
    let mut build_filters = |ts_col: &str, record_binds: bool| -> String {
        let mut clauses = Vec::new();
        clauses.push("l.branch_id = $1::uuid".to_owned());
        clauses
            .push("($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)".to_owned());
        match scope {
            "mine" => clauses.push("(l.assigned_to = $3::uuid OR l.created_by = $3::uuid)".to_owned()),
            "unassigned" => clauses.push("l.assigned_to IS NULL".to_owned()),
            "my_assigned" => clauses.push("l.assigned_to = $3::uuid".to_owned()),
            _ => {}
        }
        if sort == "top50" {
            clauses.push("l.status NOT IN ('converted', 'lost')".to_owned());
        }
        let mut idx = 4usize;
        if let Some(ref pat) = q_pattern {
            if record_binds {
                binds.push(pat.clone());
            }
            clauses.push(format!(
                "((l.first_name || ' ' || l.last_name) ILIKE ${idx} ESCAPE '\\'                  OR l.lead_no ILIKE ${idx} ESCAPE '\\'                  OR COALESCE(l.email::text, '') ILIKE ${idx} ESCAPE '\\'                  OR COALESCE(l.phone, '') ILIKE ${idx} ESCAPE '\\')"
            ));
            idx += 1;
        }
        if let Some(ref st) = stage {
            if record_binds {
                binds.push(st.clone());
            }
            clauses.push(format!(
                "lower(COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END)) = lower(${idx})"
            ));
            idx += 1;
        }
        if let Some(ref src) = source {
            if record_binds {
                binds.push(src.clone());
            }
            clauses.push(format!("lower(COALESCE(src.name, '')) = lower(${idx})"));
            idx += 1;
        }
        if let Some(ref df) = date_from {
            if record_binds {
                binds.push(df.clone());
            }
            clauses.push(format!(
                "{ts_col} >= (${idx}::date::timestamp AT TIME ZONE 'Asia/Manila')"
            ));
            idx += 1;
        }
        if let Some(ref dt) = date_to {
            if record_binds {
                binds.push(dt.clone());
            }
            clauses.push(format!(
                "{ts_col} < ((${idx}::date + 1)::timestamp AT TIME ZONE 'Asia/Manila')"
            ));
            idx += 1;
        }
        if let Some(ref creator) = encoded_by {
            if record_binds {
                binds.push(creator.clone());
            }
            clauses.push(format!("l.created_by = ${idx}::uuid"));
            idx += 1;
        }
        if let Some(ref assignee) = assigned_to {
            if assignee == "unassigned" {
                clauses.push("l.assigned_to IS NULL".to_owned());
            } else {
                if record_binds {
                    binds.push(assignee.clone());
                }
                clauses.push(format!("l.assigned_to = ${idx}::uuid"));
                idx += 1;
            }
        }
        if let Some(ref low) = min_score {
            if record_binds {
                binds.push(low.clone());
            }
            clauses.push(format!("l.rank_score >= ${idx}::int"));
            idx += 1;
        }
        if let Some(ref high) = max_score {
            if record_binds {
                binds.push(high.clone());
            }
            clauses.push(format!("l.rank_score <= ${idx}::int"));
        }
        clauses.join(" AND ")
    };

    // Count SQL is built up front so the filter closure is done before `binds` is read.
    let count_sql = if sort == "encoded" || sort == "top50" {
        let where_sql = build_filters("l.created_at", false);
        format!(
            r#"
            SELECT COUNT(*)
            FROM leads l
            LEFT JOIN lead_sources src ON src.id = l.source_id
            LEFT JOIN stages st ON st.id = l.stage_id
            WHERE {where_sql}
            "#
        )
    } else {
        let where_history = build_filters("la.assigned_at", false);
        let where_fallback = build_filters("l.updated_at", false);
        format!(
            r#"
            SELECT COUNT(*)
            FROM (
                SELECT l.id
                FROM lead_assignments la
                JOIN leads l ON l.id = la.lead_id
                LEFT JOIN lead_sources src ON src.id = l.source_id
                LEFT JOIN stages st ON st.id = l.stage_id
                WHERE l.assigned_to IS NOT NULL
                  AND NOT EXISTS (
                      SELECT 1
                      FROM lead_assignments newer
                      WHERE newer.lead_id = la.lead_id
                        AND (
                            newer.assigned_at > la.assigned_at
                            OR (newer.assigned_at = la.assigned_at AND newer.id > la.id)
                        )
                  )
                  AND {where_history}
                UNION ALL
                SELECT l.id
                FROM leads l
                LEFT JOIN lead_sources src ON src.id = l.source_id
                LEFT JOIN stages st ON st.id = l.stage_id
                WHERE l.assigned_to IS NOT NULL
                  AND NOT EXISTS (
                      SELECT 1 FROM lead_assignments la WHERE la.lead_id = l.id
                  )
                  AND {where_fallback}
            ) counted
            "#
        )
    };

    let mut rows: Vec<LeadListItem> = if sort == "encoded" || sort == "top50" {
        let where_sql = build_filters("l.created_at", true);
        let order_by = if sort == "top50" {
            "l.rank_score DESC, l.created_at DESC, l.id DESC"
        } else {
            "l.created_at DESC, l.id DESC"
        };
        let limit_slot = 4 + binds.len();
        let offset_slot = limit_slot + 1;
        let sql = format!(
            r#"
            SELECT l.id::text AS id,
                   l.lead_no,
                   l.first_name,
                   l.last_name,
                   COALESCE(l.email::text, '') AS email,
                   COALESCE(l.phone, '') AS phone,
                   COALESCE(src.name, '') AS source,
                   COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
                   l.status,
                   l.rank_score AS score,
                   l.is_fsw,
                   l.assigned_to::text AS assigned_to,
                   COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
                   COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
                   ''::text AS assigned_by_name,
                   to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
                   ''::text AS assigned_at,
                   ''::text AS assignment_source,
                   COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS deadline_at,
                   (l.deadline_at IS NOT NULL AND now() > l.deadline_at AND l.status NOT IN ('converted', 'lost')) AS deadline_flagged
            FROM leads l
            LEFT JOIN lead_sources src ON src.id = l.source_id
            LEFT JOIN stages st ON st.id = l.stage_id
            LEFT JOIN staff_users u ON u.id = l.assigned_to
            LEFT JOIN staff_users creator ON creator.id = l.created_by
            WHERE {where_sql}
            ORDER BY {order_by}
            LIMIT ${limit_slot} OFFSET ${offset_slot}
            "#
        );
        let mut q = sqlx::query_as::<_, LeadListItem>(sqlx::AssertSqlSafe(sql))
            .bind(&caller.branch_id)
            .bind(caller.sees_all)
            .bind(&caller.staff_id);
        for value in &binds {
            q = q.bind(value);
        }
        let fetch_limit = if sort == "top50" {
            i64::from(limit)
        } else {
            limit_plus_one
        };
        q.bind(fetch_limit)
            .bind(offset)
            .fetch_all(&state.db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead list (encoded) failed");
                unexpected()
            })?
    } else {
        // Branch 1: leads with assignment history, ordered by latest lead_assignments.assigned_at.
        // Branch 2: assigned leads without history rows, falling back to leads.updated_at.
        let where_history = build_filters("la.assigned_at", true);
        let where_fallback = build_filters("l.updated_at", false);
        let fetch_cap = offset + limit_plus_one;
        let cap_slot = 4 + binds.len();
        let limit_slot = cap_slot + 1;
        let offset_slot = cap_slot + 2;
        let sql = format!(
            r#"
            SELECT merged.id::text AS id,
                   merged.lead_no,
                   merged.first_name,
                   merged.last_name,
                   merged.email,
                   merged.phone,
                   merged.source,
                   merged.stage,
                   merged.status,
                   merged.score,
                   merged.is_fsw,
                   merged.assigned_to,
                   merged.assignee_name,
                   merged.created_by_name,
                   merged.assigned_by_name,
                   to_char(merged.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
                   to_char(merged.sort_ts AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS assigned_at,
                   merged.assignment_source,
                   merged.deadline_at,
                   merged.deadline_flagged
            FROM (
                (
                    SELECT l.id,
                           l.lead_no,
                           l.first_name,
                           l.last_name,
                           COALESCE(l.email::text, '') AS email,
                           COALESCE(l.phone, '') AS phone,
                           COALESCE(src.name, '') AS source,
                           COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
                           l.status,
                           l.rank_score AS score,
                           l.is_fsw,
                           l.assigned_to::text AS assigned_to,
                           COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
                           COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
                           COALESCE(trim(assigner.first_name || ' ' || assigner.last_name), '') AS assigned_by_name,
                           l.created_at,
                           la.assigned_at AS sort_ts,
                           'history'::text AS assignment_source,
                           COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS deadline_at,
                           (l.deadline_at IS NOT NULL AND now() > l.deadline_at AND l.status NOT IN ('converted', 'lost')) AS deadline_flagged
                    FROM lead_assignments la
                    JOIN leads l ON l.id = la.lead_id
                    LEFT JOIN lead_sources src ON src.id = l.source_id
                    LEFT JOIN stages st ON st.id = l.stage_id
                    LEFT JOIN staff_users u ON u.id = l.assigned_to
                    LEFT JOIN staff_users creator ON creator.id = l.created_by
                    LEFT JOIN staff_users assigner ON assigner.id = la.assigned_by
                    WHERE l.assigned_to IS NOT NULL
                      AND NOT EXISTS (
                          SELECT 1
                          FROM lead_assignments newer
                          WHERE newer.lead_id = la.lead_id
                            AND (
                                newer.assigned_at > la.assigned_at
                                OR (newer.assigned_at = la.assigned_at AND newer.id > la.id)
                            )
                      )
                      AND {where_history}
                    ORDER BY la.assigned_at DESC, la.id DESC
                    LIMIT ${cap_slot}
                )
                UNION ALL
                (
                    SELECT l.id,
                           l.lead_no,
                           l.first_name,
                           l.last_name,
                           COALESCE(l.email::text, '') AS email,
                           COALESCE(l.phone, '') AS phone,
                           COALESCE(src.name, '') AS source,
                           COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
                           l.status,
                           l.rank_score AS score,
                           l.is_fsw,
                           l.assigned_to::text AS assigned_to,
                           COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
                           COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
                           ''::text AS assigned_by_name,
                           l.created_at,
                           l.updated_at AS sort_ts,
                           'fallback'::text AS assignment_source,
                           COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS deadline_at,
                           (l.deadline_at IS NOT NULL AND now() > l.deadline_at AND l.status NOT IN ('converted', 'lost')) AS deadline_flagged
                    FROM leads l
                    LEFT JOIN lead_sources src ON src.id = l.source_id
                    LEFT JOIN stages st ON st.id = l.stage_id
                    LEFT JOIN staff_users u ON u.id = l.assigned_to
                    LEFT JOIN staff_users creator ON creator.id = l.created_by
                    WHERE l.assigned_to IS NOT NULL
                      AND NOT EXISTS (
                          SELECT 1 FROM lead_assignments la WHERE la.lead_id = l.id
                      )
                      AND {where_fallback}
                    ORDER BY l.updated_at DESC, l.id DESC
                    LIMIT ${cap_slot}
                )
            ) merged
            ORDER BY merged.sort_ts DESC, merged.id DESC
            LIMIT ${limit_slot} OFFSET ${offset_slot}
            "#
        );
        let mut q = sqlx::query_as::<_, LeadListItem>(sqlx::AssertSqlSafe(sql))
            .bind(&caller.branch_id)
            .bind(caller.sees_all)
            .bind(&caller.staff_id);
        for value in &binds {
            q = q.bind(value);
        }
        q.bind(fetch_cap)
            .bind(limit_plus_one)
            .bind(offset)
            .fetch_all(&state.db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead list (assigned) failed");
                unexpected()
            })?
    };

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.truncate(limit as usize);
    }

    // Total matching rows for "Showing a to b of N" and page counts.
    let mut count_query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_sql))
        .bind(&caller.branch_id)
        .bind(caller.sees_all)
        .bind(&caller.staff_id);
    for value in &binds {
        count_query = count_query.bind(value);
    }
    let total: i64 = count_query
        .fetch_one(&state.db)
        .await
    .map_err(|error| {
        tracing::error!(%error, "lead list count failed");
        unexpected()
    })?;
    let total = if sort == "top50" { total.min(50) } else { total };
    let has_more = has_more || offset + (rows.len() as i64) < total;

    Ok(Json(LeadListResponse {
        items: rows,
        page,
        limit,
        per_page: limit,
        total,
        has_more,
    }))
}


#[derive(Deserialize)]
struct CoCountQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    date_from: String,
    #[serde(default)]
    date_to: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct CoAssignmentCountItem {
    staff_id: String,
    officer_name: String,
    email: String,
    active_leads: i64,
    converted_leads: i64,
    total_assigned_leads: i64,
    assignment_events: i64,
    last_assigned_at: String,
}

#[derive(serde::Serialize)]
struct CoAssignmentCountResponse {
    items: Vec<CoAssignmentCountItem>,
    total_officers: usize,
    total_active_leads: i64,
    total_assigned_leads: i64,
    total_assignment_events: i64,
}

async fn co_assignment_counts(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CoCountQuery>,
) -> Result<Json<CoAssignmentCountResponse>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let q_trimmed = query.q.trim();
    let q_pattern = if q_trimmed.is_empty() {
        None
    } else {
        Some(escape_like(q_trimmed))
    };
    let date_from = optional_filter_day(&query.date_from, "Start date")?;
    let date_to = optional_filter_day(&query.date_to, "End date")?;

    let mut binds: Vec<String> = Vec::new();
    let mut idx = 4usize;

    let mut officer_clauses = vec![
        "a.branch_id = $1::uuid".to_owned(),
        "r.code = 'case_officer'".to_owned(),
    ];
    if let Some(ref pat) = q_pattern {
        binds.push(pat.clone());
        officer_clauses.push(format!(
            "((u.first_name || ' ' || u.last_name) ILIKE ${idx} ESCAPE '\\' OR COALESCE(u.email::text, '') ILIKE ${idx} ESCAPE '\\')"
        ));
        idx += 1;
    }

    let mut event_date_clauses: Vec<String> = Vec::new();
    if let Some(ref df) = date_from {
        binds.push(df.clone());
        event_date_clauses.push(format!(
            "la.assigned_at >= (${idx}::date::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
        idx += 1;
    }
    if let Some(ref dt) = date_to {
        binds.push(dt.clone());
        event_date_clauses.push(format!(
            "la.assigned_at < ((${idx}::date + 1)::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
    }
    let event_date_sql = if event_date_clauses.is_empty() {
        String::new()
    } else {
        format!("AND {}", event_date_clauses.join(" AND "))
    };
    let officer_where = officer_clauses.join(" AND ");

    let sql = format!(
        r#"
        WITH officers AS (
            SELECT DISTINCT u.id,
                   trim(u.first_name || ' ' || u.last_name) AS officer_name,
                   COALESCE(u.email::text, '') AS email
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id
            JOIN roles r ON r.id = a.role_id
            WHERE {officer_where}
        ),
        lead_stats AS (
            SELECT l.assigned_to AS staff_id,
                   COUNT(*) FILTER (WHERE l.status NOT IN ('converted', 'lost'))::bigint AS active_leads,
                   COUNT(*) FILTER (WHERE l.status = 'converted')::bigint AS converted_leads,
                   COUNT(*)::bigint AS total_assigned_leads
            FROM leads l
            WHERE l.branch_id = $1::uuid
              AND l.assigned_to IS NOT NULL
              AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)
            GROUP BY l.assigned_to
        ),
        event_stats AS (
            SELECT la.to_staff_id AS staff_id,
                   COUNT(*)::bigint AS assignment_events,
                   MAX(la.assigned_at) AS last_assigned_at
            FROM lead_assignments la
            JOIN leads l ON l.id = la.lead_id
            WHERE l.branch_id = $1::uuid
              AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)
              {event_date_sql}
            GROUP BY la.to_staff_id
        )
        SELECT o.id::text AS staff_id,
               o.officer_name,
               o.email,
               COALESCE(ls.active_leads, 0)::bigint AS active_leads,
               COALESCE(ls.converted_leads, 0)::bigint AS converted_leads,
               COALESCE(ls.total_assigned_leads, 0)::bigint AS total_assigned_leads,
               COALESCE(es.assignment_events, 0)::bigint AS assignment_events,
               COALESCE(to_char(es.last_assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS last_assigned_at
        FROM officers o
        LEFT JOIN lead_stats ls ON ls.staff_id = o.id
        LEFT JOIN event_stats es ON es.staff_id = o.id
        ORDER BY total_assigned_leads DESC, assignment_events DESC, o.officer_name ASC
        "#
    );

    let mut q = sqlx::query_as::<_, CoAssignmentCountItem>(sqlx::AssertSqlSafe(sql))
        .bind(&caller.branch_id)
        .bind(caller.sees_all)
        .bind(&caller.staff_id);
    for value in &binds {
        q = q.bind(value);
    }
    let items = q.fetch_all(&state.db).await.map_err(|error| {
        tracing::error!(%error, "co assignment counts query failed");
        unexpected()
    })?;

    let total_officers = items.len();
    let total_active_leads = items.iter().map(|i| i.active_leads).sum();
    let total_assigned_leads = items.iter().map(|i| i.total_assigned_leads).sum();
    let total_assignment_events = items.iter().map(|i| i.assignment_events).sum();

    Ok(Json(CoAssignmentCountResponse {
        items,
        total_officers,
        total_active_leads,
        total_assigned_leads,
        total_assignment_events,
    }))
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct CoEngagementCountItem {
    staff_id: String,
    officer_name: String,
    email: String,
    total_engagements: i64,
    leads_engaged: i64,
    calls: i64,
    meetings: i64,
    emails: i64,
    chats: i64,
    visits: i64,
    other: i64,
    last_engaged_at: String,
}

#[derive(serde::Serialize)]
struct CoEngagementCountResponse {
    items: Vec<CoEngagementCountItem>,
    total_officers: usize,
    total_engagements: i64,
}

async fn co_engagement_counts(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CoCountQuery>,
) -> Result<Json<CoEngagementCountResponse>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let q_trimmed = query.q.trim();
    let q_pattern = if q_trimmed.is_empty() {
        None
    } else {
        Some(escape_like(q_trimmed))
    };
    let kind_filter = {
        let raw = query.kind.trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("all") {
            None
        } else {
            Some(engagement_kind(raw)?)
        }
    };
    let date_from = optional_filter_day(&query.date_from, "Start date")?;
    let date_to = optional_filter_day(&query.date_to, "End date")?;

    let mut binds: Vec<String> = Vec::new();
    let mut idx = 4usize;

    let mut officer_clauses = vec![
        "a.branch_id = $1::uuid".to_owned(),
        "r.code = 'case_officer'".to_owned(),
    ];
    if let Some(ref pat) = q_pattern {
        binds.push(pat.clone());
        officer_clauses.push(format!(
            "((u.first_name || ' ' || u.last_name) ILIKE ${idx} ESCAPE '\\' OR COALESCE(u.email::text, '') ILIKE ${idx} ESCAPE '\\')"
        ));
        idx += 1;
    }

    let mut eng_clauses: Vec<String> = Vec::new();
    if let Some(ref kind) = kind_filter {
        binds.push(kind.clone());
        eng_clauses.push(format!("e.kind = ${idx}"));
        idx += 1;
    }
    if let Some(ref df) = date_from {
        binds.push(df.clone());
        eng_clauses.push(format!(
            "e.occurred_at >= (${idx}::date::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
        idx += 1;
    }
    if let Some(ref dt) = date_to {
        binds.push(dt.clone());
        eng_clauses.push(format!(
            "e.occurred_at < ((${idx}::date + 1)::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
    }
    let eng_where_extra = if eng_clauses.is_empty() {
        String::new()
    } else {
        format!("AND {}", eng_clauses.join(" AND "))
    };
    let officer_where = officer_clauses.join(" AND ");

    let sql = format!(
        r#"
        WITH officers AS (
            SELECT DISTINCT u.id,
                   trim(u.first_name || ' ' || u.last_name) AS officer_name,
                   COALESCE(u.email::text, '') AS email
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id
            JOIN roles r ON r.id = a.role_id
            WHERE {officer_where}
        ),
        eng_stats AS (
            SELECT e.staff_id,
                   COUNT(*)::bigint AS total_engagements,
                   COUNT(DISTINCT e.lead_id)::bigint AS leads_engaged,
                   COUNT(*) FILTER (WHERE e.kind = 'call')::bigint AS calls,
                   COUNT(*) FILTER (WHERE e.kind = 'meeting')::bigint AS meetings,
                   COUNT(*) FILTER (WHERE e.kind = 'email')::bigint AS emails,
                   COUNT(*) FILTER (WHERE e.kind = 'chat')::bigint AS chats,
                   COUNT(*) FILTER (WHERE e.kind = 'visit')::bigint AS visits,
                   COUNT(*) FILTER (WHERE e.kind = 'other')::bigint AS other,
                   MAX(e.occurred_at) AS last_engaged_at
            FROM lead_engagements e
            JOIN leads l ON l.id = e.lead_id
            WHERE l.branch_id = $1::uuid
              AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid OR e.staff_id = $3::uuid)
              {eng_where_extra}
            GROUP BY e.staff_id
        )
        SELECT o.id::text AS staff_id,
               o.officer_name,
               o.email,
               COALESCE(es.total_engagements, 0)::bigint AS total_engagements,
               COALESCE(es.leads_engaged, 0)::bigint AS leads_engaged,
               COALESCE(es.calls, 0)::bigint AS calls,
               COALESCE(es.meetings, 0)::bigint AS meetings,
               COALESCE(es.emails, 0)::bigint AS emails,
               COALESCE(es.chats, 0)::bigint AS chats,
               COALESCE(es.visits, 0)::bigint AS visits,
               COALESCE(es.other, 0)::bigint AS other,
               COALESCE(to_char(es.last_engaged_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS last_engaged_at
        FROM officers o
        LEFT JOIN eng_stats es ON es.staff_id = o.id
        ORDER BY total_engagements DESC, leads_engaged DESC, o.officer_name ASC
        "#
    );

    let mut q = sqlx::query_as::<_, CoEngagementCountItem>(sqlx::AssertSqlSafe(sql))
        .bind(&caller.branch_id)
        .bind(caller.sees_all)
        .bind(&caller.staff_id);
    for value in &binds {
        q = q.bind(value);
    }
    let items = q.fetch_all(&state.db).await.map_err(|error| {
        tracing::error!(%error, "co engagement counts query failed");
        unexpected()
    })?;

    let total_officers = items.len();
    let total_engagements = items.iter().map(|i| i.total_engagements).sum();

    Ok(Json(CoEngagementCountResponse {
        items,
        total_officers,
        total_engagements,
    }))
}

#[derive(Deserialize)]
struct EngagementFeedQuery {
    #[serde(default)]
    scope: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    date_from: String,
    #[serde(default)]
    date_to: String,
    #[serde(default)]
    page: Option<u32>,
    #[serde(default)]
    limit: Option<u32>,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct EngagementFeedItem {
    id: String,
    lead_id: String,
    lead_no: String,
    lead_name: String,
    stage: String,
    staff_id: String,
    staff_name: String,
    assignee_name: String,
    kind: String,
    summary: String,
    occurred_at: String,
}

#[derive(serde::Serialize)]
struct EngagementFeedResponse {
    items: Vec<EngagementFeedItem>,
    page: u32,
    limit: u32,
    has_more: bool,
}

async fn list_engagements(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<EngagementFeedQuery>,
) -> Result<Json<EngagementFeedResponse>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let scope = match query.scope.trim().to_ascii_lowercase().as_str() {
        "" | "all" => "all",
        "mine" => "mine",
        _ => return Err(invalid("Scope must be 'all' or 'mine'.".to_owned())),
    };
    let page = query.page.unwrap_or(1).max(1);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let offset = i64::from(page - 1) * i64::from(limit);
    let limit_plus_one = i64::from(limit) + 1;

    let q_trimmed = query.q.trim();
    let q_pattern = if q_trimmed.is_empty() {
        None
    } else {
        Some(escape_like(q_trimmed))
    };
    let kind_filter = {
        let raw = query.kind.trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("all") {
            None
        } else {
            Some(engagement_kind(raw)?)
        }
    };
    let date_from = optional_filter_day(&query.date_from, "Start date")?;
    let date_to = optional_filter_day(&query.date_to, "End date")?;

    let mut binds: Vec<String> = Vec::new();
    let mut clauses = vec![
        "l.branch_id = $1::uuid".to_owned(),
        "($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid OR e.staff_id = $3::uuid)".to_owned(),
    ];
    if scope == "mine" {
        clauses.push("(e.staff_id = $3::uuid OR l.assigned_to = $3::uuid)".to_owned());
    }
    let mut idx = 4usize;
    if let Some(ref pat) = q_pattern {
        binds.push(pat.clone());
        clauses.push(format!(
            "((l.first_name || ' ' || l.last_name) ILIKE ${idx} ESCAPE '\\' OR l.lead_no ILIKE ${idx} ESCAPE '\\' OR e.summary ILIKE ${idx} ESCAPE '\\' OR (u.first_name || ' ' || u.last_name) ILIKE ${idx} ESCAPE '\\')"
        ));
        idx += 1;
    }
    if let Some(ref kind) = kind_filter {
        binds.push(kind.clone());
        clauses.push(format!("e.kind = ${idx}"));
        idx += 1;
    }
    if let Some(ref df) = date_from {
        binds.push(df.clone());
        clauses.push(format!(
            "e.occurred_at >= (${idx}::date::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
        idx += 1;
    }
    if let Some(ref dt) = date_to {
        binds.push(dt.clone());
        clauses.push(format!(
            "e.occurred_at < ((${idx}::date + 1)::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
        idx += 1;
    }
    let limit_slot = idx;
    let offset_slot = idx + 1;
    let where_sql = clauses.join(" AND ");

    let sql = format!(
        r#"
        SELECT e.id::text AS id,
               l.id::text AS lead_id,
               l.lead_no,
               trim(l.first_name || ' ' || l.last_name) AS lead_name,
               COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
               e.staff_id::text AS staff_id,
               trim(u.first_name || ' ' || u.last_name) AS staff_name,
               COALESCE(trim(assignee.first_name || ' ' || assignee.last_name), '') AS assignee_name,
               e.kind,
               e.summary,
               to_char(e.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS occurred_at
        FROM lead_engagements e
        JOIN leads l ON l.id = e.lead_id
        JOIN staff_users u ON u.id = e.staff_id
        LEFT JOIN stages st ON st.id = l.stage_id
        LEFT JOIN staff_users assignee ON assignee.id = l.assigned_to
        WHERE {where_sql}
        ORDER BY e.occurred_at DESC, e.id DESC
        LIMIT ${limit_slot} OFFSET ${offset_slot}
        "#
    );

    let mut q = sqlx::query_as::<_, EngagementFeedItem>(sqlx::AssertSqlSafe(sql))
        .bind(&caller.branch_id)
        .bind(caller.sees_all)
        .bind(&caller.staff_id);
    for value in &binds {
        q = q.bind(value);
    }
    let mut rows = q
        .bind(limit_plus_one)
        .bind(offset)
        .fetch_all(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead engagements feed query failed");
            unexpected()
        })?;

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.truncate(limit as usize);
    }

    Ok(Json(EngagementFeedResponse {
        items: rows,
        page,
        limit,
        has_more,
    }))
}

#[derive(Deserialize)]
struct ReassignmentListQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    date_from: String,
    #[serde(default)]
    date_to: String,
    #[serde(default)]
    page: Option<u32>,
    #[serde(default)]
    limit: Option<u32>,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct ReassignmentHistoryItem {
    id: String,
    lead_id: String,
    lead_no: String,
    lead_name: String,
    stage: String,
    from_staff_name: String,
    to_staff_name: String,
    assigned_by_name: String,
    reason: String,
    assigned_at: String,
}

#[derive(serde::Serialize)]
struct ReassignmentHistoryResponse {
    items: Vec<ReassignmentHistoryItem>,
    page: u32,
    limit: u32,
    has_more: bool,
}

async fn list_reassignments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<ReassignmentListQuery>,
) -> Result<Json<ReassignmentHistoryResponse>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let page = query.page.unwrap_or(1).max(1);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let offset = i64::from(page - 1) * i64::from(limit);
    let limit_plus_one = i64::from(limit) + 1;

    let q_trimmed = query.q.trim();
    let q_pattern = if q_trimmed.is_empty() {
        None
    } else {
        Some(escape_like(q_trimmed))
    };
    let date_from = optional_filter_day(&query.date_from, "Start date")?;
    let date_to = optional_filter_day(&query.date_to, "End date")?;

    let mut binds: Vec<String> = Vec::new();
    let mut clauses = vec![
        "l.branch_id = $1::uuid".to_owned(),
        "($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid OR la.from_staff_id = $3::uuid OR la.to_staff_id = $3::uuid OR la.assigned_by = $3::uuid)".to_owned(),
    ];
    let mut idx = 4usize;
    if let Some(ref pat) = q_pattern {
        binds.push(pat.clone());
        clauses.push(format!(
            "((l.first_name || ' ' || l.last_name) ILIKE ${idx} ESCAPE '\\' OR l.lead_no ILIKE ${idx} ESCAPE '\\' OR COALESCE(la.reason, '') ILIKE ${idx} ESCAPE '\\' OR COALESCE(trim(from_u.first_name || ' ' || from_u.last_name), '') ILIKE ${idx} ESCAPE '\\' OR trim(to_u.first_name || ' ' || to_u.last_name) ILIKE ${idx} ESCAPE '\\' OR trim(by_u.first_name || ' ' || by_u.last_name) ILIKE ${idx} ESCAPE '\\')"
        ));
        idx += 1;
    }
    if let Some(ref df) = date_from {
        binds.push(df.clone());
        clauses.push(format!(
            "la.assigned_at >= (${idx}::date::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
        idx += 1;
    }
    if let Some(ref dt) = date_to {
        binds.push(dt.clone());
        clauses.push(format!(
            "la.assigned_at < ((${idx}::date + 1)::timestamp AT TIME ZONE 'Asia/Manila')"
        ));
        idx += 1;
    }
    let limit_slot = idx;
    let offset_slot = idx + 1;
    let where_sql = clauses.join(" AND ");

    let sql = format!(
        r#"
        SELECT la.id::text AS id,
               l.id::text AS lead_id,
               l.lead_no,
               trim(l.first_name || ' ' || l.last_name) AS lead_name,
               COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
               COALESCE(trim(from_u.first_name || ' ' || from_u.last_name), '') AS from_staff_name,
               trim(to_u.first_name || ' ' || to_u.last_name) AS to_staff_name,
               trim(by_u.first_name || ' ' || by_u.last_name) AS assigned_by_name,
               COALESCE(la.reason, '') AS reason,
               to_char(la.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS assigned_at
        FROM lead_assignments la
        JOIN leads l ON l.id = la.lead_id
        LEFT JOIN staff_users from_u ON from_u.id = la.from_staff_id
        JOIN staff_users to_u ON to_u.id = la.to_staff_id
        JOIN staff_users by_u ON by_u.id = la.assigned_by
        LEFT JOIN stages st ON st.id = l.stage_id
        WHERE {where_sql}
        ORDER BY la.assigned_at DESC, la.id DESC
        LIMIT ${limit_slot} OFFSET ${offset_slot}
        "#
    );

    let mut q = sqlx::query_as::<_, ReassignmentHistoryItem>(sqlx::AssertSqlSafe(sql))
        .bind(&caller.branch_id)
        .bind(caller.sees_all)
        .bind(&caller.staff_id);
    for value in &binds {
        q = q.bind(value);
    }
    let mut rows = q
        .bind(limit_plus_one)
        .bind(offset)
        .fetch_all(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead reassignments history query failed");
            unexpected()
        })?;

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.truncate(limit as usize);
    }

    Ok(Json(ReassignmentHistoryResponse {
        items: rows,
        page,
        limit,
        has_more,
    }))
}

async fn has_sales_role(
    db: &PgPool,
    staff_id: &str,
) -> Result<bool, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM staff_assignments a
            JOIN roles r ON r.id = a.role_id
            WHERE a.staff_id = $1::uuid
              AND r.code IN ('case_officer', 'sales_manager', 'admin')
        )
        "#,
    )
    .bind(staff_id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "sales role lookup failed");
        unexpected()
    })
}

async fn create(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateLead>,
) -> Result<(StatusCode, Json<LeadBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let draft = draft_from_create(&state.db, &caller, &body).await?;
    reject_duplicates(&state.db, &draft.email, draft.phone.as_deref(), None).await?;
    for attempt in 0..2 {
        match insert_lead(&state.db, &caller, &draft, &ip, None).await {
            Ok(lead) => {
                after_create(&state, &caller, &lead).await;
                return Ok((StatusCode::CREATED, Json(lead)));
            }
            Err(WriteError::Unique) if attempt == 0 => continue,
            Err(WriteError::Unique) => return Err(unexpected()),
            Err(WriteError::Http(error)) => return Err(error),
        }
    }
    Err(unexpected())
}

async fn one(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let Some(row) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead view transaction failed");
        unexpected()
    })?;
    write_audit(&mut tx, &caller, "viewed", &id, serde_json::json!({}), &ip).await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead view commit failed");
        unexpected()
    })?;
    Ok(Json(present(&state.db, row, &caller.branch_id).await?))
}

async fn update(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchLead>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let Some(current) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    if current.status == "converted" && !manages_leads(&state.db, &caller.staff_id).await? {
        return Err(readonly_lead());
    }
    let next = apply_patch(&state.db, &caller, &current, &body).await?;
    let stage_changed = body
        .stage
        .as_ref()
        .is_some_and(|stage| stage != &current.stage);
    let assignee_changed = next.assigned_to != current.assigned_to;
    if !body.confirm_duplicate && (next.email != current.email || next.phone != current.phone) {
        reject_duplicates(
            &state.db,
            &next.email,
            empty_as_none(&next.phone),
            Some(&id),
        )
        .await?;
    }
    let meta = changed_meta(
        &current,
        &next,
        body.stage.as_deref(),
        body.source.as_deref(),
    );
    save_patch(&state.db, &caller, &id, &current, &next, &meta, &ip).await?;
    let Some(row) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(unexpected());
    };
    let body = present(&state.db, row, &caller.branch_id).await?;
    after_update(&state, &caller, &body, stage_changed, assignee_changed).await;
    Ok(Json(body))
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead delete transaction failed");
        unexpected()
    })?;
    let label: Option<(String, String, String)> = sqlx::query_as(
        "SELECT lead_no, first_name, last_name FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid",
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead delete lookup failed");
        unexpected()
    })?;
    let Some((lead_no, first_name, last_name)) = label else {
        return Err(not_found());
    };
    let converted: bool = sqlx::query_scalar(
        "SELECT status = 'converted' FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid",
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead delete status read failed");
        unexpected()
    })?;
    if converted && !manages_leads(&state.db, &caller.staff_id).await? {
        return Err(readonly_lead());
    }
    write_audit(
        &mut tx,
        &caller,
        "deleted",
        &id,
        serde_json::json!({ "lead_no": lead_no }),
        &ip,
    )
    .await?;
    sqlx::query("DELETE FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid")
        .bind(&id)
        .bind(&caller.branch_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            if is_foreign_key(&error) {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(ErrorBody {
                        error: "lead_in_use".into(),
                        message: "This lead is already a client and cannot be deleted.".into(),
                    }),
                );
            }
            tracing::error!(%error, "lead delete failed");
            unexpected()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead delete commit failed");
        unexpected()
    })?;
    let name = format!("{first_name} {last_name}");
    tell_lead_managers(
        &state,
        &caller,
        &id,
        "Lead deleted",
        &format!("{name} ({lead_no}) was deleted."),
        &[],
        true,
    )
    .await;
    crate::sse::publish_refresh(&state.redis).await;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn after_create(state: &ApiState, caller: &Caller, lead: &LeadBody) {
    let mut already = Vec::new();
    if let Some(assignee) = lead.assigned_to.as_deref() {
        if tell_assignee(state, caller, lead, assignee, true, false).await {
            already.push(assignee.to_owned());
        }
    }
    let name = format!("{} {}", lead.first_name, lead.last_name);
    tell_lead_managers(
        state,
        caller,
        &lead.id,
        "Lead created",
        &format!("{name} ({}) was created.", lead.lead_no),
        &already,
        false,
    )
    .await;
    crate::sse::publish_refresh(&state.redis).await;
}

async fn after_update(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    stage_changed: bool,
    assignee_changed: bool,
) {
    let mut already = Vec::new();
    if let Some(assignee) = lead.assigned_to.as_deref() {
        if stage_changed || assignee_changed {
            if tell_assignee(
                state,
                caller,
                lead,
                assignee,
                assignee_changed,
                stage_changed,
            )
            .await
            {
                already.push(assignee.to_owned());
            }
        }
    }
    if stage_changed {
        let skip = already.first().cloned();
        already.extend(tell_other_department(state, caller, lead, skip.as_deref()).await);
    }
    let (title, body) = manager_update(lead, stage_changed, assignee_changed);
    tell_lead_managers(state, caller, &lead.id, &title, &body, &already, false).await;
    crate::sse::publish_refresh(&state.redis).await;
}

async fn tell_assignee(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    assignee: &str,
    assignee_changed: bool,
    stage_changed: bool,
) -> bool {
    if assignee == caller.staff_id {
        return false;
    }
    let name = format!("{} {}", lead.first_name, lead.last_name);
    let (title, body) = if assignee_changed {
        (
            "Lead assigned",
            format!("{name} ({}) is assigned to you.", lead.lead_no),
        )
    } else if stage_changed {
        (
            "Lead moved",
            format!("{name} ({}) moved to {}.", lead.lead_no, lead.stage),
        )
    } else {
        return false;
    };
    crate::websocket::notify_staff(
        state,
        assignee,
        "lead",
        title,
        &body,
        &format!("/sales/leads/{}", lead.id),
    )
    .await;
    true
}

/// Tells the other department that a lead moved, skipping the actor and anyone already told.
/// Returns the staff ids that received this notice.
async fn tell_other_department(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    already: Option<&str>,
) -> Vec<String> {
    let (codes, sales) = match caller.role.as_str() {
        "marketing_officer" | "marketing_manager" => (
            vec!["sales_manager".to_owned(), "case_officer".to_owned()],
            true,
        ),
        "sales_manager" | "case_officer" => (vec!["marketing_officer".to_owned()], false),
        _ => return Vec::new(),
    };
    let people: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT DISTINCT a.staff_id::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.branch_id = $1::uuid
          AND r.code::text = ANY($2)
        "#,
    )
    .bind(&caller.branch_id)
    .bind(&codes)
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "other-department lookup failed");
        Vec::new()
    });
    let name = format!("{} {}", lead.first_name, lead.last_name);
    let body = format!("{name} ({}) moved to {}.", lead.lead_no, lead.stage);
    let link = if sales {
        format!("/sales/leads/{}", lead.id)
    } else {
        format!("/marketing/leads/{}", lead.id)
    };
    let mut told = Vec::new();
    for person in people {
        if person == caller.staff_id || already == Some(person.as_str()) {
            continue;
        }
        crate::websocket::notify_staff(state, &person, "lead", "Lead moved", &body, &link).await;
        told.push(person);
    }
    told
}

/// Tells admins and lead managers in the branch, skipping the actor and anyone already told.
async fn tell_lead_managers(
    state: &ApiState,
    caller: &Caller,
    lead_id: &str,
    title: &str,
    body: &str,
    already: &[String],
    to_list: bool,
) {
    let people: Vec<(String, String)> = sqlx::query_as(
        r#"
        SELECT DISTINCT ON (a.staff_id)
               a.staff_id::text,
               r.code::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.branch_id = $1::uuid
          AND r.code::text IN ('admin', 'sales_manager', 'marketing_manager')
        ORDER BY a.staff_id,
                 CASE r.code::text
                   WHEN 'admin' THEN 0
                   WHEN 'sales_manager' THEN 1
                   ELSE 2
                 END
        "#,
    )
    .bind(&caller.branch_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "lead manager lookup failed");
        Vec::new()
    });
    for (staff_id, role) in people {
        if staff_id == caller.staff_id || already.iter().any(|id| id == &staff_id) {
            continue;
        }
        let link = manager_link(&role, lead_id, to_list);
        crate::websocket::notify_staff(state, &staff_id, "lead", title, body, &link).await;
    }
}

fn manager_update(
    lead: &LeadBody,
    stage_changed: bool,
    assignee_changed: bool,
) -> (String, String) {
    let name = format!("{} {}", lead.first_name, lead.last_name);
    if assignee_changed && stage_changed {
        (
            "Lead updated".to_owned(),
            format!(
                "{name} ({}) was reassigned and moved to {}.",
                lead.lead_no, lead.stage
            ),
        )
    } else if stage_changed {
        (
            "Lead moved".to_owned(),
            format!("{name} ({}) moved to {}.", lead.lead_no, lead.stage),
        )
    } else if assignee_changed {
        (
            "Lead reassigned".to_owned(),
            format!("{name} ({}) was reassigned.", lead.lead_no),
        )
    } else {
        (
            "Lead updated".to_owned(),
            format!("{name} ({}) was updated.", lead.lead_no),
        )
    }
}

fn manager_link(role: &str, lead_id: &str, to_list: bool) -> String {
    let marketing = role == "marketing_manager";
    match (to_list, marketing) {
        (true, true) => "/marketing/leads".to_owned(),
        (true, false) => "/sales/leads".to_owned(),
        (false, true) => format!("/marketing/leads/{lead_id}"),
        (false, false) => format!("/sales/leads/{lead_id}"),
    }
}

pub(super) async fn authorize(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<Caller, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let Some(access) = crate::lead_scope::lead_access(&state.db, &staff)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead role lookup failed");
            unexpected()
        })?
    else {
        return Err(forbidden());
    };
    Ok(Caller {
        staff_id: access.staff_id,
        branch_id: access.branch_id,
        role: access.role,
        sees_all: access.sees_all,
    })
}

pub(super) async fn draft_from_create(
    db: &PgPool,
    _caller: &Caller,
    body: &CreateLead,
) -> Result<Draft, (StatusCode, Json<ErrorBody>)> {
    let first_name = required_name(&body.first_name, "First name")?;
    let last_name = required_name(&body.last_name, "Last name")?;
    let email = required_email(&body.email)?;
    if body.webform && !email_looks_valid(&email) {
        return Err(invalid("Enter a valid email address.".into()));
    }
    let phone = optional_phone(&body.phone)?;
    let phone = match phone {
        Some(phone) if body.webform => Some(phone_with_country_code(db, &phone).await?),
        other => other,
    };
    if body.webform && phone.is_none() {
        return Err(invalid(
            "Phone is required and must start with a country code, for example +63.".into(),
        ));
    }
    let middle_name = optional_label(&body.middle_name, "Middle name")?;
    let home_address = optional_label(&body.home_address, "Home address")?;
    let home_pin = home_pin(body.home_latitude, body.home_longitude)?;
    let (inquiry_type, inquiry_other) =
        inquiry(&body.inquiry_type, &body.inquiry_other, body.webform)?;
    let destination_country_id = destination_country(
        db,
        &body.destination_country_id,
        &inquiry_type,
        body.webform,
    )
    .await?;
    let date_of_birth = date_of_birth(db, &body.date_of_birth).await?;
    let social_media = social_media(&body.social_media)?;
    let phone = optional_phone(&body.phone)?;
    let source_id = source_id(db, &body.source).await?;
    let interest = optional_label(&body.interest, "Interest")?;
    let schedule_on = calendar_day(&body.schedule_on)?;
    let starts_at = clock_time(&body.starts_at)?;
    let partner_institution_id = active_partner(db, &body.partner_institution_id).await?;
    Ok(Draft {
        first_name,
        last_name,
        email,
        phone,
        source_id,
        interest,
        is_fsw: body.is_fsw,
        schedule_on,
        starts_at,
        partner_institution_id,
        middle_name: empty_as_none(&middle_name).map(str::to_owned),
        home_address,
        home_pin,
        inquiry_type,
        inquiry_other,
        destination_country_id,
        date_of_birth,
        social_media,
    })
}

/// Simple shape check: one `@`, something before it, and a dotted domain after it.
fn email_looks_valid(email: &str) -> bool {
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

/// Keeps a leading `+` and the digits, dropping spaces, dashes and brackets.
/// The number must start with a dial code stored in `countries`.
async fn phone_with_country_code(
    db: &PgPool,
    raw: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let compact: String = raw
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.'))
        .collect();
    let message =
        "Phone must start with a valid country code, for example +63 for the Philippines.";
    let Some(digits) = compact.strip_prefix('+') else {
        return Err(invalid(message.into()));
    };
    if digits.len() < 8 || digits.len() > 15 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(message.into()));
    }
    let known: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1 FROM countries
          WHERE is_active
            AND dial_code IS NOT NULL
            AND $1 LIKE dial_code || '%'
            AND length($1) > length(dial_code)
        )
        "#,
    )
    .bind(&compact)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "dial code lookup failed");
        unexpected()
    })?;
    if !known {
        return Err(invalid(message.into()));
    }
    Ok(compact)
}

fn home_pin(
    latitude: Option<f64>,
    longitude: Option<f64>,
) -> Result<Option<Pin>, (StatusCode, Json<ErrorBody>)> {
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

fn inquiry(
    raw_type: &str,
    raw_other: &str,
    required: bool,
) -> Result<(String, String), (StatusCode, Json<ErrorBody>)> {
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

/// Birthday as `YYYY-MM-DD`. Optional; must be a real day from 1900 up to today (Asia/Manila).
async fn date_of_birth(
    db: &PgPool,
    raw: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let invalid_birthday = || invalid("Birthday must be a valid date, not in the future.".into());
    let parts: Vec<&str> = raw.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return Err(invalid_birthday());
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return Err(invalid_birthday());
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<i32>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return Err(invalid_birthday());
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if year < 1900 || day == 0 || day > days_in_month {
        return Err(invalid_birthday());
    }
    let value = format!("{year:04}-{month:02}-{day:02}");
    let today: String = sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "birthday check failed");
        unexpected()
    })?;
    if value > today {
        return Err(invalid_birthday());
    }
    Ok(Some(value))
}

/// Social media accounts as a JSON object, keeping only the non-empty entries.
fn social_media(input: &SocialMedia) -> Result<serde_json::Value, (StatusCode, Json<ErrorBody>)> {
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

/// Checks the destination is an active destination country. Student inquiries
/// are limited to destination countries that have an active school.
async fn destination_country(
    db: &PgPool,
    raw: &str,
    inquiry_type: &str,
    required: bool,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let raw = raw.trim();
    if raw.is_empty() {
        if required {
            return Err(invalid("Destination country is required.".into()));
        }
        return Ok(None);
    }
    let student = inquiry_type == "student";
    let id: Option<String> = sqlx::query_scalar(
        r#"
        SELECT c.id::text
        FROM countries c
        WHERE c.id = $1::uuid
          AND c.is_active
          AND c.is_destination
          AND (NOT $2 OR EXISTS (
                SELECT 1 FROM schools s WHERE s.country_id = c.id AND s.is_active))
        "#,
    )
    .bind(raw)
    .bind(student)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .and_then(|db| db.code())
            .is_some_and(|code| code == "22P02")
        {
            return invalid("Unknown destination country.".into());
        }
        tracing::error!(%error, "destination lookup failed");
        unexpected()
    })?;
    match id {
        Some(id) => Ok(Some(id)),
        None if student => Err(invalid(
            "This destination country is not available for student inquiries.".into(),
        )),
        None => Err(invalid("Unknown destination country.".into())),
    }
}

async fn active_partner(
    db: &PgPool,
    raw: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let id: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM partner_institutions WHERE id = $1::uuid AND is_active",
    )
    .bind(raw)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .and_then(|db| db.code())
            .is_some_and(|code| code == "22P02")
        {
            return invalid("Unknown partner.".into());
        }
        tracing::error!(%error, "partner lookup failed");
        unexpected()
    })?;
    id.map(Some)
        .ok_or_else(|| invalid("Unknown partner.".into()))
}

struct Patched {
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    source_id: Option<String>,
    stage_id: Option<String>,
    status: String,
    is_fsw: bool,
    interest: String,
    assigned_to: Option<String>,
    middle_name: String,
    partner_institution_id: Option<String>,
    nationality_country_id: Option<String>,
    residence_country_id: Option<String>,
    preferred_language: String,
    timezone: String,
    home_address: String,
    score: i32,
}

pub(super) async fn insert_lead(
    db: &PgPool,
    caller: &Caller,
    draft: &Draft,
    ip: &str,
    event_id: Option<&str>,
) -> Result<LeadBody, WriteError> {
    let mut tx = db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead insert transaction failed");
        WriteError::Http(unexpected())
    })?;
    let day = match &draft.schedule_on {
        Some(day) => day.clone(),
        None => sqlx::query_scalar(
            "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead schedule day failed");
            WriteError::Http(unexpected())
        })?,
    };
    // Serialize automatic distribution per branch so two leads captured at the
    // same moment never land on the same officer and slot.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('lead_distribution:' || $1::text))")
        .bind(&caller.branch_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead distribution lock failed");
            WriteError::Http(unexpected())
        })?;
    let placement = distribute_lead(&mut tx, &caller.branch_id, &day).await?;
    let assignee = placement.as_ref().map(|slot| slot.officer.clone());
    // Serialize lead_no generation so concurrent captures always get last + 1 without collisions.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('leads_lead_no'))")
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead number lock failed");
            WriteError::Http(unexpected())
        })?;
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(lead_no FROM '([0-9]+)$') AS bigint)), 0) + 1 AS n
          FROM leads
          WHERE lead_no ~ '^LD-[0-9]{4}-[0-9]+$'
        )
        INSERT INTO leads (
          branch_id, lead_no, first_name, last_name, email, phone,
          source_id, interest, stage_id, status, is_fsw, rank_score, assigned_to, created_by,
          partner_institution_id,
          middle_name, home_address, home_latitude, home_longitude,
          inquiry_type, inquiry_other, destination_country_id,
          date_of_birth, social_media
        )
        SELECT $1::uuid,
               'LD-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(7, length(next_no.n::text)), '0'),
               $2, $3, $4, $5,
               $6::uuid, $7,
               (SELECT id FROM stages WHERE scope = 'lead' AND code = 'new'),
               'new', $8, 0, $9::uuid, $10::uuid, $11::uuid,
               $12, $13, $14, $15, $16, $17, $18::uuid,
               $19::date, $20::jsonb
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(&caller.branch_id)
    .bind(&draft.first_name)
    .bind(&draft.last_name)
    .bind(&draft.email)
    .bind(&draft.phone)
    .bind(&draft.source_id)
    .bind(&draft.interest)
    .bind(draft.is_fsw)
    .bind(&assignee)
    .bind(&caller.staff_id)
    .bind(&draft.partner_institution_id)
    .bind(&draft.middle_name)
    .bind(&draft.home_address)
    .bind(draft.home_pin.map(|pin| pin.0))
    .bind(draft.home_pin.map(|pin| pin.1))
    .bind(&draft.inquiry_type)
    .bind(&draft.inquiry_other)
    .bind(&draft.destination_country_id)
    .bind(&draft.date_of_birth)
    .bind(&draft.social_media)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        if let Some(conflict) = unique_conflict(&error) {
            return WriteError::Http(conflict);
        }
        if is_unique(&error) {
            return WriteError::Unique;
        }
        tracing::error!(%error, "lead insert failed");
        WriteError::Http(unexpected())
    })?;
    if let Some(officer) = &assignee {
        let slot = placement
            .as_ref()
            .expect("assignee comes from the placement");
        place_lead(&mut tx, caller, &id, officer, &slot.day, &slot.start)
            .await
            .map_err(WriteError::Http)?;
    }
    let Some(row) = load_lead_tx(&mut tx, &id, &caller.branch_id)
        .await
        .map_err(WriteError::Http)?
    else {
        return Err(WriteError::Http(unexpected()));
    };
    write_audit(
        &mut tx,
        caller,
        "created",
        &id,
        serde_json::json!({
            "lead_no": row.lead_no,
            "interest": row.interest,
            "source": row.source,
            "stage": row.stage,
            "assigned_to": row.assigned_to,
        }),
        ip,
    )
    .await
    .map_err(WriteError::Http)?;
    if let Some(event_id) = event_id {
        sqlx::query(
            "INSERT INTO lead_event_registrations (lead_id, event_id) VALUES ($1::uuid, $2::uuid)",
        )
        .bind(&id)
        .bind(event_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            if is_unique(&error) {
                return WriteError::Http((
                    StatusCode::CONFLICT,
                    Json(ErrorBody {
                        error: "already_registered".into(),
                        message: "This lead is already registered.".into(),
                    }),
                ));
            }
            tracing::error!(%error, "event registration insert failed");
            WriteError::Http(unexpected())
        })?;
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead insert commit failed");
        WriteError::Http(unexpected())
    })?;
    let mut body = row.into_body();
    body.assignment_note = if body.assignee_name.trim().is_empty() {
        "Lead saved. No officer is available that day.".to_owned()
    } else {
        format!("Lead saved and assigned to {}.", body.assignee_name.trim())
    };
    Ok(body)
}

#[derive(Deserialize, Default)]
struct CheckUniqueQuery {
    #[serde(default)]
    email: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    exclude_id: String,
}

#[derive(serde::Serialize)]
struct UniqueCheckBody {
    email_taken: bool,
    phone_taken: bool,
}

async fn check_unique(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<CheckUniqueQuery>,
) -> Result<Json<UniqueCheckBody>, (StatusCode, Json<ErrorBody>)> {
    let _caller = authorize(&state, &headers).await?;
    let email = query.email.trim();
    let phone = empty_as_none(&query.phone);
    let exclude_id = if query.exclude_id.trim().is_empty() {
        None
    } else {
        match staff_id(&query.exclude_id) {
            Some(id) => Some(id),
            None => return Err(invalid("Invalid lead id.".into())),
        }
    };
    let (email_taken, phone_taken) =
        lead_contact_taken(&state.db, email, phone, exclude_id.as_deref()).await?;
    Ok(Json(UniqueCheckBody {
        email_taken,
        phone_taken,
    }))
}

async fn lead_contact_taken(
    db: &PgPool,
    email: &str,
    phone: Option<&str>,
    except_id: Option<&str>,
) -> Result<(bool, bool), (StatusCode, Json<ErrorBody>)> {
    let email = email.trim();
    let phone = phone.unwrap_or("").trim();
    let row: (bool, bool) = sqlx::query_as(
        r#"
        SELECT
          EXISTS (
            SELECT 1
            FROM leads
            WHERE ($3::uuid IS NULL OR id <> $3::uuid)
              AND $1::text <> ''
              AND email IS NOT NULL
              AND btrim(email::text) <> ''
              AND lower(btrim(email::text)) = lower(btrim($1))
          ) AS email_taken,
          EXISTS (
            SELECT 1
            FROM leads
            WHERE ($3::uuid IS NULL OR id <> $3::uuid)
              AND regexp_replace(btrim($2), '[^0-9+]', '', 'g') <> ''
              AND phone IS NOT NULL
              AND btrim(phone) <> ''
              AND regexp_replace(btrim(phone), '[^0-9+]', '', 'g')
                = regexp_replace(btrim($2), '[^0-9+]', '', 'g')
          ) AS phone_taken
        "#,
    )
    .bind(email)
    .bind(phone)
    .bind(except_id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead duplicate lookup failed");
        unexpected()
    })?;
    Ok(row)
}

pub(super) async fn reject_duplicates(
    db: &PgPool,
    email: &str,
    phone: Option<&str>,
    except_id: Option<&str>,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let (email_taken, phone_taken) = lead_contact_taken(db, email, phone, except_id).await?;
    if !email_taken && !phone_taken {
        return Ok(());
    }
    let (code, message) = match (email_taken, phone_taken) {
        (true, true) => (
            "duplicate_email_phone",
            "This email address and phone number are already used by another lead.",
        ),
        (true, false) => (
            "duplicate_email",
            "This email address is already used by another lead.",
        ),
        (false, true) => (
            "duplicate_phone",
            "This phone number is already used by another lead.",
        ),
        (false, false) => unreachable!(),
    };
    Err((
        StatusCode::CONFLICT,
        Json(ErrorBody {
            error: code.into(),
            message: message.into(),
        }),
    ))
}

fn unique_conflict(error: &sqlx::Error) -> Option<(StatusCode, Json<ErrorBody>)> {
    let db = error.as_database_error()?;
    if db.code().as_deref() != Some("23505") {
        return None;
    }
    let (code, message) = match db.constraint() {
        Some("uq_leads_email_ci") => (
            "duplicate_email",
            "This email address is already used by another lead.",
        ),
        Some("uq_leads_phone_norm") => (
            "duplicate_phone",
            "This phone number is already used by another lead.",
        ),
        _ => return None,
    };
    Some((
        StatusCode::CONFLICT,
        Json(ErrorBody {
            error: code.into(),
            message: message.into(),
        }),
    ))
}

async fn source_id(
    db: &PgPool,
    name: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let id: Option<String> = sqlx::query_scalar(
        "SELECT id::text FROM lead_sources WHERE lower(name) = lower($1) AND is_active",
    )
    .bind(name)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead source lookup failed");
        unexpected()
    })?;
    id.ok_or_else(|| {
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "unknown_source".into(),
                message: "Unknown lead source.".into(),
            }),
        )
    })
    .map(Some)
}

async fn optional_officer(
    db: &PgPool,
    branch_id: &str,
    raw: Option<&str>,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Some(id) = staff_id(raw) else {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "invalid_officer".into(),
                message: "Assignee must be a staff id.".into(),
            }),
        ));
    };
    let allowed: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM staff_assignments a
          JOIN roles r ON r.id = a.role_id
          WHERE a.staff_id = $1::uuid
            AND a.branch_id = $2::uuid
            AND r.code IN ('marketing_officer', 'case_officer', 'sales_manager')
        )
        "#,
    )
    .bind(&id)
    .bind(branch_id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead officer lookup failed");
        unexpected()
    })?;
    if !allowed {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "invalid_officer".into(),
                message: "Assignee is not an officer in this branch.".into(),
            }),
        ));
    }
    Ok(Some(id))
}

async fn stage_for_name(
    db: &PgPool,
    name: &str,
) -> Result<(Option<String>, String), (StatusCode, Json<ErrorBody>)> {
    let name = name.trim();
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT id::text, code FROM stages WHERE scope = 'lead' AND name = $1")
            .bind(name)
            .fetch_optional(db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead stage lookup failed");
                unexpected()
            })?;
    let Some((id, code)) = row else {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorBody {
                error: "unknown_stage".into(),
                message: "Unknown lead stage.".into(),
            }),
        ));
    };
    Ok((Some(id), code))
}

async fn current_source_id(
    db: &PgPool,
    id: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar("SELECT source_id::text FROM leads WHERE id = $1::uuid")
        .bind(id)
        .fetch_one(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead source read failed");
            unexpected()
        })
}

async fn current_stage(
    db: &PgPool,
    id: &str,
) -> Result<(Option<String>, String), (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as("SELECT stage_id::text, status FROM leads WHERE id = $1::uuid")
        .bind(id)
        .fetch_one(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead stage read failed");
            unexpected()
        })
}

async fn load_related(
    db: &PgPool,
    id: &str,
    branch_id: &str,
) -> Result<
    (
        Vec<LeadComment>,
        Vec<LeadAssignment>,
        Vec<LeadSchedule>,
        Vec<LeadEvent>,
        Vec<LeadEngagement>,
        Vec<LeadStageChange>,
    ),
    (StatusCode, Json<ErrorBody>),
> {
    let comments = sqlx::query_as(
        r#"
        SELECT COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS author,
               c.body,
               to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
        FROM lead_comments c
        JOIN leads l ON l.id = c.lead_id
        JOIN staff_users u ON u.id = c.author_id
        WHERE c.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY c.created_at DESC, c.id DESC
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead comments read failed");
        unexpected()
    })?;
    let assignments = sqlx::query_as(
        r#"
        SELECT COALESCE(trim(f.first_name || ' ' || f.last_name), '') AS from_name,
               COALESCE(trim(t.first_name || ' ' || t.last_name), '') AS to_name,
               COALESCE(a.reason, '') AS reason,
               COALESCE(trim(b.first_name || ' ' || b.last_name), '') AS assigned_by,
               to_char(a.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS assigned_at
        FROM lead_assignments a
        JOIN leads l ON l.id = a.lead_id
        JOIN staff_users t ON t.id = a.to_staff_id
        JOIN staff_users b ON b.id = a.assigned_by
        LEFT JOIN staff_users f ON f.id = a.from_staff_id
        WHERE a.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY a.assigned_at DESC, a.id DESC
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead assignments read failed");
        unexpected()
    })?;
    let schedules = sqlx::query_as(
        r#"
        SELECT COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS officer,
               to_char(s.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS starts_at,
               to_char(s.ends_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS ends_at,
               COALESCE(s.location, '') AS location,
               s.status,
               COALESCE(s.notes, '') AS notes
        FROM lead_schedules s
        JOIN leads l ON l.id = s.lead_id
        JOIN staff_users u ON u.id = s.staff_id
        WHERE s.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY s.starts_at DESC, s.id DESC
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead schedules read failed");
        unexpected()
    })?;
    let events = sqlx::query_as(
        r#"
        SELECT e.name,
               to_char(r.registered_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS registered_at,
               r.attended
        FROM lead_event_registrations r
        JOIN leads l ON l.id = r.lead_id
        JOIN events e ON e.id = r.event_id
        WHERE r.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY r.registered_at DESC, r.id DESC
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead events read failed");
        unexpected()
    })?;
    let engagements = sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.kind,
               e.summary,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS staff,
               to_char(e.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS occurred_at
        FROM lead_engagements e
        JOIN leads l ON l.id = e.lead_id
        JOIN staff_users u ON u.id = e.staff_id
        WHERE e.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY e.occurred_at DESC, e.id DESC
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead engagements read failed");
        unexpected()
    })?;
    let stage_changes = sqlx::query_as(
        r#"
        SELECT a.id::text AS id,
               COALESCE(a.meta->'changes'->'stage'->>'from', '') AS from_stage,
               COALESCE(a.meta->'changes'->'stage'->>'to', '') AS to_stage,
               COALESCE(a.meta->>'reason', '') AS reason,
               COALESCE(NULLIF(trim(u.first_name || ' ' || u.last_name), ''), 'System') AS changed_by,
               to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS changed_at
        FROM audit_logs a
        JOIN leads l ON l.id = a.entity_id
        LEFT JOIN staff_users u ON u.id = a.actor_id
        WHERE a.entity_type = 'lead'
          AND a.entity_id = $1::uuid
          AND l.branch_id = $2::uuid
          AND a.meta->'changes' ? 'stage'
        ORDER BY a.created_at DESC, a.id DESC
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead stage changes read failed");
        unexpected()
    })?;

    Ok((
        comments,
        assignments,
        schedules,
        events,
        engagements,
        stage_changes,
    ))
}

async fn load_lead(
    db: &PgPool,
    id: &str,
    branch_id: &str,
) -> Result<Option<LeadRow>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(LEAD_SQL)
        .bind(id)
        .bind(branch_id)
        .fetch_optional(db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead read failed");
            unexpected()
        })
}

async fn load_lead_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<LeadRow>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(LEAD_SQL)
        .bind(id)
        .bind(branch_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead read failed");
            unexpected()
        })
}

async fn add_comment(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<CommentBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let note = required_note(&body.body, "Comment")?;
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead comment transaction failed");
        unexpected()
    })?;
    let Some(status) = lock_status(&mut tx, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    ensure_editable(&state.db, &caller, &status).await?;
    let comment_id: String = sqlx::query_scalar(
        "INSERT INTO lead_comments (lead_id, author_id, body) VALUES ($1::uuid, $2::uuid, $3) RETURNING id::text",
    )
    .bind(&id)
    .bind(&caller.staff_id)
    .bind(&note)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead comment insert failed");
        unexpected()
    })?;
    write_audit(
        &mut tx,
        &caller,
        "commented",
        &id,
        serde_json::json!({ "comment_id": comment_id }),
        &ip,
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead comment commit failed");
        unexpected()
    })?;
    reload(&state.db, &id, &caller.branch_id).await.map(Json)
}

async fn reassign(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ReassignBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let officer = optional_officer(&state.db, &caller.branch_id, Some(&body.to_staff_id))
        .await?
        .ok_or_else(|| invalid("Choose an officer.".into()))?;
    let reason = {
        let reason = body.reason.trim();
        if reason.chars().count() > 500 {
            return Err(invalid("Reason is too long.".into()));
        }
        if reason.is_empty() {
            None
        } else {
            Some(reason.to_owned())
        }
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead reassign transaction failed");
        unexpected()
    })?;
    let Some((status, from_staff)) = lock_owner(&mut tx, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    ensure_editable(&state.db, &caller, &status).await?;
    if from_staff.as_deref() == Some(officer.as_str()) {
        return Err(invalid("Choose a different officer.".into()));
    }
    sqlx::query(
        "UPDATE leads SET assigned_to = $1::uuid WHERE id = $2::uuid AND branch_id = $3::uuid",
    )
    .bind(&officer)
    .bind(&id)
    .bind(&caller.branch_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead reassign update failed");
        unexpected()
    })?;
    let assignment_id: String = sqlx::query_scalar(
        r#"
        INSERT INTO lead_assignments (lead_id, from_staff_id, to_staff_id, reason, assigned_by)
        VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5::uuid)
        RETURNING id::text
        "#,
    )
    .bind(&id)
    .bind(&from_staff)
    .bind(&officer)
    .bind(&reason)
    .bind(&caller.staff_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead reassign history failed");
        unexpected()
    })?;
    let Some(row) = load_lead_tx(&mut tx, &id, &caller.branch_id).await? else {
        return Err(unexpected());
    };
    sync_lead_event(&mut tx, &id, &patched_from(&row)).await?;
    write_audit(
        &mut tx,
        &caller,
        "reassigned",
        &id,
        serde_json::json!({
            "from_staff_id": from_staff,
            "to_staff_id": officer,
            "assignment_id": assignment_id,
        }),
        &ip,
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead reassign commit failed");
        unexpected()
    })?;
    reload(&state.db, &id, &caller.branch_id).await.map(Json)
}

async fn add_schedule(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ScheduleBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let (dow, time) = slot_parts(&body.slot)?;
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead schedule transaction failed");
        unexpected()
    })?;
    let Some(status) = lock_status(&mut tx, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    ensure_editable(&state.db, &caller, &status).await?;
    let saved: Option<(String, String)> = sqlx::query_as(
        r#"
        WITH manila AS (
          SELECT timezone('Asia/Manila', now()) AS local_now
        ),
        picked AS (
          SELECT (
            date_trunc('day', local_now)
            + ((($1::int - EXTRACT(DOW FROM local_now)::int + 7) % 7) * INTERVAL '1 day')
            + $2::time
          ) AS start_local,
          local_now
          FROM manila
        ),
        next_start AS (
          SELECT CASE
            WHEN start_local <= local_now THEN start_local + INTERVAL '7 days'
            ELSE start_local
          END AS start_local
          FROM picked
        )
        INSERT INTO lead_schedules (lead_id, staff_id, starts_at, ends_at, notes)
        SELECT l.id,
               COALESCE(l.assigned_to, $3::uuid),
               start_local AT TIME ZONE 'Asia/Manila',
               (start_local + INTERVAL '1 hour') AT TIME ZONE 'Asia/Manila',
               $4
        FROM next_start
        JOIN leads l ON l.id = $5::uuid AND l.branch_id = $6::uuid
        RETURNING id::text,
                  to_char(starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
        "#,
    )
    .bind(dow)
    .bind(&time)
    .bind(&caller.staff_id)
    .bind(body.slot.trim())
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        if is_exclusion(&error) {
            return (
                StatusCode::CONFLICT,
                Json(ErrorBody {
                    error: "officer_booked".into(),
                    message: "That officer is already booked then.".into(),
                }),
            );
        }
        tracing::error!(%error, "lead schedule insert failed");
        unexpected()
    })?;
    let Some((schedule_id, starts_at)) = saved else {
        return Err(not_found());
    };
    write_audit(
        &mut tx,
        &caller,
        "scheduled",
        &id,
        serde_json::json!({ "schedule_id": schedule_id, "starts_at": starts_at }),
        &ip,
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead schedule commit failed");
        unexpected()
    })?;
    reload(&state.db, &id, &caller.branch_id).await.map(Json)
}

async fn add_engagement(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<EngagementBody>,
) -> Result<Json<LeadBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let kind = engagement_kind(&body.kind)?;
    let summary = required_note(&body.summary, "Note")?;
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead engagement transaction failed");
        unexpected()
    })?;
    let Some(status) = lock_status(&mut tx, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    ensure_editable(&state.db, &caller, &status).await?;
    let engagement_id: String = sqlx::query_scalar(
        r#"
        INSERT INTO lead_engagements (lead_id, staff_id, kind, summary)
        VALUES ($1::uuid, $2::uuid, $3, $4)
        RETURNING id::text
        "#,
    )
    .bind(&id)
    .bind(&caller.staff_id)
    .bind(&kind)
    .bind(&summary)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead engagement insert failed");
        unexpected()
    })?;
    write_audit(
        &mut tx,
        &caller,
        "engaged",
        &id,
        serde_json::json!({ "engagement_id": engagement_id, "kind": kind }),
        &ip,
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead engagement commit failed");
        unexpected()
    })?;
    reload(&state.db, &id, &caller.branch_id).await.map(Json)
}

async fn convert(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ConvertedBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    for attempt in 0..2 {
        match convert_once(&state.db, &caller, &id, &ip).await {
            Ok(body) => return Ok(Json(body)),
            Err(WriteError::Unique) if attempt == 0 => continue,
            Err(WriteError::Unique) => return Err(unexpected()),
            Err(WriteError::Http(error)) => return Err(error),
        }
    }
    Err(unexpected())
}

async fn convert_once(
    db: &PgPool,
    caller: &Caller,
    id: &str,
    ip: &str,
) -> Result<ConvertedBody, WriteError> {
    let mut tx = db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead convert transaction failed");
        WriteError::Http(unexpected())
    })?;
    let Some(status) = lock_status(&mut tx, id, &caller.branch_id)
        .await
        .map_err(WriteError::Http)?
    else {
        return Err(WriteError::Http(not_found()));
    };
    if status == "converted" {
        return Err(WriteError::Http(already_converted()));
    }
    // A lead can become a client only when its proposal is ready: past internal
    // approval (approved) or already with the client (sent, viewed, accepted).
    let proposal_status: Option<String> =
        sqlx::query_scalar("SELECT status FROM proposals WHERE lead_id = $1::uuid")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead convert proposal check failed");
                WriteError::Http(unexpected())
            })?;
    if !proposal_ready_for_conversion(proposal_status.as_deref()) {
        return Err(WriteError::Http(proposal_not_ready()));
    }
    let created: Option<(String, String)> = sqlx::query_as(
        r#"
        WITH next_no AS (
          SELECT GREATEST(
            COALESCE((
              SELECT MAX(CAST(substring(lead_no FROM '([0-9]+)$') AS bigint))
              FROM leads
              WHERE lead_no ~ '^LD-[0-9]{4}-[0-9]+$'
            ), 0),
            COALESCE((
              SELECT MAX(CAST(substring(payload->>'lead_no' FROM '([0-9]+)$') AS bigint))
              FROM archive_records
              WHERE source_table = 'leads'
                AND payload->>'lead_no' ~ '^LD-[0-9]{4}-[0-9]+$'
            ), 0)
          ) + 1 AS n
        )
        INSERT INTO clients (
          branch_id, client_no, lead_id, first_name, middle_name, last_name, email, phone,
          date_of_birth, nationality_country_id, residence_country_id, destination_country_id,
          preferred_language, timezone,
          stage_id, status, case_officer_id, created_by
        )
        SELECT l.branch_id,
               'CL-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               l.id,
               l.first_name,
               NULLIF(TRIM(l.middle_name), ''),
               l.last_name,
               NULLIF(l.email::text, '')::citext,
               NULLIF(l.phone, ''),
               l.date_of_birth,
               l.nationality_country_id,
               l.residence_country_id,
               l.destination_country_id,
               NULLIF(TRIM(l.preferred_language), ''),
               NULLIF(TRIM(l.timezone), ''),
               (SELECT id FROM stages WHERE scope = 'client' AND code = 'intake'),
               'active',
               l.assigned_to,
               $2::uuid
        FROM leads l
        CROSS JOIN next_no
        WHERE l.id = $1::uuid AND l.branch_id = $3::uuid
        RETURNING id::text, client_no
        "#,
    )
    .bind(id)
    .bind(&caller.staff_id)
    .bind(&caller.branch_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        if is_unique(&error) {
            return WriteError::Unique;
        }
        tracing::error!(%error, "client insert failed");
        WriteError::Http(unexpected())
    })?;
    let Some((client_id, client_no)) = created else {
        return Err(WriteError::Http(not_found()));
    };
    let prev_stage: String = sqlx::query_scalar(
        "SELECT COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END)
         FROM leads l
         LEFT JOIN stages st ON st.id = l.stage_id
         WHERE l.id = $1::uuid AND l.branch_id = $2::uuid",
    )
    .bind(id)
    .bind(&caller.branch_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead convert prior stage read failed");
        WriteError::Http(unexpected())
    })?;
    sqlx::query(
        r#"
        UPDATE leads
        SET status = 'converted',
            stage_id = (SELECT id FROM stages WHERE scope = 'lead' AND code = 'converted'),
            converted_client_id = $1::uuid
        WHERE id = $2::uuid AND branch_id = $3::uuid
        "#,
    )
    .bind(&client_id)
    .bind(id)
    .bind(&caller.branch_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead convert update failed");
        WriteError::Http(unexpected())
    })?;
    sqlx::query(
        "UPDATE proposals SET client_id = $1::uuid WHERE lead_id = $2::uuid AND client_id IS NULL",
    )
    .bind(&client_id)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead proposal link failed");
        WriteError::Http(unexpected())
    })?;
    sqlx::query(
        r#"
        INSERT INTO client_engagements (client_id, staff_id, kind, summary, occurred_at)
        SELECT $1::uuid, staff_id, kind, summary, occurred_at
        FROM lead_engagements
        WHERE lead_id = $2::uuid
        "#,
    )
    .bind(&client_id)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead engagement copy failed");
        WriteError::Http(unexpected())
    })?;
    sqlx::query(
        r#"
        INSERT INTO client_stage_history (client_id, stage_id, changed_by)
        SELECT $1::uuid, id, $2::uuid
        FROM stages
        WHERE scope = 'client' AND code = 'intake'
        "#,
    )
    .bind(&client_id)
    .bind(&caller.staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "client stage history failed");
        WriteError::Http(unexpected())
    })?;
    write_audit(
        &mut tx,
        caller,
        "converted",
        id,
        serde_json::json!({
            "client_id": client_id,
            "client_no": client_no,
            "reason": "Converted to client",
            "changes": { "stage": { "from": prev_stage, "to": "Converted" } },
        }),
        ip,
    )
    .await
    .map_err(WriteError::Http)?;
    // Queue the welcome email in the same transaction, so the job exists only if
    // the conversion itself is committed. The mail worker sends it.
    let welcome_email_status = queue_welcome_email(&mut tx, &client_id, id).await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead convert commit failed");
        WriteError::Http(unexpected())
    })?;
    Ok(ConvertedBody {
        id: client_id,
        client_no,
        welcome_email_status: Some(welcome_email_status),
    })
}

/// Inserts a 'send_email' job ('lead_converted') for the new client unless there is
/// no email address, or a job for this client is already queued, running or succeeded.
/// Uses the converted client's email, falling back to the lead's email (and copying
/// it onto the client so the worker, which reads clients.email, can send it).
/// Returns "queued" or "skipped_no_email".
async fn queue_welcome_email(
    tx: &mut Transaction<'_, Postgres>,
    client_id: &str,
    lead_id: &str,
) -> Result<String, WriteError> {
    let row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT COALESCE(trim(c.email::text), ''), COALESCE(trim(l.email::text), '')
        FROM clients c
        LEFT JOIN leads l ON l.id = $2::uuid
        WHERE c.id = $1::uuid
        "#,
    )
    .bind(client_id)
    .bind(lead_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead convert welcome email lookup failed");
        WriteError::Http(unexpected())
    })?;
    let (client_email, lead_email) = row.unwrap_or_default();
    if client_email.is_empty() {
        if lead_email.is_empty() {
            tracing::info!(
                client_id,
                lead_id,
                "welcome email skipped: no email address"
            );
            return Ok("skipped_no_email".to_owned());
        }
        sqlx::query(
            "UPDATE clients SET email = $2::citext WHERE id = $1::uuid AND COALESCE(trim(email::text), '') = ''",
        )
        .bind(client_id)
        .bind(&lead_email)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead convert welcome email copy failed");
            WriteError::Http(unexpected())
        })?;
    }

    // Provision an 'invited' client portal login if one does not already exist for this
    // client (and the email is not already claimed by another portal user). The password
    // hash sentinel ('!invited') cannot verify with Argon2, so the account stays locked
    // until the client activates it through the emailed set-password link.
    sqlx::query(
        r#"
        INSERT INTO portal_users (client_id, email, password_hash, preferred_language, status)
        SELECT c.id, c.email, '!invited', c.preferred_language, 'invited'
        FROM clients c
        WHERE c.id = $1::uuid
          AND c.email IS NOT NULL
          AND trim(c.email::text) != ''
          AND NOT EXISTS (SELECT 1 FROM portal_users pu WHERE pu.client_id = c.id)
          AND NOT EXISTS (SELECT 1 FROM portal_users pu WHERE pu.email = c.email)
        "#,
    )
    .bind(client_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead convert portal user provision failed");
        WriteError::Http(unexpected())
    })?;

    let existing: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM jobs
            WHERE queue = 'mail'
              AND kind = 'send_email'
              AND payload->>'event' = 'lead_converted'
              AND payload->>'client_id' = $1
              AND status IN ('queued', 'running', 'succeeded')
        )
        "#,
    )
    .bind(client_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead convert welcome email job lookup failed");
        WriteError::Http(unexpected())
    })?;
    if !existing {
        sqlx::query(
            r#"
            INSERT INTO jobs (queue, kind, payload)
            VALUES (
                'mail',
                'send_email',
                jsonb_build_object('event', 'lead_converted', 'client_id', $1::text, 'lead_id', $2::text)
            )
            "#,
        )
        .bind(client_id)
        .bind(lead_id)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead convert welcome email job insert failed");
            WriteError::Http(unexpected())
        })?;
    }
    Ok("queued".to_owned())
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct ClientListItem {
    id: String,
    client_no: String,
    name: String,
}

async fn client_list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<ClientListItem>>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let rows = sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.client_no,
               trim(c.first_name || ' ' || c.last_name) AS name
        FROM clients c
        WHERE c.branch_id = $1::uuid
        ORDER BY c.client_no
        "#,
    )
    .bind(&caller.branch_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "client list failed");
        unexpected()
    })?;
    Ok(Json(rows))
}

async fn client_one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ClientBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found_client());
    };
    let row: Option<ClientBody> = sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.client_no,
               c.first_name,
               c.last_name,
               COALESCE(c.email::text, '') AS email,
               COALESCE(c.phone, '') AS phone,
               COALESCE(st.name, '') AS stage,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS case_officer
        FROM clients c
        LEFT JOIN stages st ON st.id = c.stage_id
        LEFT JOIN staff_users u ON u.id = c.case_officer_id
        WHERE c.id = $1::uuid AND c.branch_id = $2::uuid
        "#,
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "client read failed");
        unexpected()
    })?;
    row.map(Json).ok_or_else(not_found_client)
}

async fn present(
    db: &PgPool,
    row: LeadRow,
    branch_id: &str,
) -> Result<LeadBody, (StatusCode, Json<ErrorBody>)> {
    let id = row.id.clone();
    let mut body = row.into_body();
    let related = load_related(db, &id, branch_id).await?;
    body.comments = related.0;
    body.assignments = related.1;
    body.schedules = related.2;
    body.events = related.3;
    body.engagements = related.4;
    body.stage_changes = related.5;
    Ok(body)
}

async fn reload(
    db: &PgPool,
    id: &str,
    branch_id: &str,
) -> Result<LeadBody, (StatusCode, Json<ErrorBody>)> {
    let Some(row) = load_lead(db, id, branch_id).await? else {
        return Err(unexpected());
    };
    present(db, row, branch_id).await
}

async fn lock_status(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar(
        "SELECT status FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid FOR UPDATE",
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead lock failed");
        unexpected()
    })
}

async fn lock_owner(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<(String, Option<String>)>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        "SELECT status, assigned_to::text FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid FOR UPDATE",
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead owner lock failed");
        unexpected()
    })
}

async fn ensure_editable(
    db: &PgPool,
    caller: &Caller,
    status: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    if status == "converted" && !manages_leads(db, &caller.staff_id).await? {
        return Err(readonly_lead());
    }
    Ok(())
}

fn patched_from(row: &LeadRow) -> Patched {
    Patched {
        first_name: row.first_name.clone(),
        last_name: row.last_name.clone(),
        email: row.email.clone(),
        phone: row.phone.clone(),
        source_id: None,
        stage_id: None,
        status: row.status.clone(),
        is_fsw: row.is_fsw,
        interest: row.interest.clone(),
        assigned_to: row.assigned_to.clone(),
        middle_name: row.middle_name.clone(),
        partner_institution_id: empty_as_none(&row.partner_institution_id).map(str::to_owned),
        nationality_country_id: empty_as_none(&row.nationality_country_id).map(str::to_owned),
        residence_country_id: empty_as_none(&row.residence_country_id).map(str::to_owned),
        preferred_language: row.preferred_language.clone(),
        timezone: row.timezone.clone(),
        home_address: row.home_address.clone(),
        score: row.score,
    }
}

fn changed_meta(
    current: &LeadRow,
    next: &Patched,
    stage: Option<&str>,
    source: Option<&str>,
) -> serde_json::Value {
    let mut changes = serde_json::Map::new();
    let mut put = |key: &str, from: String, to: String| {
        if from != to {
            changes.insert(
                key.to_owned(),
                serde_json::json!({ "from": from, "to": to }),
            );
        }
    };
    put(
        "first_name",
        current.first_name.clone(),
        next.first_name.clone(),
    );
    put(
        "last_name",
        current.last_name.clone(),
        next.last_name.clone(),
    );
    put("email", current.email.clone(), next.email.clone());
    put("phone", current.phone.clone(), next.phone.clone());
    put("interest", current.interest.clone(), next.interest.clone());
    put("status", current.status.clone(), next.status.clone());
    put(
        "is_fsw",
        current.is_fsw.to_string(),
        next.is_fsw.to_string(),
    );
    put(
        "assigned_to",
        current.assigned_to.clone().unwrap_or_default(),
        next.assigned_to.clone().unwrap_or_default(),
    );
    if let Some(stage) = stage.map(str::trim).filter(|value| !value.is_empty()) {
        if stage != current.stage {
            changes.insert(
                "stage".to_owned(),
                serde_json::json!({ "from": current.stage, "to": stage }),
            );
        }
    }
    if let Some(source) = source.map(str::trim).filter(|value| !value.is_empty()) {
        if source != current.source {
            changes.insert(
                "source".to_owned(),
                serde_json::json!({ "from": current.source, "to": source }),
            );
        }
    }
    serde_json::json!({ "changes": changes })
}

fn slot_parts(raw: &str) -> Result<(i32, String), (StatusCode, Json<ErrorBody>)> {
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

fn engagement_kind(raw: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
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

async fn write_audit(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    action: &str,
    lead_id: &str,
    meta: serde_json::Value,
    ip: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let meta = serde_json::to_string(&meta).unwrap_or_else(|_| "{}".to_owned());
    sqlx::query(
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, ip_address, meta)
         VALUES ('staff', $1::uuid, $2, 'lead', $3::uuid, $4::uuid, NULLIF($5, '')::inet, $6::jsonb)",
    )
    .bind(&caller.staff_id)
    .bind(action)
    .bind(lead_id)
    .bind(&caller.branch_id)
    .bind(ip)
    .bind(meta)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead audit insert failed");
        unexpected()
    })?;
    Ok(())
}

impl LeadRow {
    fn into_body(self) -> LeadBody {
        let flagged = deadline_flagged(self.deadline_passed, &self.status);
        LeadBody {
            id: self.id,
            lead_no: self.lead_no,
            first_name: self.first_name,
            middle_name: self.middle_name,
            last_name: self.last_name,
            email: self.email,
            phone: self.phone,
            nationality: self.nationality,
            residence: self.residence,
            preferred_language: self.preferred_language,
            timezone: self.timezone,
            source: self.source,
            interest: self.interest,
            stage: self.stage,
            status: self.status,
            is_fsw: self.is_fsw,
            score: self.score,
            assigned_to: self.assigned_to,
            assignee_name: self.assignee_name,
            created_by_name: self.created_by_name,
            client_no: self.client_no,
            partner_name: self.partner_name,
            partner_kind: self.partner_kind,
            created_at: self.created_at,
            updated_at: self.updated_at,
            assignment_note: String::new(),
            deadline_at: self.deadline_at.clone(),
            deadline_flagged: flagged,
            comments: Vec::new(),
            assignments: Vec::new(),
            schedules: Vec::new(),
            events: Vec::new(),
            engagements: Vec::new(),
            stage_changes: Vec::new(),
            partner_institution_id: self.partner_institution_id,
            nationality_country_id: self.nationality_country_id,
            residence_country_id: self.residence_country_id,
            home_address: self.home_address,
        }
    }
}

pub(super) fn calendar_day(raw: &str) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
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

fn clock_time(raw: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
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
fn deadline_flagged(passed: bool, status: &str) -> bool {
    passed && !matches!(status, "converted" | "lost")
}

/// Working day used for automatic lead distribution, in minutes after midnight
/// (Asia/Manila). Nothing in the configuration sets these, so they follow the
/// 09:00 default start on the lead capture forms and the 17:00 end of the
/// working day already used by the frontend schedule check.
const DIST_DAY_START: u32 = 9 * 60;
const DIST_LUNCH_START: u32 = 12 * 60;
const DIST_LUNCH_END: u32 = 13 * 60;
const DIST_DAY_END: u32 = 17 * 60;
/// Each lead takes about one hour of the case officer's working time.
const DIST_INTERVAL: u32 = 60;
/// How many days ahead to look when the requested day has no room left.
const DIST_MAX_DAYS: i32 = 60;

/// Where a newly captured lead is placed.
struct Placement {
    officer: String,
    day: String,
    start: String,
}

/// One lead block already on an officer's calendar for a day.
#[derive(Clone, Debug)]
struct DayBlock {
    officer: String,
    start: u32,
    end: u32,
    /// Position in the day's ordering (by start, then creation), used to find
    /// which officer received the first lead of the day.
    order: usize,
}

pub(crate) fn clock_minutes_pub(hhmm: &str) -> u32 {
    clock_minutes(hhmm)
}

fn clock_minutes(hhmm: &str) -> u32 {
    let mut parts = hhmm.split(':');
    let hours: u32 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    let minutes: u32 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    hours.min(23) * 60 + minutes.min(59)
}

pub(crate) fn clock_text_pub(minutes: u32) -> String {
    clock_text(minutes)
}

fn clock_text(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// True when a one-hour lead starting at 'start' fits in working time and not in lunch.
fn slot_fits(start: u32) -> bool {
    let end = start + DIST_INTERVAL;
    (start >= DIST_DAY_START && end <= DIST_LUNCH_START)
        || (start >= DIST_LUNCH_END && end <= DIST_DAY_END)
}

/// Start times a case officer may open, in minutes after midnight.
/// Before lunch (09:00-12:00): five one-hour schedules can start at these times.
/// After lunch (13:00-17:00): seven starts fit; five of them make the preferred 5 + 5.
pub(crate) const SLOT_CHOICES_BEFORE_LUNCH: [u32; 5] = [9 * 60, 9 * 60 + 30, 10 * 60, 10 * 60 + 30, 11 * 60];
pub(crate) const SLOT_CHOICES_AFTER_LUNCH: [u32; 7] =
    [13 * 60, 13 * 60 + 30, 14 * 60, 14 * 60 + 30, 15 * 60, 15 * 60 + 30, 16 * 60];

/// True when 'start' is one of the start times an officer may open.
pub(crate) fn is_slot_choice(start: u32) -> bool {
    SLOT_CHOICES_BEFORE_LUNCH.contains(&start) || SLOT_CHOICES_AFTER_LUNCH.contains(&start)
}

/// Earliest start the officer's next lead may take: one working hour after
/// their latest lead that day, never inside lunch. None when the day is over.
fn earliest_next_start(blocks: &[&DayBlock]) -> Option<u32> {
    if blocks.is_empty() {
        return Some(DIST_DAY_START);
    }
    let latest = blocks.iter().map(|block| block.start).max().unwrap_or(0);
    let mut candidate = latest + DIST_INTERVAL;
    if candidate >= DIST_LUNCH_START && candidate < DIST_LUNCH_END {
        candidate = DIST_LUNCH_END + (candidate - DIST_LUNCH_START);
    }
    if candidate < DIST_DAY_START {
        candidate = DIST_DAY_START;
    }
    if candidate >= DIST_LUNCH_START && candidate < DIST_LUNCH_END {
        candidate = DIST_LUNCH_END;
    }
    (candidate + DIST_INTERVAL <= DIST_DAY_END).then_some(candidate)
}

/// The earliest slot the officer opened that is still free and keeps their
/// leads one working hour apart. Slots the officer did not open are never used.
fn next_open_slot(blocks: &[&DayBlock], opened: &[u32]) -> Option<u32> {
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
fn choose_slot(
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
        let first = own.iter().map(|block| block.order).min().unwrap_or(usize::MAX);
        ranked.push((own.len(), first, index, officer, slot));
    }
    ranked.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    ranked
        .first()
        .map(|(_, _, _, officer, slot)| ((*officer).clone(), *slot))
}

/// Distributes a newly captured lead to a case officer who is available on
/// 'day' and opened schedule slots that day, spacing each officer's leads one
/// working hour apart and using only slots the officer opened. When the day is
/// full for every available officer, the next day is tried.
async fn distribute_lead(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
    day: &str,
) -> Result<Option<Placement>, WriteError> {
    for offset in 0..DIST_MAX_DAYS {
        let target: String = sqlx::query_scalar("SELECT to_char($1::date + $2::int, 'YYYY-MM-DD')")
            .bind(day)
            .bind(offset)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead distribution day failed");
                WriteError::Http(unexpected())
            })?;
        let officers: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT DISTINCT u.id::text
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id AND a.branch_id = $1::uuid
            JOIN roles r ON r.id = a.role_id AND r.code = 'case_officer'
            WHERE NOT EXISTS (
                SELECT 1
                FROM staff_absences ab
                WHERE ab.staff_id = u.id
                  AND ab.absent_on = $2::date
              )
            ORDER BY u.id::text
            "#,
        )
        .bind(branch_id)
        .bind(&target)
        .fetch_all(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead officer pool failed");
            WriteError::Http(unexpected())
        })?;
        if officers.is_empty() {
            continue;
        }
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            r#"
            SELECT e.owner_id::text,
                   to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'HH24:MI'),
                   to_char(
                     COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour')
                       AT TIME ZONE 'Asia/Manila',
                     'HH24:MI'
                   )
            FROM calendar_events e
            JOIN leads l ON l.id = e.related_id AND e.related_type = 'lead'
            WHERE l.branch_id = $1::uuid
              AND (e.starts_at AT TIME ZONE 'Asia/Manila')::date = $2::date
            ORDER BY e.starts_at, e.created_at, e.id
            "#,
        )
        .bind(branch_id)
        .bind(&target)
        .fetch_all(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead day blocks read failed");
            WriteError::Http(unexpected())
        })?;
        let blocks: Vec<DayBlock> = rows
            .into_iter()
            .enumerate()
            .map(|(order, (officer, start, end))| {
                let start = clock_minutes(&start);
                let mut end = clock_minutes(&end);
                if end <= start {
                    end = start + DIST_INTERVAL;
                }
                DayBlock {
                    officer,
                    start,
                    end,
                    order,
                }
            })
            .collect();
        let slot_rows: Vec<(String, String)> = sqlx::query_as(
            r#"
            SELECT s.staff_id::text, to_char(s.starts_at, 'HH24:MI')
            FROM case_officer_schedule_slots s
            WHERE s.slot_on = $2::date
              AND s.staff_id::text = ANY($1::text[])
            ORDER BY s.starts_at
            "#,
        )
        .bind(&officers)
        .bind(&target)
        .fetch_all(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead opened slots read failed");
            WriteError::Http(unexpected())
        })?;
        let mut opened: std::collections::HashMap<String, Vec<u32>> = std::collections::HashMap::new();
        for (officer, start) in slot_rows {
            opened.entry(officer).or_default().push(clock_minutes(&start));
        }
        if let Some((officer, slot)) = choose_slot(&officers, &blocks, &opened) {
            return Ok(Some(Placement {
                officer,
                day: target,
                start: clock_text(slot),
            }));
        }
    }
    Ok(None)
}

async fn place_lead(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    lead_id: &str,
    officer: &str,
    day: &str,
    starts_at: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query(
        r#"
        INSERT INTO lead_assignments (lead_id, to_staff_id, reason, assigned_by)
        VALUES ($1::uuid, $2::uuid, 'Initial assignment', $3::uuid)
        "#,
    )
    .bind(lead_id)
    .bind(officer)
    .bind(&caller.staff_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead assignment insert failed");
        unexpected()
    })?;
    let title: String = sqlx::query_scalar(
        "SELECT trim(first_name || ' ' || last_name) FROM leads WHERE id = $1::uuid",
    )
    .bind(lead_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead title read failed");
        unexpected()
    })?;
    sqlx::query(
        r#"
        INSERT INTO calendar_events (
          owner_id, kind, title, starts_at, ends_at, timezone, related_type, related_id
        )
        VALUES (
          $1::uuid,
          'follow_up',
          $2,
          (($3::date + $4::time) AT TIME ZONE 'Asia/Manila'),
          (($3::date + $4::time) AT TIME ZONE 'Asia/Manila') + INTERVAL '1 hour',
          'Asia/Manila',
          'lead',
          $5::uuid
        )
        "#,
    )
    .bind(officer)
    .bind(title)
    .bind(day)
    .bind(starts_at)
    .bind(lead_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead calendar insert failed");
        unexpected()
    })?;
    Ok(())
}

async fn sync_lead_event(
    tx: &mut Transaction<'_, Postgres>,
    lead_id: &str,
    next: &Patched,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let Some(officer) = next.assigned_to.as_deref() else {
        sqlx::query(
            "DELETE FROM calendar_events WHERE related_type = 'lead' AND related_id = $1::uuid",
        )
        .bind(lead_id)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "lead calendar delete failed");
            unexpected()
        })?;
        return Ok(());
    };
    let title = format!("{} {}", next.first_name.trim(), next.last_name.trim());
    let updated = sqlx::query(
        r#"
        UPDATE calendar_events
        SET owner_id = $1::uuid, title = $2
        WHERE related_type = 'lead' AND related_id = $3::uuid
        "#,
    )
    .bind(officer)
    .bind(&title)
    .bind(lead_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead calendar update failed");
        unexpected()
    })?;
    if updated.rows_affected() > 0 {
        return Ok(());
    }
    sqlx::query(
        r#"
        INSERT INTO calendar_events (
          owner_id, kind, title, starts_at, ends_at, timezone, related_type, related_id
        )
        SELECT $1::uuid, 'follow_up', $2, l.created_at, l.created_at + INTERVAL '1 hour',
               'Asia/Manila', 'lead', l.id
        FROM leads l
        WHERE l.id = $3::uuid
        "#,
    )
    .bind(officer)
    .bind(&title)
    .bind(lead_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead calendar backfill failed");
        unexpected()
    })?;
    Ok(())
}

async fn manages_leads(db: &PgPool, staff_id: &str) -> Result<bool, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM staff_assignments a
          JOIN roles r ON r.id = a.role_id
          WHERE a.staff_id = $1::uuid
            AND r.code IN ('admin', 'sales_manager', 'marketing_manager')
        )
        "#,
    )
    .bind(staff_id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead manager lookup failed");
        unexpected()
    })
}

fn convert_required() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "convert_required".into(),
            message: "Open the lead and convert it to a client folio.".into(),
        }),
    )
}

fn readonly_lead() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "lead_readonly".into(),
            message: "Converted leads are read-only.".into(),
        }),
    )
}

fn optional_label(raw: &str, label: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.chars().count() > 200 {
        return Err(invalid(format!("{label} is too long.")));
    }
    Ok(value.to_owned())
}

fn required_note(raw: &str, label: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > 4000 {
        return Err(invalid(format!("{label} is required.")));
    }
    Ok(value.to_owned())
}

fn required_name(raw: &str, label: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > 200 {
        return Err(invalid(format!("{label} is required.")));
    }
    Ok(value.to_owned())
}

fn required_email(raw: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() || !value.contains('@') || value.chars().count() > 320 {
        return Err(invalid("A valid email is required.".into()));
    }
    Ok(value.to_owned())
}

fn optional_phone(raw: &str) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > 40 {
        return Err(invalid("Phone is too long.".into()));
    }
    Ok(Some(value.to_owned()))
}

fn empty_as_none(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn bearer(headers: &HeaderMap) -> Option<String> {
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

fn staff_id(raw: &str) -> Option<String> {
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

fn optional_clear<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

fn is_exclusion(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23P01")
}

fn is_foreign_key(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23503")
}

pub(super) fn invalid(message: String) -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "invalid_request".into(),
            message,
        }),
    )
}

fn unauthorized() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(ErrorBody {
            error: "unauthorized".into(),
            message: "Sign in to continue.".into(),
        }),
    )
}

fn forbidden() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change leads.".into(),
        }),
    )
}

/// True when the lead's proposal has passed internal approval and is still valid:
/// approved, sent, viewed or accepted. No proposal, draft, pending approval,
/// revision requested (negotiation), rejected or expired is not ready.
fn proposal_ready_for_conversion(status: Option<&str>) -> bool {
    matches!(status, Some("approved" | "sent" | "viewed" | "accepted"))
}

fn proposal_not_ready() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "proposal_not_ready".into(),
            message: "A ready proposal is required before this lead can be converted to a client. The proposal must be approved first.".into(),
        }),
    )
}

fn already_converted() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(ErrorBody {
            error: "already_converted".into(),
            message: "This lead is already a client.".into(),
        }),
    )
}

fn not_found_client() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Client not found.".into(),
        }),
    )
}

fn not_found() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Lead not found.".into(),
        }),
    )
}

pub(super) fn unexpected() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody {
            error: "unexpected".into(),
            message: "Something went wrong.".into(),
        }),
    )
}

/// Optional profile text, trimmed and length checked.
fn profile_text(
    raw: &str,
    label: &str,
    max: usize,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(invalid(format!(
            "{label} must be {max} characters or fewer."
        )));
    }
    Ok(value.to_owned())
}

/// Optional country id. Empty clears it; otherwise it must be an active country.
async fn profile_country(
    db: &PgPool,
    raw: &str,
    label: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let unknown = || invalid(format!("Unknown {label} country."));
    if staff_id(raw).is_none() {
        return Err(unknown());
    }
    let id: Option<String> =
        sqlx::query_scalar("SELECT id::text FROM countries WHERE id = $1::uuid AND is_active")
            .bind(raw)
            .fetch_optional(db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead country lookup failed");
                unexpected()
            })?;
    id.map(Some).ok_or_else(unknown)
}

/// Current profile columns that LEAD_SQL does not return.
async fn current_profile(
    db: &PgPool,
    id: &str,
) -> Result<(String, String, String), (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        "SELECT COALESCE(middle_name, ''), COALESCE(preferred_language, ''), COALESCE(timezone, '')
         FROM leads WHERE id = $1::uuid",
    )
    .bind(id)
    .fetch_one(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "lead profile read failed");
        unexpected()
    })
}

async fn apply_patch(
    db: &PgPool,
    caller: &Caller,
    current: &LeadRow,
    body: &PatchLead,
) -> Result<Patched, (StatusCode, Json<ErrorBody>)> {
    let first_name = match &body.first_name {
        Some(value) => required_name(value, "First name")?,
        None => current.first_name.clone(),
    };
    let last_name = match &body.last_name {
        Some(value) => required_name(value, "Last name")?,
        None => current.last_name.clone(),
    };
    let email = match &body.email {
        Some(value) => required_email(value)?,
        None => current.email.clone(),
    };
    let phone = match &body.phone {
        Some(value) => optional_phone(value)?.unwrap_or_default(),
        None => current.phone.clone(),
    };
    let source_id = match &body.source {
        Some(value) => source_id(db, value).await?,
        None => current_source_id(db, &current.id).await?,
    };
    let (stage_id, status) = match &body.stage {
        Some(value) => {
            let (stage_id, status) = stage_for_name(db, value).await?;
            if status == "converted" && current.status != "converted" {
                return Err(convert_required());
            }
            (stage_id, status)
        }
        None => current_stage(db, &current.id).await?,
    };
    let is_fsw = body.is_fsw.unwrap_or(current.is_fsw);
    let interest = match &body.interest {
        Some(value) => optional_label(value, "Interest")?,
        None => current.interest.clone(),
    };
    let assigned_to = match &body.assigned_to {
        None => current.assigned_to.clone(),
        Some(None) => None,
        Some(Some(value)) => optional_officer(db, &caller.branch_id, Some(value)).await?,
    };
    let (current_middle, current_language, current_timezone) =
        current_profile(db, &current.id).await?;
    let middle_name = match &body.middle_name {
        Some(value) => profile_text(value, "Middle name", 200)?,
        None => current_middle,
    };
    let preferred_language = match &body.preferred_language {
        Some(value) => profile_text(value, "Language", 100)?,
        None => current_language,
    };
    let timezone = match &body.timezone {
        Some(value) => profile_text(value, "Timezone", 100)?,
        None => current_timezone,
    };
    let home_address = match &body.home_address {
        Some(value) => profile_text(value, "Home address", 500)?,
        None => current.home_address.clone(),
    };
    let partner_institution_id = match &body.partner_institution_id {
        Some(value) => active_partner(db, value).await?,
        None => empty_as_none(&current.partner_institution_id).map(str::to_owned),
    };
    let nationality_country_id = match &body.nationality_country_id {
        Some(value) => profile_country(db, value, "nationality").await?,
        None => empty_as_none(&current.nationality_country_id).map(str::to_owned),
    };
    let residence_country_id = match &body.residence_country_id {
        Some(value) => profile_country(db, value, "residence").await?,
        None => empty_as_none(&current.residence_country_id).map(str::to_owned),
    };
    let score = match body.score {
        Some(value) if !(0..=100).contains(&value) => {
            return Err(invalid("Lead rating must be between 0 and 100.".into()));
        }
        Some(value) => value,
        None => current.score,
    };
    Ok(Patched {
        first_name,
        last_name,
        email,
        phone,
        source_id,
        stage_id,
        status,
        is_fsw,
        interest,
        assigned_to,
        middle_name,
        partner_institution_id,
        nationality_country_id,
        residence_country_id,
        preferred_language,
        timezone,
        home_address,
        score,
    })
}

async fn save_patch(
    db: &PgPool,
    caller: &Caller,
    id: &str,
    current: &LeadRow,
    next: &Patched,
    meta: &serde_json::Value,
    ip: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let mut tx = db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead update transaction failed");
        unexpected()
    })?;
    let phone = empty_as_none(&next.phone).map(str::to_owned);
    sqlx::query(
        r#"
        UPDATE leads
        SET first_name = $1,
            last_name = $2,
            email = $3,
            phone = $4,
            source_id = $5::uuid,
            interest = $6,
            stage_id = $7::uuid,
            status = $8,
            is_fsw = $9,
            assigned_to = $10::uuid,
            middle_name = NULLIF($13, ''),
            partner_institution_id = $14::uuid,
            nationality_country_id = $15::uuid,
            residence_country_id = $16::uuid,
            preferred_language = NULLIF($17, ''),
            timezone = NULLIF($18, ''),
            home_address = $19,
            rank_score = $20
        WHERE id = $11::uuid AND branch_id = $12::uuid
        "#,
    )
    .bind(&next.first_name)
    .bind(&next.last_name)
    .bind(&next.email)
    .bind(&phone)
    .bind(&next.source_id)
    .bind(&next.interest)
    .bind(&next.stage_id)
    .bind(&next.status)
    .bind(next.is_fsw)
    .bind(&next.assigned_to)
    .bind(id)
    .bind(&caller.branch_id)
    .bind(&next.middle_name)
    .bind(&next.partner_institution_id)
    .bind(&next.nationality_country_id)
    .bind(&next.residence_country_id)
    .bind(&next.preferred_language)
    .bind(&next.timezone)
    .bind(&next.home_address)
    .bind(next.score)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        if let Some(conflict) = unique_conflict(&error) {
            return conflict;
        }
        tracing::error!(%error, "lead update failed");
        unexpected()
    })?;
    if next.assigned_to != current.assigned_to {
        if let Some(officer) = &next.assigned_to {
            sqlx::query(
                r#"
                INSERT INTO lead_assignments (lead_id, from_staff_id, to_staff_id, assigned_by)
                VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid)
                "#,
            )
            .bind(id)
            .bind(&current.assigned_to)
            .bind(officer)
            .bind(&caller.staff_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead assignment insert failed");
                unexpected()
            })?;
        }
    }
    write_audit(&mut tx, caller, "updated", id, meta.clone(), ip).await?;
    sync_lead_event(&mut tx, id, next).await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "lead update commit failed");
        unexpected()
    })?;
    Ok(())
}

#[cfg(test)]
mod distribution_tests {
    use super::*;
    use std::collections::HashMap;

    fn block(officer: &str, start: &str, order: usize) -> DayBlock {
        let start = clock_minutes(start);
        DayBlock {
            officer: officer.to_owned(),
            start,
            end: start + 60,
            order,
        }
    }

    fn officers(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    fn times(list: &[&str]) -> Vec<u32> {
        list.iter().map(|t| clock_minutes(t)).collect()
    }

    /// The hourly starts the old automatic placement used.
    fn hourly() -> Vec<u32> {
        times(&["09:00", "10:00", "11:00", "13:00", "14:00", "15:00", "16:00"])
    }

    fn opened_for(ids: &[&str], slots: Vec<u32>) -> HashMap<String, Vec<u32>> {
        ids.iter().map(|id| (id.to_string(), slots.clone())).collect()
    }

    fn place(
        pool: &[String],
        blocks: &mut Vec<DayBlock>,
        opened: &HashMap<String, Vec<u32>>,
    ) -> Option<(String, String)> {
        let (officer, slot) = choose_slot(pool, blocks, opened)?;
        let order = blocks.len();
        blocks.push(block(&officer, &clock_text(slot), order));
        Some((officer, clock_text(slot)))
    }

    #[test]
    fn spreads_across_available_officers_before_stacking() {
        let pool = officers(&["a", "b", "c"]);
        let opened = opened_for(&["a", "b", "c"], hourly());
        let mut blocks = Vec::new();
        let got: Vec<_> = (0..7)
            .map(|_| place(&pool, &mut blocks, &opened).unwrap())
            .collect();
        assert_eq!(
            got,
            vec![
                ("a".into(), "09:00".into()),
                ("b".into(), "09:00".into()),
                ("c".into(), "09:00".into()),
                ("a".into(), "10:00".into()),
                ("b".into(), "10:00".into()),
                ("c".into(), "10:00".into()),
                ("a".into(), "11:00".into()),
            ]
        );
    }

    #[test]
    fn skips_lunch_and_stops_at_end_of_day() {
        let pool = officers(&["a"]);
        let opened = opened_for(&["a"], hourly());
        let mut blocks = Vec::new();
        let got: Vec<String> = (0..7)
            .map(|_| place(&pool, &mut blocks, &opened).unwrap().1)
            .collect();
        assert_eq!(
            got,
            vec!["09:00", "10:00", "11:00", "13:00", "14:00", "15:00", "16:00"]
        );
        assert_eq!(place(&pool, &mut blocks, &opened), None);
    }

    #[test]
    fn absent_officer_is_not_in_pool() {
        let pool = officers(&["b", "c"]);
        let opened = opened_for(&["a", "b", "c"], hourly());
        let mut blocks = vec![block("a", "09:00", 0)];
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("b".into(), "09:00".into()))
        );
    }

    #[test]
    fn existing_stacked_nine_am_leads_move_to_next_free_hour() {
        let pool = officers(&["a", "b"]);
        let opened = opened_for(&["a", "b"], hourly());
        let mut blocks = vec![
            block("a", "09:00", 0),
            block("a", "09:00", 1),
            block("b", "09:00", 2),
        ];
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("b".into(), "10:00".into())));
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("a".into(), "10:00".into())));
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("b".into(), "11:00".into())));
    }

    #[test]
    fn second_round_starts_with_officer_who_got_first_lead() {
        let pool = officers(&["a", "b", "c"]);
        let opened = opened_for(&["a", "b", "c"], hourly());
        let blocks = vec![
            block("c", "09:00", 0),
            block("a", "09:00", 1),
            block("b", "09:00", 2),
        ];
        assert_eq!(choose_slot(&pool, &blocks, &opened), Some(("c".into(), 10 * 60)));
    }

    #[test]
    fn officer_without_opened_slots_gets_nothing() {
        let pool = officers(&["a", "b"]);
        let opened = opened_for(&["b"], hourly());
        let blocks = Vec::new();
        assert_eq!(choose_slot(&pool, &blocks, &opened), Some(("b".into(), 9 * 60)));
        let none: HashMap<String, Vec<u32>> = HashMap::new();
        assert_eq!(choose_slot(&pool, &blocks, &none), None);
    }

    #[test]
    fn lead_only_lands_in_a_slot_the_officer_opened() {
        let pool = officers(&["a"]);
        let opened = opened_for(&["a"], times(&["10:30", "14:00"]));
        let mut blocks = Vec::new();
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("a".into(), "10:30".into())));
        // One hour after 10:30 is 11:30, so 14:00 is the next opened slot.
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("a".into(), "14:00".into())));
        assert_eq!(place(&pool, &mut blocks, &opened), None);
    }

    #[test]
    fn fewer_than_ten_opened_slots_are_used_as_opened() {
        let pool = officers(&["a"]);
        // Only three slots opened, not ten. No invented slots.
        let opened = opened_for(&["a"], times(&["09:00", "11:00", "15:00"]));
        let mut blocks = Vec::new();
        let got: Vec<String> = (0..3)
            .map(|_| place(&pool, &mut blocks, &opened).unwrap().1)
            .collect();
        assert_eq!(got, vec!["09:00", "11:00", "15:00"]);
        assert_eq!(place(&pool, &mut blocks, &opened), None);
    }

    #[test]
    fn half_hour_slots_still_keep_leads_one_hour_apart() {
        let pool = officers(&["a"]);
        let opened = opened_for(
            &["a"],
            times(&["09:00", "09:30", "10:00", "10:30", "11:00"]),
        );
        let mut blocks = Vec::new();
        let got: Vec<String> = (0..3)
            .map(|_| place(&pool, &mut blocks, &opened).unwrap().1)
            .collect();
        assert_eq!(got, vec!["09:00", "10:00", "11:00"]);
        assert_eq!(place(&pool, &mut blocks, &opened), None);
    }

    #[test]
    fn slot_choices_stay_in_working_time_and_out_of_lunch() {
        for start in SLOT_CHOICES_BEFORE_LUNCH.iter().chain(SLOT_CHOICES_AFTER_LUNCH.iter()) {
            assert!(slot_fits(*start), "{start}");
        }
        assert!(!is_slot_choice(12 * 60));
        assert!(!is_slot_choice(12 * 60 + 30));
        assert!(!is_slot_choice(16 * 60 + 30));
        assert_eq!(SLOT_CHOICES_BEFORE_LUNCH.len(), 5);
    }

    #[test]
    fn round_robin_skips_officer_without_opened_free_slot() {
        let pool = officers(&["a", "b", "c"]);
        let mut opened = opened_for(&["b", "c"], hourly());
        // "a" is next in the round robin but opened nothing today.
        let mut blocks = Vec::new();
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("b".into(), "09:00".into())));
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("c".into(), "09:00".into())));
        // Round robin continues; "a" is still skipped.
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("b".into(), "10:00".into())));
        // "a" opens a slot later: it joins at its place, with the fewest leads.
        opened.insert("a".into(), times(&["09:00"]));
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("a".into(), "09:00".into())));
        assert_eq!(place(&pool, &mut blocks, &opened), Some(("c".into(), "10:00".into())));
    }

    #[test]
    fn round_robin_order_is_unchanged_when_all_officers_opened_slots() {
        let pool = officers(&["a", "b"]);
        let opened = opened_for(&["a", "b"], times(&["09:30", "11:00", "13:00", "15:30", "16:00"]));
        let mut blocks = Vec::new();
        let got: Vec<_> = (0..6).map(|_| place(&pool, &mut blocks, &opened).unwrap()).collect();
        assert_eq!(
            got,
            vec![
                ("a".into(), "09:30".into()),
                ("b".into(), "09:30".into()),
                ("a".into(), "11:00".into()),
                ("b".into(), "11:00".into()),
                ("a".into(), "13:00".into()),
                ("b".into(), "13:00".into()),
            ]
        );
    }

    #[test]
    fn deadline_flag_only_after_three_days_while_lead_is_open() {
        assert!(!deadline_flagged(false, "new"));
        assert!(deadline_flagged(true, "new"));
        assert!(deadline_flagged(true, "contacted"));
        assert!(!deadline_flagged(true, "converted"));
        assert!(!deadline_flagged(true, "lost"));
    }
}
