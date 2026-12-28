//! Client Portal profile, preferences & consultant chat endpoints:
//!   * C.8 Profile with engagement, payment, document, proposal & contract history
//!   * C.9 Direct chat with consultant (`/api/portal/messages`)
//!   * C.13 Language, currency, date format, phone region & timezone preferences (`/api/portal/preferences`)

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::ApiState;

use super::{api_err, require_portal_caller, ApiResult};

// ---------------------------------------------------------------------------
// C.8 Profile + Complete History
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct PortalProfileBody {
    id: String,
    client_no: String,
    first_name: String,
    middle_name: Option<String>,
    last_name: String,
    full_name: String,
    email: String,
    phone: Option<String>,
    date_of_birth: Option<String>,
    nationality: Option<String>,
    residence_country: Option<String>,
    destination_country: Option<String>,
    preferred_language: Option<String>,
    preferred_currency: Option<String>,
    date_format: String,
    phone_region: String,
    timezone: Option<String>,
    status: String,
    stage: Option<String>,
    branch_name: Option<String>,
    case_officer: Option<String>,
    admission_officer: Option<String>,
    processing_officer: Option<String>,
    created_at: String,
    /// Lead details carried over from the linked lead (clients.lead_id or leads.converted_client_id).
    source: Option<String>,
    interest: Option<String>,
    partner_name: Option<String>,
    partner_kind: Option<String>,
    language: Option<String>,
    home_address: Option<String>,
    lead_no: Option<String>,
    applicants: Vec<PortalApplicantBody>,
    engagements: Vec<PortalEngagementBody>,
    payments: Vec<ProfilePaymentHistory>,
    documents: Vec<ProfileDocumentHistory>,
    proposals: Vec<ProfileProposalHistory>,
    contracts: Vec<ProfileContractHistory>,
    /// Activity & history: lead stage changes, assignments, schedules, engagements,
    /// events, plus client stage history. Internal lead comments are not included.
    activity: Vec<PortalActivityItem>,
}

#[derive(Serialize)]
struct PortalActivityItem {
    id: String,
    /// stage_change | assignment | schedule | engagement | event | client_stage_change
    kind: String,
    title: String,
    detail: String,
    /// UTC, formatted like the staff lead activity list: YYYY-MM-DD HH24:MI:SS.
    occurred_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct PortalApplicantBody {
    id: String,
    relationship: String,
    full_name: String,
    date_of_birth: Option<String>,
    nationality: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct PortalEngagementBody {
    id: String,
    kind: String,
    summary: String,
    occurred_at: String,
    staff_name: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProfilePaymentHistory {
    id: String,
    payment_no: String,
    invoice_no: Option<String>,
    method: String,
    status: String,
    currency: String,
    amount_minor: i64,
    received_at: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProfileDocumentHistory {
    id: String,
    document_type_name: String,
    file_name: String,
    review_status: String,
    rejection_reason: Option<String>,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProfileProposalHistory {
    id: String,
    proposal_no: String,
    status: String,
    currency: String,
    total_minor: i64,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProfileContractHistory {
    id: String,
    contract_no: String,
    kind: String,
    status: String,
    signed_at: Option<String>,
    created_at: String,
}

#[derive(sqlx::FromRow)]
struct ClientProfileRow {
    id: String,
    client_no: String,
    first_name: String,
    middle_name: Option<String>,
    last_name: String,
    email: String,
    phone: Option<String>,
    date_of_birth: Option<String>,
    nationality: Option<String>,
    residence_country: Option<String>,
    destination_country: Option<String>,
    preferred_language: Option<String>,
    preferred_currency: Option<String>,
    date_format: String,
    phone_region: String,
    timezone: Option<String>,
    status: String,
    stage: Option<String>,
    branch_name: Option<String>,
    case_officer: Option<String>,
    admission_officer: Option<String>,
    processing_officer: Option<String>,
    created_at: String,
    source: Option<String>,
    interest: Option<String>,
    partner_name: Option<String>,
    partner_kind: Option<String>,
    language: Option<String>,
    home_address: Option<String>,
    lead_no: Option<String>,
    lead_id: Option<String>,
}

pub(super) async fn profile(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<PortalProfileBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let client: Option<ClientProfileRow> = sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.client_no,
               c.first_name,
               c.middle_name,
               c.last_name,
               COALESCE(c.email::text, pu.email::text, '') AS email,
               c.phone,
               COALESCE(to_char(c.date_of_birth, 'YYYY-MM-DD'), to_char(l.date_of_birth, 'YYYY-MM-DD')) AS date_of_birth,
               COALESCE(nat.name, lnat.name) AS nationality,
               COALESCE(res.name, lres.name) AS residence_country,
               COALESCE(dest.name, ldest.name) AS destination_country,
               COALESCE(pu.preferred_language, NULLIF(TRIM(c.preferred_language), ''), NULLIF(TRIM(l.preferred_language), '')) AS preferred_language,
               pu.preferred_currency::text AS preferred_currency,
               COALESCE(pu.date_format, 'locale') AS date_format,
               COALESCE(pu.phone_region, 'PH') AS phone_region,
               COALESCE(NULLIF(TRIM(c.timezone), ''), NULLIF(TRIM(l.timezone), '')) AS timezone,
               c.status,
               st.name AS stage,
               b.name AS branch_name,
               NULLIF(TRIM(CONCAT_WS(' ', co.first_name, co.last_name)), '') AS case_officer,
               (
                   SELECT NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '')
                   FROM client_assignments ca
                   JOIN staff_users su ON su.id = ca.staff_id
                   WHERE ca.client_id = c.id AND ca.assignment_role = 'admission' AND ca.unassigned_at IS NULL
                   ORDER BY ca.assigned_at DESC
                   LIMIT 1
               ) AS admission_officer,
               (
                   SELECT NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '')
                   FROM client_assignments ca
                   JOIN staff_users su ON su.id = ca.staff_id
                   WHERE ca.client_id = c.id AND ca.assignment_role = 'processing' AND ca.unassigned_at IS NULL
                   ORDER BY ca.assigned_at DESC
                   LIMIT 1
               ) AS processing_officer,
               to_char(c.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS created_at,
               NULLIF(TRIM(lsrc.name), '') AS source,
               NULLIF(TRIM(l.interest), '') AS interest,
               NULLIF(TRIM(lpartner.name), '') AS partner_name,
               NULLIF(TRIM(lpartner.kind), '') AS partner_kind,
               COALESCE(NULLIF(TRIM(c.preferred_language), ''), NULLIF(TRIM(l.preferred_language), '')) AS language,
               NULLIF(TRIM(l.home_address), '') AS home_address,
               l.lead_no,
               l.id::text AS lead_id
        FROM clients c
        LEFT JOIN portal_users pu ON pu.client_id = c.id
        LEFT JOIN countries nat ON nat.id = c.nationality_country_id
        LEFT JOIN countries res ON res.id = c.residence_country_id
        LEFT JOIN countries dest ON dest.id = c.destination_country_id
        LEFT JOIN LATERAL (
            SELECT ld.*
            FROM leads ld
            WHERE ld.id = c.lead_id OR ld.converted_client_id = c.id
            ORDER BY (ld.id = c.lead_id) DESC NULLS LAST, ld.created_at ASC
            LIMIT 1
        ) l ON TRUE
        LEFT JOIN countries lnat ON lnat.id = l.nationality_country_id
        LEFT JOIN countries lres ON lres.id = l.residence_country_id
        LEFT JOIN countries ldest ON ldest.id = l.destination_country_id
        LEFT JOIN lead_sources lsrc ON lsrc.id = l.source_id
        LEFT JOIN partner_institutions lpartner ON lpartner.id = l.partner_institution_id
        LEFT JOIN stages st ON st.id = c.stage_id
        LEFT JOIN branches b ON b.id = c.branch_id
        LEFT JOIN staff_users co ON co.id = c.case_officer_id
        WHERE c.id::text = $1
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: client query failed");
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load profile.")
    })?;

    let Some(client) = client else {
        return Err(api_err(StatusCode::NOT_FOUND, "not_found", "Client folio not found."));
    };

    let applicants: Vec<PortalApplicantBody> = sqlx::query_as(
        r#"
        SELECT a.id::text AS id,
               a.relationship,
               TRIM(CONCAT_WS(' ', a.first_name, a.last_name)) AS full_name,
               to_char(a.date_of_birth, 'YYYY-MM-DD') AS date_of_birth,
               nat.name AS nationality
        FROM client_applicants a
        LEFT JOIN countries nat ON nat.id = a.nationality_country_id
        WHERE a.client_id::text = $1
        ORDER BY a.created_at ASC
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: applicants history query failed");
        Vec::new()
    });

    let engagements: Vec<PortalEngagementBody> = sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.kind,
               e.summary,
               to_char(e.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS staff_name
        FROM client_engagements e
        JOIN staff_users su ON su.id = e.staff_id
        WHERE e.client_id::text = $1
        ORDER BY e.occurred_at DESC, e.id DESC
        LIMIT 25
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: engagements history query failed");
        Vec::new()
    });

    let payments: Vec<ProfilePaymentHistory> = sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.payment_no,
               i.invoice_no,
               p.method,
               p.status,
               p.currency::text AS currency,
               p.amount_minor,
               to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS received_at
        FROM payments p
        LEFT JOIN invoices i ON i.id = p.invoice_id
        WHERE p.client_id::text = $1
        ORDER BY COALESCE(p.received_at, p.created_at) DESC
        LIMIT 25
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: payments history query failed");
        Vec::new()
    });

    let documents: Vec<ProfileDocumentHistory> = sqlx::query_as(
        r#"
        SELECT d.id::text AS id,
               dt.name AS document_type_name,
               d.file_name,
               d.review_status,
               d.rejection_reason,
               to_char(d.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1
        ORDER BY d.created_at DESC
        LIMIT 25
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: documents history query failed");
        Vec::new()
    });

    let proposals: Vec<ProfileProposalHistory> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               proposal_no,
               status,
               currency::text AS currency,
               total_minor,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM proposals
        WHERE client_id::text = $1 AND status NOT IN ('draft', 'pending_approval')
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: proposals history query failed");
        Vec::new()
    });

    let contracts: Vec<ProfileContractHistory> = sqlx::query_as(
        r#"
        SELECT id::text AS id,
               contract_no,
               kind,
               status,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM contracts
        WHERE client_id::text = $1 AND status <> 'draft'
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: contracts history query failed");
        Vec::new()
    });

    let activity = load_activity(&state, &caller.client_id.to_string(), client.lead_id.as_deref()).await;

    let full_name = [
        client.first_name.trim(),
        client.middle_name.as_deref().unwrap_or("").trim(),
        client.last_name.trim(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");

    Ok(Json(PortalProfileBody {
        id: client.id,
        client_no: client.client_no,
        first_name: client.first_name,
        middle_name: client.middle_name,
        last_name: client.last_name,
        full_name,
        email: client.email,
        phone: client.phone,
        date_of_birth: client.date_of_birth,
        nationality: client.nationality,
        residence_country: client.residence_country,
        destination_country: client.destination_country,
        preferred_language: client.preferred_language,
        preferred_currency: client.preferred_currency,
        date_format: client.date_format,
        phone_region: client.phone_region,
        timezone: client.timezone,
        status: client.status,
        stage: client.stage,
        branch_name: client.branch_name,
        case_officer: client.case_officer,
        admission_officer: client.admission_officer,
        processing_officer: client.processing_officer,
        created_at: client.created_at,
        source: client.source,
        interest: client.interest,
        partner_name: client.partner_name,
        partner_kind: client.partner_kind,
        language: client.language,
        home_address: client.home_address,
        lead_no: client.lead_no,
        applicants,
        engagements,
        payments,
        documents,
        proposals,
        contracts,
        activity,
    }))
}

#[derive(sqlx::FromRow)]
struct ActivityStageRow {
    id: String,
    from_stage: String,
    to_stage: String,
    reason: String,
    changed_by: String,
    changed_at: String,
}

#[derive(sqlx::FromRow)]
struct ActivityAssignmentRow {
    id: String,
    from_name: String,
    to_name: String,
    reason: String,
    assigned_by: String,
    assigned_at: String,
}

#[derive(sqlx::FromRow)]
struct ActivityScheduleRow {
    id: String,
    officer: String,
    starts_at: String,
    ends_at: String,
    location: String,
    status: String,
    notes: String,
}

#[derive(sqlx::FromRow)]
struct ActivityEngagementRow {
    id: String,
    kind: String,
    summary: String,
    staff: String,
    occurred_at: String,
}

#[derive(sqlx::FromRow)]
struct ActivityEventRow {
    id: String,
    name: String,
    registered_at: String,
    attended: bool,
}

/// Mirrors the staff lead page helpers: blank values show as an em dash and
/// underscores become spaces.
fn shown(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.replace('_', " ")
    }
}

fn shown_time(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.trim_end_matches('Z').replace('T', " ")
    }
}

fn schedule_title(starts_at: &str, ends_at: &str) -> String {
    let start = shown_time(starts_at);
    let end = shown_time(ends_at);
    match (start.split_once(' '), end.split_once(' ')) {
        (Some((start_date, start_clock)), Some((end_date, end_clock))) if start_date == end_date => {
            format!("{start_clock} – {end_clock}")
        }
        _ => format!("{start} – {end}"),
    }
}

fn stage_detail(reason: &str, changed_by: &str) -> String {
    if reason.trim().is_empty() {
        format!("Stage changed · by {}", shown(changed_by))
    } else {
        format!("{} · by {}", reason.trim(), shown(changed_by))
    }
}

/// Builds the client's Activity & History, matching the staff lead "Activity & History"
/// list (assignments, schedules, engagements, stage changes, events) and adding the
/// client's own stage history after conversion. Internal staff comments on the lead
/// (lead_comments has no client-visibility flag) are deliberately left out.
/// Every query is scoped to the logged-in portal client.
async fn load_activity(
    state: &ApiState,
    client_id: &str,
    lead_id: Option<&str>,
) -> Vec<PortalActivityItem> {
    let mut items: Vec<PortalActivityItem> = Vec::new();
    let lead = lead_id.unwrap_or("");

    if !lead.is_empty() {
        let stage_changes: Vec<ActivityStageRow> = sqlx::query_as(
            r#"
            SELECT a.id::text AS id,
                   COALESCE(a.meta->'changes'->'stage'->>'from', '') AS from_stage,
                   COALESCE(a.meta->'changes'->'stage'->>'to', '') AS to_stage,
                   COALESCE(a.meta->>'reason', '') AS reason,
                   COALESCE(NULLIF(trim(u.first_name || ' ' || u.last_name), ''), 'System') AS changed_by,
                   to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS changed_at
            FROM audit_logs a
            JOIN leads l ON l.id = a.entity_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            LEFT JOIN staff_users u ON u.id = a.actor_id
            WHERE a.entity_type = 'lead'
              AND a.entity_id = $2::uuid
              AND a.meta->'changes' ? 'stage'
            ORDER BY a.created_at DESC, a.id DESC
            "#,
        )
        .bind(client_id)
        .bind(lead)
        .fetch_all(&state.db)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, client_id, "portal profile: lead stage changes query failed");
            Vec::new()
        });
        for row in stage_changes {
            items.push(PortalActivityItem {
                id: format!("lead-stage-{}", row.id),
                kind: "stage_change".to_owned(),
                title: format!("{} → {}", shown(&row.from_stage), shown(&row.to_stage)),
                detail: stage_detail(&row.reason, &row.changed_by),
                occurred_at: row.changed_at,
            });
        }

        let assignments: Vec<ActivityAssignmentRow> = sqlx::query_as(
            r#"
            SELECT a.id::text AS id,
                   COALESCE(trim(f.first_name || ' ' || f.last_name), '') AS from_name,
                   COALESCE(trim(t.first_name || ' ' || t.last_name), '') AS to_name,
                   COALESCE(a.reason, '') AS reason,
                   COALESCE(trim(b.first_name || ' ' || b.last_name), '') AS assigned_by,
                   to_char(a.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS assigned_at
            FROM lead_assignments a
            JOIN leads l ON l.id = a.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            JOIN staff_users t ON t.id = a.to_staff_id
            JOIN staff_users b ON b.id = a.assigned_by
            LEFT JOIN staff_users f ON f.id = a.from_staff_id
            WHERE a.lead_id = $2::uuid
            ORDER BY a.assigned_at DESC, a.id DESC
            "#,
        )
        .bind(client_id)
        .bind(lead)
        .fetch_all(&state.db)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, client_id, "portal profile: lead assignments query failed");
            Vec::new()
        });
        for row in assignments {
            let from = if row.from_name.trim().is_empty() {
                "Unassigned".to_owned()
            } else {
                row.from_name.clone()
            };
            items.push(PortalActivityItem {
                id: format!("assignment-{}", row.id),
                kind: "assignment".to_owned(),
                title: format!("{from} → {}", shown(&row.to_name)),
                detail: format!("{} · by {}", shown(&row.reason), shown(&row.assigned_by)),
                occurred_at: row.assigned_at,
            });
        }

        let schedules: Vec<ActivityScheduleRow> = sqlx::query_as(
            r#"
            SELECT s.id::text AS id,
                   COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS officer,
                   to_char(s.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS starts_at,
                   to_char(s.ends_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS ends_at,
                   COALESCE(s.location, '') AS location,
                   s.status,
                   COALESCE(s.notes, '') AS notes
            FROM lead_schedules s
            JOIN leads l ON l.id = s.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            JOIN staff_users u ON u.id = s.staff_id
            WHERE s.lead_id = $2::uuid
            ORDER BY s.starts_at DESC, s.id DESC
            "#,
        )
        .bind(client_id)
        .bind(lead)
        .fetch_all(&state.db)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, client_id, "portal profile: lead schedules query failed");
            Vec::new()
        });
        for row in schedules {
            items.push(PortalActivityItem {
                id: format!("schedule-{}", row.id),
                kind: "schedule".to_owned(),
                title: schedule_title(&row.starts_at, &row.ends_at),
                detail: format!(
                    "{} · {} · {} · {}",
                    shown(&row.officer),
                    shown(&row.status),
                    shown(&row.location),
                    shown(&row.notes),
                ),
                occurred_at: row.starts_at,
            });
        }

        let events: Vec<ActivityEventRow> = sqlx::query_as(
            r#"
            SELECT r.id::text AS id,
                   e.name,
                   to_char(r.registered_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS registered_at,
                   r.attended
            FROM lead_event_registrations r
            JOIN leads l ON l.id = r.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            JOIN events e ON e.id = r.event_id
            WHERE r.lead_id = $2::uuid
            ORDER BY r.registered_at DESC, r.id DESC
            "#,
        )
        .bind(client_id)
        .bind(lead)
        .fetch_all(&state.db)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, client_id, "portal profile: lead events query failed");
            Vec::new()
        });
        for row in events {
            items.push(PortalActivityItem {
                id: format!("event-{}", row.id),
                kind: "event".to_owned(),
                title: row.name,
                detail: if row.attended { "Attended".to_owned() } else { "Registered".to_owned() },
                occurred_at: row.registered_at,
            });
        }
    }

    // Engagements: the lead's engagements plus any client engagements logged after
    // conversion. Conversion copies lead engagements into client_engagements, so
    // identical copies (same staff, kind, summary and time) are shown only once.
    let engagements: Vec<ActivityEngagementRow> = sqlx::query_as(
        r#"
        WITH lead_rows AS (
            SELECT e.id, e.staff_id, e.kind, e.summary, e.occurred_at
            FROM lead_engagements e
            JOIN leads l ON l.id = e.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            WHERE $2 <> '' AND e.lead_id = NULLIF($2, '')::uuid
        ),
        client_rows AS (
            SELECT e.id, e.staff_id, e.kind, e.summary, e.occurred_at
            FROM client_engagements e
            WHERE e.client_id::text = $1
              AND NOT EXISTS (
                  SELECT 1 FROM lead_rows lr
                  WHERE lr.staff_id = e.staff_id
                    AND lr.kind = e.kind
                    AND lr.summary = e.summary
                    AND lr.occurred_at = e.occurred_at
              )
        )
        SELECT x.id::text AS id,
               x.kind,
               x.summary,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS staff,
               to_char(x.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS occurred_at
        FROM (SELECT * FROM lead_rows UNION ALL SELECT * FROM client_rows) x
        JOIN staff_users u ON u.id = x.staff_id
        ORDER BY x.occurred_at DESC, x.id DESC
        "#,
    )
    .bind(client_id)
    .bind(lead)
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id, "portal profile: engagements activity query failed");
        Vec::new()
    });
    for row in engagements {
        items.push(PortalActivityItem {
            id: format!("engagement-{}", row.id),
            kind: "engagement".to_owned(),
            title: row.summary,
            detail: format!("{} · {}", shown(&row.kind), shown(&row.staff)),
            occurred_at: row.occurred_at,
        });
    }

    // Client stage history after conversion. The earliest row is the intake stage
    // written when the lead was converted; the lead's "→ Converted" entry already
    // records that moment, so it is skipped when the client came from a lead.
    let client_stages: Vec<ActivityStageRow> = sqlx::query_as(
        r#"
        SELECT h.id::text AS id,
               COALESCE(LAG(st.name) OVER (ORDER BY h.changed_at, h.id), '') AS from_stage,
               st.name AS to_stage,
               COALESCE(h.notes, '') AS reason,
               COALESCE(NULLIF(trim(u.first_name || ' ' || u.last_name), ''), 'System') AS changed_by,
               to_char(h.changed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS changed_at
        FROM client_stage_history h
        JOIN stages st ON st.id = h.stage_id
        LEFT JOIN staff_users u ON u.id = h.changed_by
        WHERE h.client_id::text = $1
        ORDER BY h.changed_at ASC, h.id ASC
        "#,
    )
    .bind(client_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id, "portal profile: client stage history query failed");
        Vec::new()
    });
    for (index, row) in client_stages.into_iter().enumerate() {
        if index == 0 && !lead.is_empty() {
            continue;
        }
        let title = if row.from_stage.trim().is_empty() {
            shown(&row.to_stage)
        } else {
            format!("{} → {}", shown(&row.from_stage), shown(&row.to_stage))
        };
        items.push(PortalActivityItem {
            id: format!("client-stage-{}", row.id),
            kind: "client_stage_change".to_owned(),
            title,
            detail: stage_detail(&row.reason, &row.changed_by),
            occurred_at: row.changed_at,
        });
    }

    items.sort_by(|left, right| right.occurred_at.cmp(&left.occurred_at));
    items
}

// ---------------------------------------------------------------------------
// C.13 Preferences: language, currency, date format, phone region, timezone
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub(super) struct UpdatePreferencesRequest {
    #[serde(default)]
    preferred_language: Option<String>,
    #[serde(default)]
    preferred_currency: Option<String>,
    #[serde(default)]
    date_format: Option<String>,
    #[serde(default)]
    phone_region: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    phone: Option<String>,
}

#[derive(Serialize)]
pub(super) struct PreferencesBody {
    preferred_language: Option<String>,
    preferred_currency: Option<String>,
    date_format: String,
    phone_region: String,
    timezone: Option<String>,
    phone: Option<String>,
}

pub(super) async fn update_preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(req): Json<UpdatePreferencesRequest>,
) -> ApiResult<PreferencesBody> {
    let caller = require_portal_caller(&state, &headers)?;

    let lang = req
        .preferred_language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());
    if let Some(ref l) = lang {
        if !matches!(l.as_str(), "en" | "fil") {
            return Err(api_err(
                StatusCode::BAD_REQUEST,
                "invalid_language",
                "Supported languages are 'en' and 'fil'.",
            ));
        }
    }

    let currency = req
        .preferred_currency
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase());
    if let Some(ref c) = currency {
        if c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_uppercase()) {
            return Err(api_err(
                StatusCode::BAD_REQUEST,
                "invalid_currency",
                "Currency must be a 3-letter ISO code (e.g. PHP, USD, AUD, CAD).",
            ));
        }
    }

    let date_format = req
        .date_format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());
    if let Some(ref df) = date_format {
        if !matches!(df.as_str(), "locale" | "iso" | "dmy" | "mdy") {
            return Err(api_err(
                StatusCode::BAD_REQUEST,
                "invalid_date_format",
                "Supported date formats: locale, iso, dmy, mdy.",
            ));
        }
    }

    let phone_region = req
        .phone_region
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase());
    if let Some(ref pr) = phone_region {
        if pr.len() != 2 || !pr.chars().all(|ch| ch.is_ascii_uppercase()) {
            return Err(api_err(
                StatusCode::BAD_REQUEST,
                "invalid_phone_region",
                "Phone region must be a 2-letter country code (e.g. PH, AU, CA, US, GB).",
            ));
        }
    }

    let timezone = req
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .map(str::to_owned);

    let phone = req
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 40)
        .map(str::to_owned);

    sqlx::query(
        r#"
        UPDATE portal_users
        SET preferred_language = COALESCE($2, preferred_language),
            preferred_currency = COALESCE($3, preferred_currency),
            date_format = COALESCE($4, date_format),
            phone_region = COALESCE($5, phone_region)
        WHERE id::text = $1
        "#,
    )
    .bind(caller.portal_user_id.to_string())
    .bind(&lang)
    .bind(&currency)
    .bind(&date_format)
    .bind(&phone_region)
    .execute(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not update portal preferences."))?;

    sqlx::query(
        r#"
        UPDATE clients
        SET preferred_language = COALESCE($2, preferred_language),
            timezone = COALESCE($3, timezone),
            phone = COALESCE($4, phone)
        WHERE id::text = $1
        "#,
    )
    .bind(caller.client_id.to_string())
    .bind(&lang)
    .bind(&timezone)
    .bind(&phone)
    .execute(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not update client preferences."))?;

    let saved: (Option<String>, Option<String>, String, String, Option<String>, Option<String>) =
        sqlx::query_as(
            r#"
            SELECT COALESCE(pu.preferred_language, c.preferred_language),
                   pu.preferred_currency::text,
                   COALESCE(pu.date_format, 'locale'),
                   COALESCE(pu.phone_region, 'PH'),
                   c.timezone,
                   c.phone
            FROM portal_users pu
            JOIN clients c ON c.id = pu.client_id
            WHERE pu.id::text = $1
            "#,
        )
        .bind(caller.portal_user_id.to_string())
        .fetch_one(&state.db)
        .await
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not load saved preferences."))?;

    Ok(Json(PreferencesBody {
        preferred_language: saved.0,
        preferred_currency: saved.1,
        date_format: saved.2,
        phone_region: saved.3,
        timezone: saved.4,
        phone: saved.5,
    }))
}

// ---------------------------------------------------------------------------
// C.9 Direct Chat with Consultant
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct MessagesThreadBody {
    conversation_id: Option<String>,
    consultant_name: String,
    consultant_role: String,
    messages: Vec<PortalMessageItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct PortalMessageItem {
    id: String,
    direction: String, // "inbound" = from client, "outbound" = from consultant
    sender_name: String,
    body: String,
    status: String,
    created_at: String,
}

#[derive(sqlx::FromRow)]
struct ConsultantRow {
    branch_id: String,
    case_officer_id: Option<String>,
    consultant_name: Option<String>,
}

async fn load_consultant_info(
    db: &sqlx::PgPool,
    client_id: &str,
) -> Result<ConsultantRow, (StatusCode, Json<super::ErrorBody>)> {
    sqlx::query_as(
        r#"
        SELECT c.branch_id::text AS branch_id,
               c.case_officer_id::text AS case_officer_id,
               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '') AS consultant_name
        FROM clients c
        LEFT JOIN staff_users su ON su.id = c.case_officer_id
        WHERE c.id::text = $1
        "#,
    )
    .bind(client_id)
    .fetch_optional(db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to load consultant info."))?
    .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "not_found", "Client folio not found."))
}

pub(super) async fn list_messages(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<MessagesThreadBody> {
    let caller = require_portal_caller(&state, &headers)?;
    let consultant = load_consultant_info(&state.db, &caller.client_id.to_string()).await?;

    let conv_id: Option<String> = sqlx::query_scalar(
        r#"
        SELECT id::text
        FROM conversations
        WHERE subject_type = 'client' AND subject_id::text = $1 AND channel = 'portal'
        ORDER BY created_at ASC
        LIMIT 1
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    let messages: Vec<PortalMessageItem> = if let Some(ref cid) = conv_id {
        sqlx::query_as(
            r#"
            SELECT m.id::text AS id,
                   m.direction,
                   CASE m.direction
                       WHEN 'outbound' THEN COALESCE(
                           NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''),
                           'Consultant'
                       )
                       ELSE 'You'
                   END AS sender_name,
                   COALESCE(m.body, '') AS body,
                   m.status,
                   to_char(m.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
            FROM messages m
            LEFT JOIN staff_users su ON su.id = m.sent_by
            WHERE m.conversation_id::text = $1
            ORDER BY m.created_at ASC, m.id ASC
            LIMIT 200
            "#,
        )
        .bind(cid)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default()
    } else {
        Vec::new()
    };

    Ok(Json(MessagesThreadBody {
        conversation_id: conv_id,
        consultant_name: consultant
            .consultant_name
            .unwrap_or_else(|| "Wise Immigration Support".to_owned()),
        consultant_role: "Assigned Consultant".to_owned(),
        messages,
    }))
}

#[derive(Deserialize)]
pub(super) struct SendMessageRequest {
    body: String,
}

pub(super) async fn send_message(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(req): Json<SendMessageRequest>,
) -> ApiResult<PortalMessageItem> {
    let caller = require_portal_caller(&state, &headers)?;
    let trimmed = req.body.trim();
    if trimmed.is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "empty_message", "Please type a message."));
    }
    if trimmed.len() > 4000 {
        return Err(api_err(StatusCode::BAD_REQUEST, "too_long", "Message is too long (max 4000 characters)."));
    }

    let consultant = load_consultant_info(&state.db, &caller.client_id.to_string()).await?;

    // Find or create the client's portal conversation
    let existing: Option<String> = sqlx::query_scalar(
        r#"
        SELECT id::text
        FROM conversations
        WHERE subject_type = 'client' AND subject_id::text = $1 AND channel = 'portal'
        ORDER BY created_at ASC
        LIMIT 1
        "#,
    )
    .bind(caller.client_id.to_string())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database error."))?;

    let conv_id = match existing {
        Some(id) => id,
        None => sqlx::query_scalar(
            r#"
            INSERT INTO conversations (branch_id, subject_type, subject_id, channel, external_id, assigned_to, status, last_message_at)
            VALUES ($1::uuid, 'client', $2::uuid, 'portal', $2, NULLIF($3, '')::uuid, 'open', now())
            ON CONFLICT (channel, external_id) DO UPDATE SET last_message_at = now(), status = 'open'
            RETURNING id::text
            "#,
        )
        .bind(&consultant.branch_id)
        .bind(caller.client_id.to_string())
        .bind(consultant.case_officer_id.as_deref().unwrap_or(""))
        .fetch_one(&state.db)
        .await
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not start conversation."))?,
    };

    let inserted: PortalMessageItem = sqlx::query_as(
        r#"
        INSERT INTO messages (conversation_id, direction, body, status)
        VALUES ($1::uuid, 'inbound', $2, 'received')
        RETURNING
            id::text AS id,
            direction,
            'You'::text AS sender_name,
            COALESCE(body, '') AS body,
            status,
            to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        "#,
    )
    .bind(&conv_id)
    .bind(trimmed)
    .fetch_one(&state.db)
    .await
    .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Could not send message."))?;

    let _ = sqlx::query("UPDATE conversations SET last_message_at = now(), status = 'open' WHERE id::text = $1")
        .bind(&conv_id)
        .execute(&state.db)
        .await;

    Ok(Json(inserted))
}
