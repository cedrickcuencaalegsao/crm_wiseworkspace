//! Leads application: lead capture, lists, comments, reassignment, schedules,
//! engagements, conversion, and the client list reads.

pub use crate::domain::leads_rules::*;
use crate::infrastructure::leads_queries::LEAD_SQL;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

use sqlx::{PgPool, Postgres, Transaction};


#[derive(sqlx::FromRow)]
pub struct LeadRow {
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
pub struct LeadBody {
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
pub struct LeadStageChange {
    id: String,
    from_stage: String,
    to_stage: String,
    reason: String,
    changed_by: String,
    changed_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct LeadEngagement {
    id: String,
    kind: String,
    summary: String,
    staff: String,
    occurred_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct ClientBody {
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
pub struct LeadComment {
    author: String,
    body: String,
    created_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct LeadAssignment {
    from_name: String,
    to_name: String,
    reason: String,
    assigned_by: String,
    assigned_at: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct LeadSchedule {
    officer: String,
    starts_at: String,
    ends_at: String,
    location: String,
    status: String,
    notes: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct LeadEvent {
    name: String,
    registered_at: String,
    attended: bool,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct LeadListItem {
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
pub struct LeadListResponse {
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

pub async fn list(
    state: &ApiState,
    headers: HeaderMap,
    query: LeadListQuery,
) -> Result<LeadListResponse, Failure> {
    let caller = authorize(state, &headers).await?;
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
            "mine" => {
                clauses.push("(l.assigned_to = $3::uuid OR l.created_by = $3::uuid)".to_owned())
            }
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
        let fetch_limit = if sort == "top50" {
            i64::from(limit)
        } else {
            limit_plus_one
        };
        crate::infrastructure::leads_queries::lead_list_encoded(
            &state.db,
            sql,
            &caller.branch_id,
            caller.sees_all,
            &caller.staff_id,
            &binds,
            fetch_limit,
            offset,
        )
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
        crate::infrastructure::leads_queries::lead_list_assigned(
            &state.db,
            sql,
            &caller.branch_id,
            caller.sees_all,
            &caller.staff_id,
            &binds,
            fetch_cap,
            limit_plus_one,
            offset,
        )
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
    let total: i64 = crate::infrastructure::leads_queries::lead_list_count(
        &state.db,
        &count_sql,
        &caller.branch_id,
        caller.sees_all,
        &caller.staff_id,
        &binds,
    )
    .await.map_err(|error| {
        tracing::error!(%error, "lead list count failed");
        unexpected()
    })?;
    let total = if sort == "top50" {
        total.min(50)
    } else {
        total
    };
    let has_more = has_more || offset + (rows.len() as i64) < total;

    Ok(LeadListResponse {
        items: rows,
        page,
        limit,
        per_page: limit,
        total,
        has_more,
    })
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct CoAssignmentCountItem {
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
pub struct CoAssignmentCountResponse {
    items: Vec<CoAssignmentCountItem>,
    total_officers: usize,
    total_active_leads: i64,
    total_assigned_leads: i64,
    total_assignment_events: i64,
}

pub async fn co_assignment_counts(
    state: &ApiState,
    headers: HeaderMap,
    query: CoCountQuery,
) -> Result<CoAssignmentCountResponse, Failure> {
    let caller = authorize(state, &headers).await?;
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

    let items = crate::infrastructure::leads_queries::co_assignment_rows(
        &state.db,
        sql,
        &caller.branch_id,
        caller.sees_all,
        &caller.staff_id,
        &binds,
    )
    .await.map_err(|error| {
        tracing::error!(%error, "co assignment counts query failed");
        unexpected()
    })?;

    let total_officers = items.len();
    let total_active_leads = items.iter().map(|i| i.active_leads).sum();
    let total_assigned_leads = items.iter().map(|i| i.total_assigned_leads).sum();
    let total_assignment_events = items.iter().map(|i| i.assignment_events).sum();

    Ok(CoAssignmentCountResponse {
        items,
        total_officers,
        total_active_leads,
        total_assigned_leads,
        total_assignment_events,
    })
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct CoEngagementCountItem {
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
pub struct CoEngagementCountResponse {
    items: Vec<CoEngagementCountItem>,
    total_officers: usize,
    total_engagements: i64,
}

pub async fn co_engagement_counts(
    state: &ApiState,
    headers: HeaderMap,
    query: CoCountQuery,
) -> Result<CoEngagementCountResponse, Failure> {
    let caller = authorize(state, &headers).await?;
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

    let items = crate::infrastructure::leads_queries::co_engagement_rows(
        &state.db,
        sql,
        &caller.branch_id,
        caller.sees_all,
        &caller.staff_id,
        &binds,
    )
    .await.map_err(|error| {
        tracing::error!(%error, "co engagement counts query failed");
        unexpected()
    })?;

    let total_officers = items.len();
    let total_engagements = items.iter().map(|i| i.total_engagements).sum();

    Ok(CoEngagementCountResponse {
        items,
        total_officers,
        total_engagements,
    })
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct EngagementFeedItem {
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
pub struct EngagementFeedResponse {
    items: Vec<EngagementFeedItem>,
    page: u32,
    limit: u32,
    has_more: bool,
}

pub async fn list_engagements(
    state: &ApiState,
    headers: HeaderMap,
    query: EngagementFeedQuery,
) -> Result<EngagementFeedResponse, Failure> {
    let caller = authorize(state, &headers).await?;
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

    let mut rows = crate::infrastructure::leads_queries::engagement_feed_rows(
        &state.db,
        sql,
        &caller.branch_id,
        caller.sees_all,
        &caller.staff_id,
        &binds,
        limit_plus_one,
        offset,
    )
    .await
        .map_err(|error| {
            tracing::error!(%error, "lead engagements feed query failed");
            unexpected()
        })?;

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.truncate(limit as usize);
    }

    Ok(EngagementFeedResponse {
        items: rows,
        page,
        limit,
        has_more,
    })
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct ReassignmentHistoryItem {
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
pub struct ReassignmentHistoryResponse {
    items: Vec<ReassignmentHistoryItem>,
    page: u32,
    limit: u32,
    has_more: bool,
}

pub async fn list_reassignments(
    state: &ApiState,
    headers: HeaderMap,
    query: ReassignmentListQuery,
) -> Result<ReassignmentHistoryResponse, Failure> {
    let caller = authorize(state, &headers).await?;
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

    let mut rows = crate::infrastructure::leads_queries::reassignment_history_rows(
        &state.db,
        sql,
        &caller.branch_id,
        caller.sees_all,
        &caller.staff_id,
        &binds,
        limit_plus_one,
        offset,
    )
    .await
        .map_err(|error| {
            tracing::error!(%error, "lead reassignments history query failed");
            unexpected()
        })?;

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.truncate(limit as usize);
    }

    Ok(ReassignmentHistoryResponse {
        items: rows,
        page,
        limit,
        has_more,
    })
}

pub async fn has_sales_role(db: &PgPool, staff_id: &str) -> Result<bool, Failure> {
    crate::infrastructure::leads_queries::leads_1(db, staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "sales role lookup failed");
        unexpected()
    })
}

pub async fn create(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    body: CreateLead,
) -> Result<(u16, LeadBody), Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
                after_create(state, &caller, &lead).await;
                return Ok((201, lead));
            }
            Err(WriteError::Unique) if attempt == 0 => continue,
            Err(WriteError::Unique) => return Err(unexpected()),
            Err(WriteError::Http(error)) => return Err(error),
        }
    }
    Err(unexpected())
}

pub async fn one(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
) -> Result<LeadBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found());
    };
    let Some(row) = load_lead(&state.db, &id, &caller.branch_id).await? else {
        return Err(not_found());
    };
    let ip = platform::client_ip(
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
    present(&state.db, row, &caller.branch_id).await
}

pub async fn update(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: PatchLead,
) -> Result<LeadBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
    after_update(state, &caller, &body, stage_changed, assignee_changed).await;
    Ok(body)
}

pub async fn remove(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
) -> Result<u16, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
    let label: Option<(String, String, String)> = crate::infrastructure::leads_queries::leads_2(&mut *tx, &id, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead delete lookup failed");
        unexpected()
    })?;
    let Some((lead_no, first_name, last_name)) = label else {
        return Err(not_found());
    };
    let converted: bool = crate::infrastructure::leads_queries::leads_3(&mut *tx, &id, &caller.branch_id).await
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
    crate::infrastructure::leads_queries::leads_4(&mut *tx, &id, &caller.branch_id).await
        .map_err(|error| {
            if is_foreign_key(&error) {
                return Failure::new(
                    422,
                    ErrorBody {
                        error: "lead_in_use".into(),
                        message: "This lead is already a client and cannot be deleted.".into(),
                    },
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
        state,
        &caller,
        &id,
        "Lead deleted",
        &format!("{name} ({lead_no}) was deleted."),
        &[],
        true,
    )
    .await;
    platform::live::publish_refresh(&state.redis).await;
    Ok(204)
}

pub async fn after_create(state: &ApiState, caller: &Caller, lead: &LeadBody) {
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
    platform::live::publish_refresh(&state.redis).await;
}

pub async fn after_update(
    state: &ApiState,
    caller: &Caller,
    lead: &LeadBody,
    stage_changed: bool,
    assignee_changed: bool,
) {
    let mut already = Vec::new();
    if let Some(assignee) = lead.assigned_to.as_deref() {
        if (stage_changed || assignee_changed)
            && tell_assignee(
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
    if stage_changed {
        let skip = already.first().cloned();
        already.extend(tell_other_department(state, caller, lead, skip.as_deref()).await);
    }
    let (title, body) = manager_update(lead, stage_changed, assignee_changed);
    tell_lead_managers(state, caller, &lead.id, &title, &body, &already, false).await;
    platform::live::publish_refresh(&state.redis).await;
}

pub async fn tell_assignee(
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
    platform::live::notify_staff(
        &state.db,
        &state.redis,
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
pub async fn tell_other_department(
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
    let people: Vec<String> = crate::infrastructure::leads_queries::leads_5(&state.db, &caller.branch_id, &codes).await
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
        platform::live::notify_staff(
            &state.db,
            &state.redis,
            &person,
            "lead",
            "Lead moved",
            &body,
            &link,
        )
        .await;
        told.push(person);
    }
    told
}

/// Tells admins and lead managers in the branch, skipping the actor and anyone already told.
pub async fn tell_lead_managers(
    state: &ApiState,
    caller: &Caller,
    lead_id: &str,
    title: &str,
    body: &str,
    already: &[String],
    to_list: bool,
) {
    let people: Vec<(String, String)> = crate::infrastructure::leads_queries::leads_6(&state.db, &caller.branch_id).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "lead manager lookup failed");
        Vec::new()
    });
    for (staff_id, role) in people {
        if staff_id == caller.staff_id || already.iter().any(|id| id == &staff_id) {
            continue;
        }
        let link = manager_link(&role, lead_id, to_list);
        platform::live::notify_staff(
            &state.db,
            &state.redis,
            &staff_id,
            "lead",
            title,
            body,
            &link,
        )
        .await;
    }
}

pub fn manager_update(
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

pub async fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<Caller, Failure> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let Some(access) = crate::infrastructure::lead_scope::lead_access(&state.db, &staff)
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

pub async fn draft_from_create(
    db: &PgPool,
    _caller: &Caller,
    body: &CreateLead,
) -> Result<Draft, Failure> {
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

/// Keeps a leading `+` and the digits, dropping spaces, dashes and brackets.
/// The number must start with a dial code stored in `countries`.
pub async fn phone_with_country_code(db: &PgPool, raw: &str) -> Result<String, Failure> {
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
    let known: bool = crate::infrastructure::leads_queries::leads_7(db, &compact).await
    .map_err(|error| {
        tracing::error!(%error, "dial code lookup failed");
        unexpected()
    })?;
    if !known {
        return Err(invalid(message.into()));
    }
    Ok(compact)
}

/// Birthday as `YYYY-MM-DD`. Optional; must be a real day from 1900 up to today (Asia/Manila).
pub async fn date_of_birth(db: &PgPool, raw: &str) -> Result<Option<String>, Failure> {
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
    let today: String = crate::infrastructure::leads_queries::leads_8(db).await
    .map_err(|error| {
        tracing::error!(%error, "birthday check failed");
        unexpected()
    })?;
    if value > today {
        return Err(invalid_birthday());
    }
    Ok(Some(value))
}

/// Checks the destination is an active destination country. Student inquiries
/// are limited to destination countries that have an active school.
pub async fn destination_country(
    db: &PgPool,
    raw: &str,
    inquiry_type: &str,
    required: bool,
) -> Result<Option<String>, Failure> {
    let raw = raw.trim();
    if raw.is_empty() {
        if required {
            return Err(invalid("Destination country is required.".into()));
        }
        return Ok(None);
    }
    let student = inquiry_type == "student";
    let id: Option<String> = crate::infrastructure::leads_queries::leads_9(db, raw, student).await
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

pub async fn active_partner(db: &PgPool, raw: &str) -> Result<Option<String>, Failure> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let id: Option<String> = crate::infrastructure::leads_queries::leads_10(db, raw).await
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

pub async fn insert_lead(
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
        None => crate::infrastructure::leads_queries::leads_11(&mut *tx).await
        .map_err(|error| {
            tracing::error!(%error, "lead schedule day failed");
            WriteError::Http(unexpected())
        })?,
    };
    // Serialize automatic distribution per branch so two leads captured at the
    // same moment never land on the same officer and slot.
    crate::infrastructure::leads_queries::leads_12(&mut *tx, &caller.branch_id).await
        .map_err(|error| {
            tracing::error!(%error, "lead distribution lock failed");
            WriteError::Http(unexpected())
        })?;
    let placement = distribute_lead(&mut tx, &caller.branch_id, &day).await?;
    let assignee = placement.as_ref().map(|slot| slot.officer.clone());
    // Serialize lead_no generation so concurrent captures always get last + 1 without collisions.
    crate::infrastructure::leads_queries::leads_13(&mut *tx).await
        .map_err(|error| {
            tracing::error!(%error, "lead number lock failed");
            WriteError::Http(unexpected())
        })?;
    // Same full name and same birthday means the lead already exists, even when
    // the email and phone are new. Skipped when no birthday was given.
    if let Some(birthday) = draft.date_of_birth.as_deref() {
        let name = full_lead_name(&draft.first_name, draft.middle_name.as_deref(), &draft.last_name);
        let exists = crate::infrastructure::leads_queries::leads_67(&mut *tx, &name, birthday)
            .await
            .map_err(|error| {
                tracing::error!(%error, "lead name and birthday lookup failed");
                WriteError::Http(unexpected())
            })?;
        if exists {
            return Err(WriteError::Http(lead_already_exists()));
        }
    }
    let id: String = crate::infrastructure::leads_queries::leads_14(&mut *tx, &caller.branch_id, &draft.first_name, &draft.last_name, &draft.email, &draft.phone, &draft.source_id, &draft.interest, draft.is_fsw, &assignee, &caller.staff_id, &draft.partner_institution_id, &draft.middle_name, &draft.home_address, draft.home_pin.map(|pin| pin.0), draft.home_pin.map(|pin| pin.1), &draft.inquiry_type, &draft.inquiry_other, &draft.destination_country_id, &draft.date_of_birth, &draft.social_media).await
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
        crate::infrastructure::leads_queries::leads_15(&mut *tx, &id, event_id).await
        .map_err(|error| {
            if is_unique(&error) {
                return WriteError::Http(Failure::new(
                    409,
                    ErrorBody {
                        error: "already_registered".into(),
                        message: "This lead is already registered.".into(),
                    },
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

pub async fn check_unique(
    state: &ApiState,
    headers: HeaderMap,
    query: CheckUniqueQuery,
) -> Result<UniqueCheckBody, Failure> {
    let _caller = authorize(state, &headers).await?;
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
    Ok(UniqueCheckBody {
        email_taken,
        phone_taken,
    })
}

pub async fn lead_contact_taken(
    db: &PgPool,
    email: &str,
    phone: Option<&str>,
    except_id: Option<&str>,
) -> Result<(bool, bool), Failure> {
    let email = email.trim();
    let phone = phone.unwrap_or("").trim();
    let row: (bool, bool) = crate::infrastructure::leads_queries::leads_16(db, email, phone, except_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead duplicate lookup failed");
        unexpected()
    })?;
    Ok(row)
}

pub async fn reject_duplicates(
    db: &PgPool,
    email: &str,
    phone: Option<&str>,
    except_id: Option<&str>,
) -> Result<(), Failure> {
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
    Err(Failure::new(
        409,
        ErrorBody {
            error: code.into(),
            message: message.into(),
        },
    ))
}

pub fn unique_conflict(error: &sqlx::Error) -> Option<Failure> {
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
    Some(Failure::new(
        409,
        ErrorBody {
            error: code.into(),
            message: message.into(),
        },
    ))
}

pub async fn source_id(db: &PgPool, name: &str) -> Result<Option<String>, Failure> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let id: Option<String> = crate::infrastructure::leads_queries::leads_17(db, name).await
    .map_err(|error| {
        tracing::error!(%error, "lead source lookup failed");
        unexpected()
    })?;
    id.ok_or_else(|| {
        Failure::new(
            422,
            ErrorBody {
                error: "unknown_source".into(),
                message: "Unknown lead source.".into(),
            },
        )
    })
    .map(Some)
}

pub async fn optional_officer(
    db: &PgPool,
    branch_id: &str,
    raw: Option<&str>,
) -> Result<Option<String>, Failure> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Some(id) = staff_id(raw) else {
        return Err(Failure::new(
            422,
            ErrorBody {
                error: "invalid_officer".into(),
                message: "Assignee must be a staff id.".into(),
            },
        ));
    };
    let allowed: bool = crate::infrastructure::leads_queries::leads_18(db, &id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead officer lookup failed");
        unexpected()
    })?;
    if !allowed {
        return Err(Failure::new(
            422,
            ErrorBody {
                error: "invalid_officer".into(),
                message: "Assignee is not an officer in this branch.".into(),
            },
        ));
    }
    Ok(Some(id))
}

pub async fn stage_for_name(db: &PgPool, name: &str) -> Result<(Option<String>, String), Failure> {
    let name = name.trim();
    let row: Option<(String, String)> =
        crate::infrastructure::leads_queries::leads_19(db, name).await
            .map_err(|error| {
                tracing::error!(%error, "lead stage lookup failed");
                unexpected()
            })?;
    let Some((id, code)) = row else {
        return Err(Failure::new(
            422,
            ErrorBody {
                error: "unknown_stage".into(),
                message: "Unknown lead stage.".into(),
            },
        ));
    };
    Ok((Some(id), code))
}

pub async fn current_source_id(db: &PgPool, id: &str) -> Result<Option<String>, Failure> {
    crate::infrastructure::leads_queries::leads_20(db, id).await
        .map_err(|error| {
            tracing::error!(%error, "lead source read failed");
            unexpected()
        })
}

pub async fn current_stage(db: &PgPool, id: &str) -> Result<(Option<String>, String), Failure> {
    crate::infrastructure::leads_queries::leads_21(db, id).await
        .map_err(|error| {
            tracing::error!(%error, "lead stage read failed");
            unexpected()
        })
}

pub async fn load_related(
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
    Failure,
> {
    let comments = crate::infrastructure::leads_queries::leads_22(db, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead comments read failed");
        unexpected()
    })?;
    let assignments = crate::infrastructure::leads_queries::leads_23(db, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead assignments read failed");
        unexpected()
    })?;
    let schedules = crate::infrastructure::leads_queries::leads_24(db, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead schedules read failed");
        unexpected()
    })?;
    let events = crate::infrastructure::leads_queries::leads_25(db, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead events read failed");
        unexpected()
    })?;
    let engagements = crate::infrastructure::leads_queries::leads_26(db, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead engagements read failed");
        unexpected()
    })?;
    let stage_changes = crate::infrastructure::leads_queries::leads_27(db, id, branch_id).await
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

pub async fn load_lead(db: &PgPool, id: &str, branch_id: &str) -> Result<Option<LeadRow>, Failure> {
    crate::infrastructure::leads_queries::leads_28(db, LEAD_SQL, id, branch_id).await
        .map_err(|error| {
            tracing::error!(%error, "lead read failed");
            unexpected()
        })
}

pub async fn load_lead_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<LeadRow>, Failure> {
    crate::infrastructure::leads_queries::leads_29(&mut **tx, LEAD_SQL, id, branch_id).await
        .map_err(|error| {
            tracing::error!(%error, "lead read failed");
            unexpected()
        })
}

pub async fn add_comment(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: CommentBody,
) -> Result<LeadBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
    let comment_id: String = crate::infrastructure::leads_queries::leads_30(&mut *tx, &id, &caller.staff_id, &note).await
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
    reload(&state.db, &id, &caller.branch_id).await
}

pub async fn reassign(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: ReassignBody,
) -> Result<LeadBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
    crate::infrastructure::leads_queries::leads_31(&mut *tx, &officer, &id, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead reassign update failed");
        unexpected()
    })?;
    let assignment_id: String = crate::infrastructure::leads_queries::leads_32(&mut *tx, &id, &from_staff, &officer, &reason, &caller.staff_id).await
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
    reload(&state.db, &id, &caller.branch_id).await
}

pub async fn add_schedule(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: ScheduleBody,
) -> Result<LeadBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
    let saved: Option<(String, String)> = crate::infrastructure::leads_queries::leads_33(&mut *tx, dow, &time, &caller.staff_id, body.slot.trim(), &id, &caller.branch_id).await
    .map_err(|error| {
        if is_exclusion(&error) {
            return Failure::new(
                409,
                ErrorBody {
                    error: "officer_booked".into(),
                    message: "That officer is already booked then.".into(),
                },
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
    reload(&state.db, &id, &caller.branch_id).await
}

pub async fn add_engagement(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: EngagementBody,
) -> Result<LeadBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
    let engagement_id: String = crate::infrastructure::leads_queries::leads_34(&mut *tx, &id, &caller.staff_id, &kind, &summary).await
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
    reload(&state.db, &id, &caller.branch_id).await
}

pub async fn convert(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
) -> Result<ConvertedBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let ip = platform::client_ip(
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
            Ok(body) => return Ok(body),
            Err(WriteError::Unique) if attempt == 0 => continue,
            Err(WriteError::Unique) => return Err(unexpected()),
            Err(WriteError::Http(error)) => return Err(error),
        }
    }
    Err(unexpected())
}

pub async fn convert_once(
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
        crate::infrastructure::leads_queries::leads_35(&mut *tx, id).await
            .map_err(|error| {
                tracing::error!(%error, "lead convert proposal check failed");
                WriteError::Http(unexpected())
            })?;
    if !proposal_ready_for_conversion(proposal_status.as_deref()) {
        return Err(WriteError::Http(proposal_not_ready()));
    }
    let created: Option<(String, String)> = crate::infrastructure::leads_queries::leads_36(&mut *tx, id, &caller.staff_id, &caller.branch_id).await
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
    let prev_stage: String = crate::infrastructure::leads_queries::leads_37(&mut *tx, id, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead convert prior stage read failed");
        WriteError::Http(unexpected())
    })?;
    crate::infrastructure::leads_queries::leads_38(&mut *tx, &client_id, id, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead convert update failed");
        WriteError::Http(unexpected())
    })?;
    crate::infrastructure::leads_queries::leads_39(&mut *tx, &client_id, id).await
    .map_err(|error| {
        tracing::error!(%error, "lead proposal link failed");
        WriteError::Http(unexpected())
    })?;
    crate::infrastructure::leads_queries::leads_40(&mut *tx, &client_id, id).await
    .map_err(|error| {
        tracing::error!(%error, "lead engagement copy failed");
        WriteError::Http(unexpected())
    })?;
    crate::infrastructure::leads_queries::leads_41(&mut *tx, &client_id, &caller.staff_id).await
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
pub async fn queue_welcome_email(
    tx: &mut Transaction<'_, Postgres>,
    client_id: &str,
    lead_id: &str,
) -> Result<String, WriteError> {
    let row: Option<(String, String)> = crate::infrastructure::leads_queries::leads_42(&mut **tx, client_id, lead_id).await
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
        crate::infrastructure::leads_queries::leads_43(&mut **tx, client_id, &lead_email).await
        .map_err(|error| {
            tracing::error!(%error, "lead convert welcome email copy failed");
            WriteError::Http(unexpected())
        })?;
    }

    // Provision an 'invited' client portal login if one does not already exist for this
    // client (and the email is not already claimed by another portal user). The password
    // hash sentinel ('!invited') cannot verify with Argon2, so the account stays locked
    // until the client activates it through the emailed set-password link.
    crate::infrastructure::leads_queries::leads_44(&mut **tx, client_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead convert portal user provision failed");
        WriteError::Http(unexpected())
    })?;

    let existing: bool = crate::infrastructure::leads_queries::leads_45(&mut **tx, client_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead convert welcome email job lookup failed");
        WriteError::Http(unexpected())
    })?;
    if !existing {
        crate::infrastructure::leads_queries::leads_46(&mut **tx, client_id, lead_id).await
        .map_err(|error| {
            tracing::error!(%error, "lead convert welcome email job insert failed");
            WriteError::Http(unexpected())
        })?;
    }
    Ok("queued".to_owned())
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct ClientListItem {
    id: String,
    client_no: String,
    name: String,
}

pub async fn client_list(
    state: &ApiState,
    headers: HeaderMap,
) -> Result<Vec<ClientListItem>, Failure> {
    let caller = authorize(state, &headers).await?;
    let rows = crate::infrastructure::leads_queries::leads_47(&state.db, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "client list failed");
        unexpected()
    })?;
    Ok(rows)
}

pub async fn client_one(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> Result<ClientBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let Some(id) = staff_id(&id) else {
        return Err(not_found_client());
    };
    let row: Option<ClientBody> = crate::infrastructure::leads_queries::leads_48(&state.db, &id, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "client read failed");
        unexpected()
    })?;
    row.ok_or_else(not_found_client)
}

pub async fn present(db: &PgPool, row: LeadRow, branch_id: &str) -> Result<LeadBody, Failure> {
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

pub async fn reload(db: &PgPool, id: &str, branch_id: &str) -> Result<LeadBody, Failure> {
    let Some(row) = load_lead(db, id, branch_id).await? else {
        return Err(unexpected());
    };
    present(db, row, branch_id).await
}

pub async fn lock_status(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<String>, Failure> {
    crate::infrastructure::leads_queries::leads_49(&mut **tx, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead lock failed");
        unexpected()
    })
}

pub async fn lock_owner(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    branch_id: &str,
) -> Result<Option<(String, Option<String>)>, Failure> {
    crate::infrastructure::leads_queries::leads_50(&mut **tx, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead owner lock failed");
        unexpected()
    })
}

pub async fn ensure_editable(db: &PgPool, caller: &Caller, status: &str) -> Result<(), Failure> {
    if status == "converted" && !manages_leads(db, &caller.staff_id).await? {
        return Err(readonly_lead());
    }
    Ok(())
}

pub fn patched_from(row: &LeadRow) -> Patched {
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

pub fn changed_meta(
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

pub async fn write_audit(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    action: &str,
    lead_id: &str,
    meta: serde_json::Value,
    ip: &str,
) -> Result<(), Failure> {
    let meta = serde_json::to_string(&meta).unwrap_or_else(|_| "{}".to_owned());
    crate::infrastructure::leads_queries::leads_51(&mut **tx, &caller.staff_id, action, lead_id, &caller.branch_id, ip, meta).await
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
/// How many days ahead to look when the requested day has no room left.
const DIST_MAX_DAYS: i32 = 60;

/// Distributes a newly captured lead to a case officer who is available on
/// 'day' and opened schedule slots that day, spacing each officer's leads one
/// working hour apart and using only slots the officer opened. When the day is
/// full for every available officer, the next day is tried.
pub async fn distribute_lead(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
    day: &str,
) -> Result<Option<Placement>, WriteError> {
    for offset in 0..DIST_MAX_DAYS {
        let target: String = crate::infrastructure::leads_queries::leads_52(&mut **tx, day, offset).await
            .map_err(|error| {
                tracing::error!(%error, "lead distribution day failed");
                WriteError::Http(unexpected())
            })?;
        let officers: Vec<String> = crate::infrastructure::leads_queries::leads_53(&mut **tx, branch_id, &target).await
        .map_err(|error| {
            tracing::error!(%error, "lead officer pool failed");
            WriteError::Http(unexpected())
        })?;
        if officers.is_empty() {
            continue;
        }
        let rows: Vec<(String, String, String)> = crate::infrastructure::leads_queries::leads_54(&mut **tx, branch_id, &target).await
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
        let slot_rows: Vec<(String, String)> = crate::infrastructure::leads_queries::leads_55(&mut **tx, &officers, &target).await
        .map_err(|error| {
            tracing::error!(%error, "lead opened slots read failed");
            WriteError::Http(unexpected())
        })?;
        let mut opened: std::collections::HashMap<String, Vec<u32>> =
            std::collections::HashMap::new();
        for (officer, start) in slot_rows {
            opened
                .entry(officer)
                .or_default()
                .push(clock_minutes(&start));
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

pub async fn place_lead(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    lead_id: &str,
    officer: &str,
    day: &str,
    starts_at: &str,
) -> Result<(), Failure> {
    crate::infrastructure::leads_queries::leads_56(&mut **tx, lead_id, officer, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead assignment insert failed");
        unexpected()
    })?;
    let title: String = crate::infrastructure::leads_queries::leads_57(&mut **tx, lead_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead title read failed");
        unexpected()
    })?;
    crate::infrastructure::leads_queries::leads_58(&mut **tx, officer, title, day, starts_at, lead_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead calendar insert failed");
        unexpected()
    })?;
    Ok(())
}

pub async fn sync_lead_event(
    tx: &mut Transaction<'_, Postgres>,
    lead_id: &str,
    next: &Patched,
) -> Result<(), Failure> {
    let Some(officer) = next.assigned_to.as_deref() else {
        crate::infrastructure::leads_queries::leads_59(&mut **tx, lead_id).await
        .map_err(|error| {
            tracing::error!(%error, "lead calendar delete failed");
            unexpected()
        })?;
        return Ok(());
    };
    let title = format!("{} {}", next.first_name.trim(), next.last_name.trim());
    let updated = crate::infrastructure::leads_queries::leads_60(&mut **tx, officer, &title, lead_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead calendar update failed");
        unexpected()
    })?;
    if updated.rows_affected() > 0 {
        return Ok(());
    }
    crate::infrastructure::leads_queries::leads_61(&mut **tx, officer, &title, lead_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead calendar backfill failed");
        unexpected()
    })?;
    Ok(())
}

pub async fn manages_leads(db: &PgPool, staff_id: &str) -> Result<bool, Failure> {
    crate::infrastructure::leads_queries::leads_62(db, staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "lead manager lookup failed");
        unexpected()
    })
}

pub fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

pub fn is_exclusion(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23P01")
}

pub fn is_foreign_key(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23503")
}

/// Optional country id. Empty clears it; otherwise it must be an active country.
pub async fn profile_country(
    db: &PgPool,
    raw: &str,
    label: &str,
) -> Result<Option<String>, Failure> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let unknown = || invalid(format!("Unknown {label} country."));
    if staff_id(raw).is_none() {
        return Err(unknown());
    }
    let id: Option<String> =
        crate::infrastructure::leads_queries::leads_63(db, raw).await
            .map_err(|error| {
                tracing::error!(%error, "lead country lookup failed");
                unexpected()
            })?;
    id.map(Some).ok_or_else(unknown)
}

/// Current profile columns that LEAD_SQL does not return.
pub async fn current_profile(db: &PgPool, id: &str) -> Result<(String, String, String), Failure> {
    crate::infrastructure::leads_queries::leads_64(db, id).await
    .map_err(|error| {
        tracing::error!(%error, "lead profile read failed");
        unexpected()
    })
}

pub async fn apply_patch(
    db: &PgPool,
    caller: &Caller,
    current: &LeadRow,
    body: &PatchLead,
) -> Result<Patched, Failure> {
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

pub async fn save_patch(
    db: &PgPool,
    caller: &Caller,
    id: &str,
    current: &LeadRow,
    next: &Patched,
    meta: &serde_json::Value,
    ip: &str,
) -> Result<(), Failure> {
    let mut tx = db.begin().await.map_err(|error| {
        tracing::error!(%error, "lead update transaction failed");
        unexpected()
    })?;
    let phone = empty_as_none(&next.phone).map(str::to_owned);
    crate::infrastructure::leads_queries::leads_65(&mut *tx, &next.first_name, &next.last_name, &next.email, &phone, &next.source_id, &next.interest, &next.stage_id, &next.status, next.is_fsw, &next.assigned_to, id, &caller.branch_id, &next.middle_name, &next.partner_institution_id, &next.nationality_country_id, &next.residence_country_id, &next.preferred_language, &next.timezone, &next.home_address, next.score).await
    .map_err(|error| {
        if let Some(conflict) = unique_conflict(&error) {
            return conflict;
        }
        tracing::error!(%error, "lead update failed");
        unexpected()
    })?;
    if next.assigned_to != current.assigned_to {
        if let Some(officer) = &next.assigned_to {
            crate::infrastructure::leads_queries::leads_66(&mut *tx, id, &current.assigned_to, officer, &caller.staff_id).await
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
pub mod distribution_tests {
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
        times(&[
            "09:00", "10:00", "11:00", "13:00", "14:00", "15:00", "16:00",
        ])
    }

    fn opened_for(ids: &[&str], slots: Vec<u32>) -> HashMap<String, Vec<u32>> {
        ids.iter()
            .map(|id| (id.to_string(), slots.clone()))
            .collect()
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
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("b".into(), "10:00".into()))
        );
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("a".into(), "10:00".into()))
        );
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("b".into(), "11:00".into()))
        );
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
        assert_eq!(
            choose_slot(&pool, &blocks, &opened),
            Some(("c".into(), 10 * 60))
        );
    }

    #[test]
    fn officer_without_opened_slots_gets_nothing() {
        let pool = officers(&["a", "b"]);
        let opened = opened_for(&["b"], hourly());
        let blocks = Vec::new();
        assert_eq!(
            choose_slot(&pool, &blocks, &opened),
            Some(("b".into(), 9 * 60))
        );
        let none: HashMap<String, Vec<u32>> = HashMap::new();
        assert_eq!(choose_slot(&pool, &blocks, &none), None);
    }

    #[test]
    fn lead_only_lands_in_a_slot_the_officer_opened() {
        let pool = officers(&["a"]);
        let opened = opened_for(&["a"], times(&["10:30", "14:00"]));
        let mut blocks = Vec::new();
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("a".into(), "10:30".into()))
        );
        // One hour after 10:30 is 11:30, so 14:00 is the next opened slot.
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("a".into(), "14:00".into()))
        );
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
        for start in SLOT_CHOICES_BEFORE_LUNCH
            .iter()
            .chain(SLOT_CHOICES_AFTER_LUNCH.iter())
        {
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
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("b".into(), "09:00".into()))
        );
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("c".into(), "09:00".into()))
        );
        // Round robin continues; "a" is still skipped.
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("b".into(), "10:00".into()))
        );
        // "a" opens a slot later: it joins at its place, with the fewest leads.
        opened.insert("a".into(), times(&["09:00"]));
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("a".into(), "09:00".into()))
        );
        assert_eq!(
            place(&pool, &mut blocks, &opened),
            Some(("c".into(), "10:00".into()))
        );
    }

    #[test]
    fn round_robin_order_is_unchanged_when_all_officers_opened_slots() {
        let pool = officers(&["a", "b"]);
        let opened = opened_for(
            &["a", "b"],
            times(&["09:30", "11:00", "13:00", "15:30", "16:00"]),
        );
        let mut blocks = Vec::new();
        let got: Vec<_> = (0..6)
            .map(|_| place(&pool, &mut blocks, &opened).unwrap())
            .collect();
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

/// Full name used for the duplicate name + birthday check: first, middle and
/// last name, trimmed, joined with single spaces.
pub fn full_lead_name(first: &str, middle: Option<&str>, last: &str) -> String {
    [Some(first), middle, Some(last)]
        .into_iter()
        .flatten()
        .flat_map(|part| part.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn lead_already_exists() -> Failure {
    Failure::new(
        409,
        ErrorBody {
            error: "lead_already_exists".into(),
            message: "Lead already exists.".into(),
        },
    )
}
