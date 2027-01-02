pub use crate::domain::calendar_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

// Lead blocks on the staff calendar, and the absences that keep an officer
// out of automatic assignment.


#[derive(sqlx::FromRow, serde::Serialize)]
pub struct EventRow {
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
pub struct AbsenceRow {
    officer: String,
    date: String,
    name: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct OfficerRow {
    id: String,
    name: String,
}

#[derive(serde::Serialize)]
pub struct CalendarBody {
    events: Vec<EventRow>,
    absences: Vec<AbsenceRow>,
    officers: Vec<OfficerRow>,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct OpenSlot {
    date: String,
    start: String,
    booked: bool,
}

#[derive(serde::Serialize)]
pub struct SlotsBody {
    choices: Vec<SlotChoice>,
    slots: Vec<OpenSlot>,
    today: String,
    daily_target: u32,
    preferred_before_lunch: u32,
    preferred_after_lunch: u32,
}

pub async fn case_officer(state: &ApiState, headers: &HeaderMap) -> Result<String, Failure> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let is_officer: bool = crate::infrastructure::calendar_queries::calendar_1(&state.db, &staff).await
    .map_err(|error| {
        tracing::error!(%error, "schedule slot role lookup failed");
        unexpected()
    })?;
    if !is_officer {
        return Err(Failure::new(
            403,
            ErrorBody {
                error: "forbidden".into(),
                message: "Only a case officer can open schedule slots.".into(),
            },
        ));
    }
    Ok(staff)
}

pub async fn read_slots(
    state: &ApiState,
    staff: &str,
    from: &str,
    to: &str,
) -> Result<SlotsBody, Failure> {
    let slots: Vec<OpenSlot> = crate::infrastructure::calendar_queries::calendar_2(&state.db, staff, from, to).await
    .map_err(|error| {
        tracing::error!(%error, "schedule slots read failed");
        unexpected()
    })?;
    let today: String = crate::infrastructure::calendar_queries::calendar_3(&state.db).await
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

pub async fn list_slots(
    state: &ApiState,
    headers: HeaderMap,
    range: SlotRange,
) -> Result<SlotsBody, Failure> {
    let staff = case_officer(state, &headers).await?;
    let today: String = crate::infrastructure::calendar_queries::calendar_4(&state.db).await
    .map_err(|_| unexpected())?;
    let from = if range.from.trim().is_empty() {
        today.clone()
    } else {
        calendar_day(&range.from)?
    };
    let to = if range.to.trim().is_empty() {
        from.clone()
    } else {
        calendar_day(&range.to)?
    };
    read_slots(state, &staff, &from, &to).await
}

pub async fn save_slots(
    state: &ApiState,
    headers: HeaderMap,
    body: SaveSlotsBody,
) -> Result<SlotsBody, Failure> {
    let staff = case_officer(state, &headers).await?;
    let date = calendar_day(&body.date)?;
    let today: String = crate::infrastructure::calendar_queries::calendar_5(&state.db).await
    .map_err(|_| unexpected())?;
    if date < today {
        return Err(invalid("Past days cannot be changed.".into()));
    }
    let mut starts: Vec<String> = Vec::new();
    for raw in &body.starts {
        let value = raw.trim();
        let minutes = leads::application::leads::clock_minutes_pub(value);
        if !leads::application::leads::is_slot_choice(minutes)
            || leads::application::leads::clock_text_pub(minutes) != value
        {
            return Err(invalid(format!(
                "{value} is not a schedule time that can be opened."
            )));
        }
        if !starts.iter().any(|s| s == value) {
            starts.push(value.to_owned());
        }
    }
    let mut tx = state.db.begin().await.map_err(|_| unexpected())?;
    // A slot that already holds a lead stays open.
    let booked: Vec<String> = crate::infrastructure::calendar_queries::calendar_6(&mut *tx, &staff, &date).await
    .map_err(|error| {
        tracing::error!(%error, "booked slots read failed");
        unexpected()
    })?;
    if let Some(missing) = booked.iter().find(|slot| !starts.contains(slot)) {
        return Err(invalid(format!(
            "{missing} already has a lead and cannot be closed."
        )));
    }
    crate::infrastructure::calendar_queries::calendar_7(&mut *tx, &staff, &date).await
    .map_err(|error| {
        tracing::error!(%error, "schedule slots clear failed");
        unexpected()
    })?;
    for start in &starts {
        crate::infrastructure::calendar_queries::calendar_8(&mut *tx, &staff, &date, start).await
        .map_err(|error| {
            tracing::error!(%error, "schedule slot insert failed");
            unexpected()
        })?;
    }
    // The saved slots become this officer's daily schedule from this day
    // forward, with no end date. Only this officer's versions change.
    crate::infrastructure::calendar_queries::replace_schedule_version(&mut *tx, &staff, &date).await
    .map_err(|error| {
        tracing::error!(%error, "schedule version clear failed");
        unexpected()
    })?;
    crate::infrastructure::calendar_queries::insert_schedule_version(&mut *tx, &staff, &date).await
    .map_err(|error| {
        tracing::error!(%error, "schedule version insert failed");
        unexpected()
    })?;
    for start in &starts {
        crate::infrastructure::calendar_queries::insert_template_slot(&mut *tx, &staff, &date, start).await
        .map_err(|error| {
            tracing::error!(%error, "schedule template slot insert failed");
            unexpected()
        })?;
        crate::infrastructure::calendar_queries::remember_opened_start(&mut *tx, &staff, start).await
        .map_err(|error| {
            tracing::error!(%error, "schedule opened start insert failed");
            unexpected()
        })?;
    }
    tx.commit().await.map_err(|_| unexpected())?;
    read_slots(state, &staff, &date, &date).await
}

// ---------------------------------------------------------------------------
// Sales manager view: every schedule the case officers opened, and the leads
// placed in those slots. Read only; officers still open their own slots.
// ---------------------------------------------------------------------------

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct TeamOfficer {
    id: String,
    name: String,
    branch: String,
    /// Leads assigned to the officer that are not converted or lost.
    open_leads: i64,
    /// Open leads whose 3-day deadline has passed.
    overdue_leads: i64,
    converted_leads: i64,
    clients: i64,
    /// Lead engagements recorded on leads assigned to the officer.
    engagements: i64,
    /// Follow-up calendar blocks of the officer's leads that are still open.
    follow_ups: i64,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct TeamSlot {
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
pub struct TeamAbsence {
    staff_id: String,
    date: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct TeamOverdueLead {
    id: String,
    lead_no: String,
    name: String,
    staff_id: String,
    officer_name: String,
    status: String,
    deadline_at: String,
}

#[derive(serde::Serialize)]
pub struct TeamSlotsBody {
    choices: Vec<SlotChoice>,
    officers: Vec<TeamOfficer>,
    slots: Vec<TeamSlot>,
    absences: Vec<TeamAbsence>,
    overdue: Vec<TeamOverdueLead>,
    unassigned_leads: i64,
    pending_approvals: i64,
    /// Lead engagements on leads in the manager's branches.
    engagements: i64,
    /// Follow-ups on leads still open in the manager's branches.
    follow_ups: i64,
    today: String,
    daily_target: u32,
    preferred_before_lunch: u32,
    preferred_after_lunch: u32,
    all_branches: bool,
}

/// Admin, sales manager, and marketing manager. Returns (staff id, sees every branch).
pub async fn schedule_manager(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<(String, bool), Failure> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let roles: Vec<String> = crate::infrastructure::calendar_queries::calendar_9(&state.db, &staff).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule role lookup failed");
        unexpected()
    })?;
    let admin = identity.audience == "admin" || roles.iter().any(|role| role == "admin");
    let manager = roles
        .iter()
        .any(|role| role == "sales_manager" || role == "marketing_manager");
    if !admin && !manager {
        return Err(Failure::new(
            403,
            ErrorBody {
                error: "forbidden".into(),
                message: "Only a sales or marketing manager can see every case officer schedule.".into(),
            },
        ));
    }
    Ok((staff, admin))
}

pub async fn team_slots(
    state: &ApiState,
    headers: HeaderMap,
    range: SlotRange,
) -> Result<TeamSlotsBody, Failure> {
    let (staff, all_branches) = schedule_manager(state, &headers).await?;
    let today: String = crate::infrastructure::calendar_queries::calendar_10(&state.db).await
    .map_err(|_| unexpected())?;
    let from = if range.from.trim().is_empty() {
        today.clone()
    } else {
        calendar_day(&range.from)?
    };
    let to = if range.to.trim().is_empty() {
        from.clone()
    } else {
        calendar_day(&range.to)?
    };

    // Branches in scope: every branch for an admin, otherwise the branches the
    // sales manager is assigned to.
    let branches: Vec<String> = if all_branches {
        crate::infrastructure::calendar_queries::calendar_11(&state.db).await
    } else {
        crate::infrastructure::calendar_queries::calendar_12(&state.db, &staff).await
    }
    .map_err(|error| {
        tracing::error!(%error, "team schedule branch lookup failed");
        unexpected()
    })?;

    let officers: Vec<TeamOfficer> = crate::infrastructure::calendar_queries::calendar_13(&state.db, &branches).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule officers read failed");
        unexpected()
    })?;
    let officer_ids: Vec<String> = officers.iter().map(|officer| officer.id.clone()).collect();

    let slots: Vec<TeamSlot> = crate::infrastructure::calendar_queries::calendar_14(&state.db, &officer_ids, &from, &to).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule slots read failed");
        unexpected()
    })?;

    let absences: Vec<TeamAbsence> = crate::infrastructure::calendar_queries::calendar_15(&state.db, &officer_ids, &from, &to).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule absences read failed");
        unexpected()
    })?;

    let overdue: Vec<TeamOverdueLead> = crate::infrastructure::calendar_queries::calendar_16(&state.db, &branches).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule overdue read failed");
        unexpected()
    })?;

    let unassigned_leads: i64 = crate::infrastructure::calendar_queries::calendar_17(&state.db, &branches).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule unassigned count failed");
        unexpected()
    })?;

    let pending_approvals: i64 = crate::infrastructure::calendar_queries::calendar_18(&state.db, &branches).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule approvals count failed");
        unexpected()
    })?;

    let engagements: i64 = crate::infrastructure::calendar_queries::team_engagements(&state.db, &branches).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule engagements count failed");
        unexpected()
    })?;

    let follow_ups: i64 = crate::infrastructure::calendar_queries::team_follow_ups(&state.db, &branches).await
    .map_err(|error| {
        tracing::error!(%error, "team schedule follow-ups count failed");
        unexpected()
    })?;

    Ok(TeamSlotsBody {
        choices: slot_choices(),
        officers,
        slots,
        absences,
        overdue,
        unassigned_leads,
        pending_approvals,
        engagements,
        follow_ups,
        today,
        daily_target: 10,
        preferred_before_lunch: 5,
        preferred_after_lunch: 5,
        all_branches,
    })
}

pub async fn list(state: &ApiState, headers: HeaderMap) -> Result<CalendarBody, Failure> {
    let caller = authorize(state, &headers).await?;
    let events = crate::infrastructure::calendar_queries::calendar_19(&state.db, &caller.branch_id, caller.manages, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "calendar event read failed");
        unexpected()
    })?;
    let absences = crate::infrastructure::calendar_queries::calendar_20(&state.db, &caller.branch_id, caller.manages, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "calendar absence read failed");
        unexpected()
    })?;
    let officers = if caller.manages {
        crate::infrastructure::calendar_queries::calendar_21(&state.db, &caller.branch_id).await
        .map_err(|error| {
            tracing::error!(%error, "calendar officer read failed");
            unexpected()
        })?
    } else {
        Vec::new()
    };
    Ok(CalendarBody {
        events,
        absences,
        officers,
    })
}

pub async fn mark_absent(
    state: &ApiState,
    headers: HeaderMap,
    body: AbsenceBody,
) -> Result<u16, Failure> {
    let caller = authorize(state, &headers).await?;
    if !caller.manages {
        return Err(forbidden());
    }
    let officer = roster_officer(state, &caller, &body.officer).await?;
    let date = calendar_day(&body.date)?;
    crate::infrastructure::calendar_queries::calendar_22(&state.db, &officer, &date, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "absence insert failed");
        unexpected()
    })?;
    Ok(204)
}

pub async fn clear_absent(
    state: &ApiState,
    headers: HeaderMap,
    query: AbsenceQuery,
) -> Result<u16, Failure> {
    let caller = authorize(state, &headers).await?;
    if !caller.manages {
        return Err(forbidden());
    }
    let officer = roster_officer(state, &caller, &query.officer).await?;
    let date = calendar_day(&query.date)?;
    crate::infrastructure::calendar_queries::calendar_23(&state.db, &officer, &date).await
        .map_err(|error| {
            tracing::error!(%error, "absence delete failed");
            unexpected()
        })?;
    Ok(204)
}

pub async fn roster_officer(
    state: &ApiState,
    caller: &Caller,
    raw: &str,
) -> Result<String, Failure> {
    let Some(id) = staff_id(raw) else {
        return Err(invalid("Officer must be a staff id.".into()));
    };
    let allowed: bool = crate::infrastructure::calendar_queries::calendar_24(&state.db, &id, &caller.branch_id).await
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

pub async fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<Caller, Failure> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff = identity.staff_id.to_string();
    let found: Option<(String, bool)> = crate::infrastructure::calendar_queries::calendar_25(&state.db, &staff).await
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
