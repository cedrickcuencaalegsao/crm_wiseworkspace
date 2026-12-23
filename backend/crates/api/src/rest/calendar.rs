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
