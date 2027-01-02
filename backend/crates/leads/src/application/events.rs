pub use crate::domain::events_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;


use super::leads::{
    after_create, authorize, calendar_day, draft_from_create, insert_lead, invalid,
    reject_duplicates, unexpected, CreateLead, LeadBody, WriteError,
};

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct EventItem {
    id: String,
    name: String,
    venue: String,
    starts_on: String,
    registrations: i64,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Registrant {
    id: String,
    name: String,
    email: String,
}

#[derive(serde::Serialize)]
pub struct EventDetail {
    id: String,
    name: String,
    venue: String,
    starts_on: String,
    registrants: Vec<Registrant>,
}

pub async fn list(state: &ApiState, headers: HeaderMap) -> Result<Vec<EventItem>, Failure> {
    let caller = authorize(state, &headers).await?;
    let rows = crate::infrastructure::events_queries::events_1(&state.db, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "event list failed");
        unexpected()
    })?;
    Ok(rows)
}

pub async fn create(
    state: &ApiState,
    headers: HeaderMap,
    body: NewEvent,
) -> Result<(u16, EventItem), Failure> {
    let caller = authorize(state, &headers).await?;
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
    let row = crate::infrastructure::events_queries::events_2(&state.db, &caller.branch_id, name, place, &date, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "event insert failed");
        unexpected()
    })?;
    Ok((201, row))
}

pub async fn one(state: &ApiState, headers: HeaderMap, id: String) -> Result<EventDetail, Failure> {
    let caller = authorize(state, &headers).await?;
    let Some(row) = load_event(state, &caller.branch_id, &id).await? else {
        return Err(missing_event());
    };
    let registrants = registrants(state, &id).await?;
    Ok(EventDetail {
        id: row.id,
        name: row.name,
        venue: row.venue,
        starts_on: row.starts_on,
        registrants,
    })
}

pub async fn register(
    state: &ApiState,
    peer: std::net::SocketAddr,
    headers: HeaderMap,
    id: String,
    body: RegisterPerson,
) -> Result<(u16, LeadBody), Failure> {
    let caller = authorize(state, &headers).await?;
    let Some(event) = load_event(state, &caller.branch_id, &id).await? else {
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
    reject_duplicates(&state.db, &draft.email, draft.phone.as_deref(), None).await?;
    let ip = platform::client_ip(
        headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok()),
        peer.ip(),
    );
    for attempt in 0..2 {
        match insert_lead(&state.db, &caller, &draft, &ip, Some(&id)).await {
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

pub async fn load_event(
    state: &ApiState,
    branch_id: &str,
    id: &str,
) -> Result<Option<EventItem>, Failure> {
    crate::infrastructure::events_queries::events_3(&state.db, id, branch_id).await
    .map_err(|error| {
        if is_invalid_uuid(&error) {
            return missing_event();
        }
        tracing::error!(%error, "event lookup failed");
        unexpected()
    })
}

pub async fn registrants(state: &ApiState, event_id: &str) -> Result<Vec<Registrant>, Failure> {
    crate::infrastructure::events_queries::events_4(&state.db, event_id).await
    .map_err(|error| {
        tracing::error!(%error, "registrant list failed");
        unexpected()
    })
}

pub fn is_invalid_uuid(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "22P02")
}
