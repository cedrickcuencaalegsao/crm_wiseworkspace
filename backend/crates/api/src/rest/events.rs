use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

use super::leads::{
    after_create, authorize, calendar_day, draft_from_create, insert_lead, invalid,
    reject_duplicates, unexpected, CreateLead, ErrorBody, LeadBody, WriteError,
};

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one))
        .route("/{id}/registrations", post(register))
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct EventItem {
    id: String,
    name: String,
    venue: String,
    starts_on: String,
    registrations: i64,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct Registrant {
    id: String,
    name: String,
    email: String,
}

#[derive(serde::Serialize)]
struct EventDetail {
    id: String,
    name: String,
    venue: String,
    starts_on: String,
    registrants: Vec<Registrant>,
}

#[derive(Deserialize)]
struct NewEvent {
    #[serde(default)]
    name: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    place: String,
}

#[derive(Deserialize)]
struct RegisterPerson {
    #[serde(default)]
    first_name: String,
    #[serde(default)]
    last_name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    interest: String,
    #[serde(default)]
    confirm_duplicate: bool,
    #[serde(default)]
    partner_institution_id: String,
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<EventItem>>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let rows = sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.name,
               COALESCE(e.venue, '') AS venue,
               to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS starts_on,
               (SELECT COUNT(*) FROM lead_event_registrations r WHERE r.event_id = e.id) AS registrations
        FROM events e
        WHERE e.branch_id = $1::uuid
        ORDER BY e.starts_at DESC, e.id DESC
        "#,
    )
    .bind(&caller.branch_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "event list failed");
        unexpected()
    })?;
    Ok(Json(rows))
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<NewEvent>,
) -> Result<(StatusCode, Json<EventItem>), (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let name = body.name.trim();
    if name.is_empty() {
        return Err(invalid("Name the event.".into()));
    }
    if name.len() > 200 {
        return Err(invalid("Name is too long.".into()));
    }
    let Some(date) = calendar_day(&body.date)? else {
        return Err(invalid("Date must be YYYY-MM-DD.".into()));
    };
    let place = body.place.trim();
    if place.len() > 200 {
        return Err(invalid("Place is too long.".into()));
    }
    let row = sqlx::query_as(
        r#"
        INSERT INTO events (branch_id, name, venue, starts_at, created_by)
        VALUES (
          $1::uuid,
          $2,
          NULLIF($3, ''),
          (($4::date + time '09:00') AT TIME ZONE 'Asia/Manila'),
          $5::uuid
        )
        RETURNING id::text AS id,
                  name,
                  COALESCE(venue, '') AS venue,
                  to_char(starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS starts_on,
                  0::bigint AS registrations
        "#,
    )
    .bind(&caller.branch_id)
    .bind(name)
    .bind(place)
    .bind(&date)
    .bind(&caller.staff_id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "event insert failed");
        unexpected()
    })?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<EventDetail>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(row) = load_event(&state, &caller.branch_id, &id).await? else {
        return Err(missing_event());
    };
    let registrants = registrants(&state, &id).await?;
    Ok(Json(EventDetail {
        id: row.id,
        name: row.name,
        venue: row.venue,
        starts_on: row.starts_on,
        registrants,
    }))
}

async fn register(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<RegisterPerson>,
) -> Result<(StatusCode, Json<LeadBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    let Some(event) = load_event(&state, &caller.branch_id, &id).await? else {
        return Err(missing_event());
    };
    let interest = if body.interest.trim().is_empty() {
        event.name
    } else {
        body.interest
    };
    let draft_body = CreateLead {
        first_name: body.first_name,
        last_name: body.last_name,
        email: body.email,
        phone: body.phone,
        source: "Event Registration".to_owned(),
        interest,
        is_fsw: false,
        schedule_on: String::new(),
        starts_at: String::new(),
        confirm_duplicate: body.confirm_duplicate,
        partner_institution_id: body.partner_institution_id,
        ..Default::default()
    };
    let draft = draft_from_create(&state.db, &caller, &draft_body).await?;
    if !draft_body.confirm_duplicate {
        reject_duplicates(
            &state.db,
            &caller.branch_id,
            &draft.email,
            draft.phone.as_deref(),
            None,
        )
        .await?;
    }
    let ip = super::audit::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    for attempt in 0..2 {
        match insert_lead(&state.db, &caller, &draft, &ip, Some(&id)).await {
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

async fn load_event(
    state: &ApiState,
    branch_id: &str,
    id: &str,
) -> Result<Option<EventItem>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.name,
               COALESCE(e.venue, '') AS venue,
               to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS starts_on,
               (SELECT COUNT(*) FROM lead_event_registrations r WHERE r.event_id = e.id) AS registrations
        FROM events e
        WHERE e.id = $1::uuid AND e.branch_id = $2::uuid
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        if is_invalid_uuid(&error) {
            return missing_event();
        }
        tracing::error!(%error, "event lookup failed");
        unexpected()
    })
}

async fn registrants(
    state: &ApiState,
    event_id: &str,
) -> Result<Vec<Registrant>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        r#"
        SELECT l.id::text AS id,
               trim(l.first_name || ' ' || l.last_name) AS name,
               COALESCE(l.email::text, '') AS email
        FROM lead_event_registrations r
        JOIN leads l ON l.id = r.lead_id
        WHERE r.event_id = $1::uuid
        ORDER BY r.registered_at DESC, l.id DESC
        "#,
    )
    .bind(event_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "registrant list failed");
        unexpected()
    })
}

fn missing_event() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Event not found.".into(),
        }),
    )
}

fn is_invalid_uuid(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "22P02")
}
