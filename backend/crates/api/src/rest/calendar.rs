//! Lead blocks on the staff calendar, and the absences that keep an officer
//! out of automatic assignment.

use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list))
        .route("/absences", post(mark_absent).delete(clear_absent))
        .route("/schedule-slots", get(list_slots).put(save_slots))
        .route("/team-schedule-slots", get(team_slots))
}

#[derive(Deserialize)]
struct AbsenceBody {
    #[serde(default)]
    officer: String,
    #[serde(default)]
    date: String,
}

#[derive(Deserialize)]
struct AbsenceQuery {
    officer: String,
    date: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct EventRow {
    id: String,
    title: String,
    date: String,
    start: String,
    end_at: String,
    officer: String,
    officer_name: String,
    stage: String,
    converted: bool,
    lead_id: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct AbsenceRow {
    officer: String,
    date: String,
    name: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct OfficerRow {
    id: String,
    name: String,
}

#[derive(serde::Serialize)]
struct CalendarBody {
    events: Vec<EventRow>,
    absences: Vec<AbsenceRow>,
    officers: Vec<OfficerRow>,
}

#[derive(serde::Serialize)]
struct ErrorBody {
    error: String,
    message: String,
}

struct Caller {
    staff_id: String,
    branch_id: String,
    manages: bool,
}


#[derive(Deserialize)]
struct SlotRange {
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
}

#[derive(Deserialize)]
struct SaveSlotsBody {
    #[serde(default)]
    date: String,
    #[serde(default)]
    starts: Vec<String>,
}

#[derive(serde::Serialize)]
struct SlotChoice {
    start: String,
    end: String,
    /// "before" or "after" lunch.
    period: &'static str,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct OpenSlot {
    date: String,
    start: String,
    booked: bool,
}

#[derive(serde::Serialize)]
struct SlotsBody {
    choices: Vec<SlotChoice>,
    slots: Vec<OpenSlot>,
    today: String,
    daily_target: u32,
    preferred_before_lunch: u32,
    preferred_after_lunch: u32,
}

async fn case_officer(state: &ApiState, headers: &HeaderMap) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state.login.verify_access(&token).map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let is_officer: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM staff_assignments a
          JOIN roles r ON r.id = a.role_id
          WHERE a.staff_id = $1::uuid AND r.code = 'case_officer'
        )
        "#,
    )
    .bind(&staff)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "schedule slot role lookup failed");
        unexpected()
    })?;
    if !is_officer {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorBody {
                error: "forbidden".into(),
                message: "Only a case officer can open schedule slots.".into(),
            }),
        ));
    }
    Ok(staff)
}

fn slot_choices() -> Vec<SlotChoice> {
    use super::leads::{clock_text_pub, SLOT_CHOICES_AFTER_LUNCH, SLOT_CHOICES_BEFORE_LUNCH};
    let mut out = Vec::new();
    for start in SLOT_CHOICES_BEFORE_LUNCH {
        out.push(SlotChoice { start: clock_text_pub(start), end: clock_text_pub(start + 60), period: "before" });
    }
    for start in SLOT_CHOICES_AFTER_LUNCH {
        out.push(SlotChoice { start: clock_text_pub(start), end: clock_text_pub(start + 60), period: "after" });
    }
    out
}

async fn read_slots(
    state: &ApiState,
    staff: &str,
    from: &str,
    to: &str,
) -> Result<SlotsBody, (StatusCode, Json<ErrorBody>)> {
    let slots: Vec<OpenSlot> = sqlx::query_as(
        r#"
        SELECT to_char(s.slot_on, 'YYYY-MM-DD') AS date,
               to_char(s.starts_at, 'HH24:MI') AS start,
               EXISTS (
                 SELECT 1
                 FROM calendar_events e
                 WHERE e.owner_id = s.staff_id
                   AND e.related_type = 'lead'
                   AND (e.starts_at AT TIME ZONE 'Asia/Manila')::date = s.slot_on
                   AND (e.starts_at AT TIME ZONE 'Asia/Manila')::time < s.starts_at + INTERVAL '1 hour'
                   AND s.starts_at < (COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour') AT TIME ZONE 'Asia/Manila')::time
               ) AS booked
        FROM case_officer_schedule_slots s
        WHERE s.staff_id = $1::uuid
          AND s.slot_on BETWEEN $2::date AND $3::date
        ORDER BY s.slot_on, s.starts_at
        "#,
    )
    .bind(staff)
    .bind(from)
    .bind(to)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "schedule slots read failed");
        unexpected()
    })?;
    let today: String = sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "schedule slots today failed");
        unexpected()
    })?;
    Ok(SlotsBody {
        choices: slot_choices(),
        slots,
        today,
        daily_target: 10,
        preferred_before_lunch: 5,
        preferred_after_lunch: 5,
    })
}

async fn list_slots(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(range): Query<SlotRange>,
) -> Result<Json<SlotsBody>, (StatusCode, Json<ErrorBody>)> {
    let staff = case_officer(&state, &headers).await?;
    let today: String = sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(&state.db)
    .await
    .map_err(|_| unexpected())?;
    let from = if range.from.trim().is_empty() { today.clone() } else { calendar_day(&range.from)? };
    let to = if range.to.trim().is_empty() { from.clone() } else { calendar_day(&range.to)? };
    Ok(Json(read_slots(&state, &staff, &from, &to).await?))
}

async fn save_slots(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<SaveSlotsBody>,
) -> Result<Json<SlotsBody>, (StatusCode, Json<ErrorBody>)> {
    let staff = case_officer(&state, &headers).await?;
    let date = calendar_day(&body.date)?;
    let today: String = sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(&state.db)
    .await
    .map_err(|_| unexpected())?;
    if date < today {
        return Err(invalid("Past days cannot be changed.".into()));
    }
    let mut starts: Vec<String> = Vec::new();
    for raw in &body.starts {
        let value = raw.trim();
        let minutes = super::leads::clock_minutes_pub(value);
        if !super::leads::is_slot_choice(minutes) || super::leads::clock_text_pub(minutes) != value {
            return Err(invalid(format!("{value} is not a schedule time that can be opened.")));
        }
        if !starts.iter().any(|s| s == value) {
            starts.push(value.to_owned());
        }
    }
    let mut tx = state.db.begin().await.map_err(|_| unexpected())?;
    // A slot that already holds a lead stays open.
    let booked: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT to_char(s.starts_at, 'HH24:MI')
        FROM case_officer_schedule_slots s
        WHERE s.staff_id = $1::uuid
          AND s.slot_on = $2::date
          AND EXISTS (
            SELECT 1
            FROM calendar_events e
            WHERE e.owner_id = s.staff_id
              AND e.related_type = 'lead'
              AND (e.starts_at AT TIME ZONE 'Asia/Manila')::date = s.slot_on
              AND (e.starts_at AT TIME ZONE 'Asia/Manila')::time < s.starts_at + INTERVAL '1 hour'
              AND s.starts_at < (COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour') AT TIME ZONE 'Asia/Manila')::time
          )
        "#,
    )
    .bind(&staff)
    .bind(&date)
    .fetch_all(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "booked slots read failed");
        unexpected()
    })?;
    if let Some(missing) = booked.iter().find(|slot| !starts.contains(slot)) {
        return Err(invalid(format!("{missing} already has a lead and cannot be closed.")));
    }
    sqlx::query("DELETE FROM case_officer_schedule_slots WHERE staff_id = $1::uuid AND slot_on = $2::date")
        .bind(&staff)
        .bind(&date)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "schedule slots clear failed");
            unexpected()
        })?;
    for start in &starts {
        sqlx::query(
            "INSERT INTO case_officer_schedule_slots (staff_id, slot_on, starts_at) VALUES ($1::uuid, $2::date, $3::time)",
        )
        .bind(&staff)
        .bind(&date)
        .bind(start)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "schedule slot insert failed");
            unexpected()
        })?;
    }
    tx.commit().await.map_err(|_| unexpected())?;
    Ok(Json(read_slots(&state, &staff, &date, &date).await?))
}

// ---------------------------------------------------------------------------
// Sales manager view: every schedule the case officers opened, and the leads
// placed in those slots. Read only; officers still open their own slots.
// ---------------------------------------------------------------------------

#[derive(sqlx::FromRow, serde::Serialize)]
struct TeamOfficer {
    id: String,
    name: String,
    branch: String,
    /// Leads assigned to the officer that are not converted or lost.
    open_leads: i64,
    /// Open leads whose 3-day deadline has passed.
    overdue_leads: i64,
    converted_leads: i64,
    clients: i64,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct TeamSlot {
    staff_id: String,
    date: String,
    start: String,
    booked: bool,
    lead_id: String,
    lead_name: String,
    lead_status: String,
    deadline_flagged: bool,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct TeamAbsence {
    staff_id: String,
    date: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct TeamOverdueLead {
    id: String,
    lead_no: String,
    name: String,
    staff_id: String,
    officer_name: String,
    status: String,
    deadline_at: String,
}

#[derive(serde::Serialize)]
struct TeamSlotsBody {
    choices: Vec<SlotChoice>,
    officers: Vec<TeamOfficer>,
    slots: Vec<TeamSlot>,
    absences: Vec<TeamAbsence>,
    overdue: Vec<TeamOverdueLead>,
    unassigned_leads: i64,
    pending_approvals: i64,
    today: String,
    daily_target: u32,
    preferred_before_lunch: u32,
    preferred_after_lunch: u32,
    all_branches: bool,
}

/// Admin and sales manager only. Returns (staff id, sees every branch).
async fn schedule_manager(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<(String, bool), (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state.login.verify_access(&token).map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let roles: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT r.code
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
        "#,
    )
    .bind(&staff)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule role lookup failed");
        unexpected()
    })?;
    let admin = identity.audience == "admin" || roles.iter().any(|role| role == "admin");
    let manager = roles.iter().any(|role| role == "sales_manager");
    if !admin && !manager {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorBody {
                error: "forbidden".into(),
                message: "Only a sales manager can see every case officer schedule.".into(),
            }),
        ));
    }
    Ok((staff, admin))
}

async fn team_slots(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(range): Query<SlotRange>,
) -> Result<Json<TeamSlotsBody>, (StatusCode, Json<ErrorBody>)> {
    let (staff, all_branches) = schedule_manager(&state, &headers).await?;
    let today: String = sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(&state.db)
    .await
    .map_err(|_| unexpected())?;
    let from = if range.from.trim().is_empty() { today.clone() } else { calendar_day(&range.from)? };
    let to = if range.to.trim().is_empty() { from.clone() } else { calendar_day(&range.to)? };

    // Branches in scope: every branch for an admin, otherwise the branches the
    // sales manager is assigned to.
    let branches: Vec<String> = if all_branches {
        sqlx::query_scalar("SELECT id::text FROM branches")
            .fetch_all(&state.db)
            .await
    } else {
        sqlx::query_scalar(
            "SELECT DISTINCT branch_id::text FROM staff_assignments WHERE staff_id = $1::uuid",
        )
        .bind(&staff)
        .fetch_all(&state.db)
        .await
    }
    .map_err(|error| {
        tracing::error!(%error, "team schedule branch lookup failed");
        unexpected()
    })?;

    let officers: Vec<TeamOfficer> = sqlx::query_as(
        r#"
        SELECT u.id::text AS id,
               COALESCE(NULLIF(trim(concat_ws(' ', u.first_name, u.last_name)), ''), u.email::text) AS name,
               COALESCE(string_agg(DISTINCT b.name, ', '), '') AS branch,
               (SELECT count(*) FROM leads l
                 WHERE l.assigned_to = u.id AND l.status NOT IN ('converted', 'lost')) AS open_leads,
               (SELECT count(*) FROM leads l
                 WHERE l.assigned_to = u.id AND l.status NOT IN ('converted', 'lost')
                   AND l.deadline_at IS NOT NULL AND now() > l.deadline_at) AS overdue_leads,
               (SELECT count(*) FROM leads l
                 WHERE l.assigned_to = u.id AND l.status = 'converted') AS converted_leads,
               (SELECT count(*) FROM clients c WHERE c.case_officer_id = u.id) AS clients
        FROM staff_users u
        JOIN staff_assignments a ON a.staff_id = u.id
        JOIN roles r ON r.id = a.role_id AND r.code = 'case_officer'
        JOIN branches b ON b.id = a.branch_id
        WHERE u.status = 'active'
          AND a.branch_id::text = ANY($1)
        GROUP BY u.id
        ORDER BY name, id
        "#,
    )
    .bind(&branches)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule officers read failed");
        unexpected()
    })?;
    let officer_ids: Vec<String> = officers.iter().map(|officer| officer.id.clone()).collect();

    let slots: Vec<TeamSlot> = sqlx::query_as(
        r#"
        SELECT s.staff_id::text AS staff_id,
               to_char(s.slot_on, 'YYYY-MM-DD') AS date,
               to_char(s.starts_at, 'HH24:MI') AS start,
               (placed.id IS NOT NULL) AS booked,
               COALESCE(placed.id::text, '') AS lead_id,
               COALESCE(placed.name, '') AS lead_name,
               COALESCE(placed.status, '') AS lead_status,
               COALESCE(placed.flagged, FALSE) AS deadline_flagged
        FROM case_officer_schedule_slots s
        LEFT JOIN LATERAL (
          SELECT l.id,
                 trim(concat_ws(' ', l.first_name, l.last_name)) AS name,
                 l.status,
                 (l.deadline_at IS NOT NULL AND now() > l.deadline_at
                   AND l.status NOT IN ('converted', 'lost')) AS flagged
          FROM calendar_events e
          JOIN leads l ON l.id = e.related_id
          WHERE e.owner_id = s.staff_id
            AND e.related_type = 'lead'
            AND (e.starts_at AT TIME ZONE 'Asia/Manila')::date = s.slot_on
            AND (e.starts_at AT TIME ZONE 'Asia/Manila')::time < s.starts_at + INTERVAL '1 hour'
            AND s.starts_at < (COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour') AT TIME ZONE 'Asia/Manila')::time
          ORDER BY e.starts_at, e.id
          LIMIT 1
        ) placed ON TRUE
        WHERE s.staff_id::text = ANY($1)
          AND s.slot_on BETWEEN $2::date AND $3::date
        ORDER BY s.slot_on, s.starts_at
        "#,
    )
    .bind(&officer_ids)
    .bind(&from)
    .bind(&to)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule slots read failed");
        unexpected()
    })?;

    let absences: Vec<TeamAbsence> = sqlx::query_as(
        r#"
        SELECT DISTINCT staff_id::text AS staff_id,
               to_char(absent_on, 'YYYY-MM-DD') AS date
        FROM staff_absences
        WHERE staff_id::text = ANY($1)
          AND absent_on BETWEEN $2::date AND $3::date
        ORDER BY date
        "#,
    )
    .bind(&officer_ids)
    .bind(&from)
    .bind(&to)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule absences read failed");
        unexpected()
    })?;

    let overdue: Vec<TeamOverdueLead> = sqlx::query_as(
        r#"
        SELECT l.id::text AS id,
               l.lead_no,
               trim(concat_ws(' ', l.first_name, l.last_name)) AS name,
               COALESCE(l.assigned_to::text, '') AS staff_id,
               COALESCE(NULLIF(trim(concat_ws(' ', u.first_name, u.last_name)), ''), 'Unassigned') AS officer_name,
               l.status,
               to_char(l.deadline_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS deadline_at
        FROM leads l
        LEFT JOIN staff_users u ON u.id = l.assigned_to
        WHERE l.status NOT IN ('converted', 'lost')
          AND l.deadline_at IS NOT NULL
          AND now() > l.deadline_at
          AND l.branch_id::text = ANY($1)
        ORDER BY l.deadline_at, l.id
        LIMIT 100
        "#,
    )
    .bind(&branches)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule overdue read failed");
        unexpected()
    })?;

    let unassigned_leads: i64 = sqlx::query_scalar(
        r#"
        SELECT count(*) FROM leads
        WHERE assigned_to IS NULL
          AND status NOT IN ('converted', 'lost')
          AND branch_id::text = ANY($1)
        "#,
    )
    .bind(&branches)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule unassigned count failed");
        unexpected()
    })?;

    let pending_approvals: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM proposals WHERE status = 'pending_approval' AND branch_id::text = ANY($1)",
    )
    .bind(&branches)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "team schedule approvals count failed");
        unexpected()
    })?;

    Ok(Json(TeamSlotsBody {
        choices: slot_choices(),
        officers,
        slots,
        absences,
        overdue,
        unassigned_leads,
        pending_approvals,
        today,
        daily_target: 10,
        preferred_before_lunch: 5,
        preferred_after_lunch: 5,
        all_branches,
    }))
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<CalendarBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let events = sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.title,
               to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS date,
               to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'HH24:MI') AS start,
               to_char(
                 COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour')
                   AT TIME ZONE 'Asia/Manila',
                 'HH24:MI'
               ) AS end_at,
               e.owner_id::text AS officer,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS officer_name,
               COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
               (l.status = 'converted') AS converted,
               l.id::text AS lead_id
        FROM calendar_events e
        JOIN leads l ON l.id = e.related_id AND e.related_type = 'lead'
        JOIN staff_users u ON u.id = e.owner_id
        LEFT JOIN stages st ON st.id = l.stage_id
        WHERE l.branch_id = $1::uuid
          AND ($2::bool OR e.owner_id = $3::uuid)
        ORDER BY e.starts_at, e.id
        "#,
    )
    .bind(&caller.branch_id)
    .bind(caller.manages)
    .bind(&caller.staff_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "calendar event read failed");
        unexpected()
    })?;
    let absences = sqlx::query_as(
        r#"
        SELECT DISTINCT a.staff_id::text AS officer,
               to_char(a.absent_on, 'YYYY-MM-DD') AS date,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS name
        FROM staff_absences a
        JOIN staff_users u ON u.id = a.staff_id
        JOIN staff_assignments s ON s.staff_id = a.staff_id AND s.branch_id = $1::uuid
        WHERE $2::bool OR a.staff_id = $3::uuid
        ORDER BY date, name
        "#,
    )
    .bind(&caller.branch_id)
    .bind(caller.manages)
    .bind(&caller.staff_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "calendar absence read failed");
        unexpected()
    })?;
    let officers = if caller.manages {
        sqlx::query_as(
            r#"
            SELECT DISTINCT u.id::text AS id,
                   COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS name
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id AND a.branch_id = $1::uuid
            JOIN roles r ON r.id = a.role_id
            WHERE r.code IN ('case_officer', 'marketing_officer')
            ORDER BY name, id
            "#,
        )
        .bind(&caller.branch_id)
        .fetch_all(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "calendar officer read failed");
            unexpected()
        })?
    } else {
        Vec::new()
    };
    Ok(Json(CalendarBody {
        events,
        absences,
        officers,
    }))
}

async fn mark_absent(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<AbsenceBody>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !caller.manages {
        return Err(forbidden());
    }
    let officer = roster_officer(&state, &caller, &body.officer).await?;
    let date = calendar_day(&body.date)?;
    sqlx::query(
        r#"
        INSERT INTO staff_absences (staff_id, absent_on, created_by)
        VALUES ($1::uuid, $2::date, $3::uuid)
        ON CONFLICT (staff_id, absent_on) DO NOTHING
        "#,
    )
    .bind(&officer)
    .bind(&date)
    .bind(&caller.staff_id)
    .execute(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "absence insert failed");
        unexpected()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn clear_absent(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(query): Query<AbsenceQuery>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !caller.manages {
        return Err(forbidden());
    }
    let officer = roster_officer(&state, &caller, &query.officer).await?;
    let date = calendar_day(&query.date)?;
    sqlx::query("DELETE FROM staff_absences WHERE staff_id = $1::uuid AND absent_on = $2::date")
        .bind(&officer)
        .bind(&date)
        .execute(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "absence delete failed");
            unexpected()
        })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn roster_officer(
    state: &ApiState,
    caller: &Caller,
    raw: &str,
) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let Some(id) = staff_id(raw) else {
        return Err(invalid("Officer must be a staff id.".into()));
    };
    let allowed: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM staff_assignments a
          JOIN roles r ON r.id = a.role_id
          WHERE a.staff_id = $1::uuid
            AND a.branch_id = $2::uuid
            AND r.code IN ('case_officer', 'marketing_officer')
        )
        "#,
    )
    .bind(&id)
    .bind(&caller.branch_id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "absence officer lookup failed");
        unexpected()
    })?;
    if !allowed {
        return Err(invalid(
            "That person is not an officer in this branch.".into(),
        ));
    }
    Ok(id)
}

fn calendar_day(raw: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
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

async fn authorize(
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
    let found: Option<(String, bool)> = sqlx::query_as(
        r#"
        SELECT a.branch_id::text,
               EXISTS (
                 SELECT 1
                 FROM staff_assignments m
                 JOIN roles mr ON mr.id = m.role_id
                 WHERE m.staff_id = a.staff_id
                   AND mr.code IN ('admin', 'sales_manager', 'marketing_manager')
               ) AS manages
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
          AND r.code IN (
            'marketing_manager', 'marketing_officer', 'admin', 'sales_manager', 'case_officer'
          )
        ORDER BY a.is_primary DESC, a.staff_id
        LIMIT 1
        "#,
    )
    .bind(&staff)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "calendar role lookup failed");
        unexpected()
    })?;
    let Some((branch_id, manages)) = found else {
        return Err(forbidden());
    };
    Ok(Caller {
        staff_id: staff,
        branch_id,
        manages,
    })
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

fn invalid(message: String) -> (StatusCode, Json<ErrorBody>) {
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
            message: "You cannot change the calendar.".into(),
        }),
    )
}

fn unexpected() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody {
            error: "unexpected".into(),
            message: "Something went wrong.".into(),
        }),
    )
}
