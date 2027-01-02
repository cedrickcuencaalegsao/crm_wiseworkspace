pub use crate::domain::portal_profile_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

// Client Portal profile, preferences & consultant chat endpoints:
//   * C.8 Profile with engagement, payment, document, proposal & contract history
//   * C.9 Direct chat with consultant (`/api/portal/messages`)
//   * C.13 Language, currency, date format, phone region & timezone preferences (`/api/portal/preferences`)

use serde::Serialize;

use super::{api_err, require_portal_caller, ApiResult};

// ---------------------------------------------------------------------------
// C.8 Profile + Complete History
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PortalProfileBody {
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

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalApplicantBody {
    id: String,
    relationship: String,
    full_name: String,
    date_of_birth: Option<String>,
    nationality: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalEngagementBody {
    id: String,
    kind: String,
    summary: String,
    occurred_at: String,
    staff_name: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProfilePaymentHistory {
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
pub struct ProfileDocumentHistory {
    id: String,
    document_type_name: String,
    file_name: String,
    review_status: String,
    rejection_reason: Option<String>,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProfileProposalHistory {
    id: String,
    proposal_no: String,
    status: String,
    currency: String,
    total_minor: i64,
    created_at: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProfileContractHistory {
    id: String,
    contract_no: String,
    kind: String,
    status: String,
    signed_at: Option<String>,
    created_at: String,
}

#[derive(sqlx::FromRow)]
pub struct ClientProfileRow {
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

pub async fn profile(state: &ApiState, headers: HeaderMap) -> ApiResult<PortalProfileBody> {
    let caller = require_portal_caller(state, &headers)?;

    let client: Option<ClientProfileRow> = crate::infrastructure::portal_profile_queries::profile_1(&state.db, caller.client_id.to_string()).await
    .map_err(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: client query failed");
        api_err(500, "db_error", "Failed to load profile.")
    })?;

    let Some(client) = client else {
        return Err(api_err(404, "not_found", "Client folio not found."));
    };

    let applicants: Vec<PortalApplicantBody> = crate::infrastructure::portal_profile_queries::profile_2(&state.db, caller.client_id.to_string()).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: applicants history query failed");
        Vec::new()
    });

    let engagements: Vec<PortalEngagementBody> = crate::infrastructure::portal_profile_queries::profile_3(&state.db, caller.client_id.to_string()).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: engagements history query failed");
        Vec::new()
    });

    let payments: Vec<ProfilePaymentHistory> = crate::infrastructure::portal_profile_queries::profile_4(&state.db, caller.client_id.to_string()).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: payments history query failed");
        Vec::new()
    });

    let documents: Vec<ProfileDocumentHistory> = crate::infrastructure::portal_profile_queries::profile_5(&state.db, caller.client_id.to_string()).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: documents history query failed");
        Vec::new()
    });

    let proposals: Vec<ProfileProposalHistory> = crate::infrastructure::portal_profile_queries::profile_6(&state.db, caller.client_id.to_string()).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: proposals history query failed");
        Vec::new()
    });

    let contracts: Vec<ProfileContractHistory> = crate::infrastructure::portal_profile_queries::profile_7(&state.db, caller.client_id.to_string()).await
    .unwrap_or_else(|error| {
        tracing::error!(%error, client_id = %caller.client_id, "portal profile: contracts history query failed");
        Vec::new()
    });

    let activity = load_activity(
        state,
        &caller.client_id.to_string(),
        client.lead_id.as_deref(),
    )
    .await;

    let full_name = [
        client.first_name.trim(),
        client.middle_name.as_deref().unwrap_or("").trim(),
        client.last_name.trim(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");

    Ok(PortalProfileBody {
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
    })
}

#[derive(sqlx::FromRow)]
pub struct ActivityStageRow {
    id: String,
    from_stage: String,
    to_stage: String,
    reason: String,
    changed_by: String,
    changed_at: String,
}

#[derive(sqlx::FromRow)]
pub struct ActivityAssignmentRow {
    id: String,
    from_name: String,
    to_name: String,
    reason: String,
    assigned_by: String,
    assigned_at: String,
}

#[derive(sqlx::FromRow)]
pub struct ActivityScheduleRow {
    id: String,
    officer: String,
    starts_at: String,
    ends_at: String,
    location: String,
    status: String,
    notes: String,
}

#[derive(sqlx::FromRow)]
pub struct ActivityEngagementRow {
    id: String,
    kind: String,
    summary: String,
    staff: String,
    occurred_at: String,
}

#[derive(sqlx::FromRow)]
pub struct ActivityEventRow {
    id: String,
    name: String,
    registered_at: String,
    attended: bool,
}

/// Builds the client's Activity & History, matching the staff lead "Activity & History"
/// list (assignments, schedules, engagements, stage changes, events) and adding the
/// client's own stage history after conversion. Internal staff comments on the lead
/// (lead_comments has no client-visibility flag) are deliberately left out.
/// Every query is scoped to the logged-in portal client.
pub async fn load_activity(
    state: &ApiState,
    client_id: &str,
    lead_id: Option<&str>,
) -> Vec<PortalActivityItem> {
    let mut items: Vec<PortalActivityItem> = Vec::new();
    let lead = lead_id.unwrap_or("");

    if !lead.is_empty() {
        let stage_changes: Vec<ActivityStageRow> = crate::infrastructure::portal_profile_queries::profile_8(&state.db, client_id, lead).await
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

        let assignments: Vec<ActivityAssignmentRow> = crate::infrastructure::portal_profile_queries::profile_9(&state.db, client_id, lead).await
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

        let schedules: Vec<ActivityScheduleRow> = crate::infrastructure::portal_profile_queries::profile_10(&state.db, client_id, lead).await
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

        let events: Vec<ActivityEventRow> = crate::infrastructure::portal_profile_queries::profile_11(&state.db, client_id, lead).await
        .unwrap_or_else(|error| {
            tracing::error!(%error, client_id, "portal profile: lead events query failed");
            Vec::new()
        });
        for row in events {
            items.push(PortalActivityItem {
                id: format!("event-{}", row.id),
                kind: "event".to_owned(),
                title: row.name,
                detail: if row.attended {
                    "Attended".to_owned()
                } else {
                    "Registered".to_owned()
                },
                occurred_at: row.registered_at,
            });
        }
    }

    // Engagements: the lead's engagements plus any client engagements logged after
    // conversion. Conversion copies lead engagements into client_engagements, so
    // identical copies (same staff, kind, summary and time) are shown only once.
    let engagements: Vec<ActivityEngagementRow> = crate::infrastructure::portal_profile_queries::profile_12(&state.db, client_id, lead).await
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
    let client_stages: Vec<ActivityStageRow> = crate::infrastructure::portal_profile_queries::profile_13(&state.db, client_id).await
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

pub async fn update_preferences(
    state: &ApiState,
    headers: HeaderMap,
    req: UpdatePreferencesRequest,
) -> ApiResult<PreferencesBody> {
    let caller = require_portal_caller(state, &headers)?;

    let lang = req
        .preferred_language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());
    if let Some(ref l) = lang {
        if !matches!(l.as_str(), "en" | "fil") {
            return Err(api_err(
                400,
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
                400,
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
                400,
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
                400,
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

    crate::infrastructure::portal_profile_queries::profile_14(&state.db, caller.portal_user_id.to_string(), &lang, &currency, &date_format, &phone_region).await
    .map_err(|_| api_err(500, "db_error", "Could not update portal preferences."))?;

    crate::infrastructure::portal_profile_queries::profile_15(&state.db, caller.client_id.to_string(), &lang, &timezone, &phone).await
    .map_err(|_| api_err(500, "db_error", "Could not update client preferences."))?;

    let saved: (
        Option<String>,
        Option<String>,
        String,
        String,
        Option<String>,
        Option<String>,
    ) = crate::infrastructure::portal_profile_queries::profile_16(&state.db, caller.portal_user_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Could not load saved preferences."))?;

    Ok(PreferencesBody {
        preferred_language: saved.0,
        preferred_currency: saved.1,
        date_format: saved.2,
        phone_region: saved.3,
        timezone: saved.4,
        phone: saved.5,
    })
}

// ---------------------------------------------------------------------------
// C.9 Direct Chat with Consultant
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct MessagesThreadBody {
    conversation_id: Option<String>,
    consultant_name: String,
    consultant_role: String,
    /// True while the consultant has the staff live connection open.
    consultant_online: bool,
    messages: Vec<PortalMessageItem>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PortalMessageItem {
    id: String,
    direction: String, // "inbound" = from client, "outbound" = from consultant
    sender_name: String,
    body: String,
    status: String,
    created_at: String,
}

#[derive(sqlx::FromRow)]
pub struct ConsultantRow {
    branch_id: String,
    case_officer_id: Option<String>,
    consultant_name: Option<String>,
}

pub async fn load_consultant_info(
    db: &sqlx::PgPool,
    client_id: &str,
) -> Result<ConsultantRow, Failure> {
    crate::infrastructure::portal_profile_queries::profile_17(db, client_id).await
    .map_err(|_| api_err(500, "db_error", "Failed to load consultant info."))?
    .ok_or_else(|| api_err(404, "not_found", "Client folio not found."))
}

pub async fn list_messages(state: &ApiState, headers: HeaderMap) -> ApiResult<MessagesThreadBody> {
    let caller = require_portal_caller(state, &headers)?;
    let consultant = load_consultant_info(&state.db, &caller.client_id.to_string()).await?;

    let conv_id: Option<String> = crate::infrastructure::portal_profile_queries::profile_18(&state.db, caller.client_id.to_string()).await
    .unwrap_or(None);

    let messages: Vec<PortalMessageItem> = if let Some(ref cid) = conv_id {
        crate::infrastructure::portal_profile_queries::profile_19(&state.db, cid).await
        .unwrap_or_default()
    } else {
        Vec::new()
    };

    Ok(MessagesThreadBody {
        conversation_id: conv_id,
        consultant_name: consultant
            .consultant_name
            .unwrap_or_else(|| "Wise Immigration Support".to_owned()),
        consultant_role: "Assigned Consultant".to_owned(),
        consultant_online: infrastructure::sse::presence::consultant_online(
            &state.redis,
            &state.db,
            &caller.client_id.to_string(),
        )
        .await,
        messages,
    })
}

pub async fn send_message(
    state: &ApiState,
    headers: HeaderMap,
    req: SendMessageRequest,
) -> ApiResult<(PortalMessageItem, bool)> {
    let caller = require_portal_caller(state, &headers)?;
    let trimmed = req.body.trim();
    if trimmed.is_empty() {
        return Err(api_err(400, "empty_message", "Please type a message."));
    }
    if trimmed.len() > 4000 {
        return Err(api_err(
            400,
            "too_long",
            "Message is too long (max 4000 characters).",
        ));
    }

    let consultant = load_consultant_info(&state.db, &caller.client_id.to_string()).await?;

    // Find or create the client's portal conversation
    let existing: Option<String> = crate::infrastructure::portal_profile_queries::profile_20(&state.db, caller.client_id.to_string()).await
    .map_err(|_| api_err(500, "db_error", "Database error."))?;

    let conv_id = match existing {
        Some(id) => id,
        None => crate::infrastructure::portal_profile_queries::profile_21(&state.db, &consultant.branch_id, caller.client_id.to_string(), consultant.case_officer_id.as_deref().unwrap_or("")).await
        .map_err(|_| api_err(500, "db_error", "Could not start conversation."))?,
    };

    let inserted = crate::infrastructure::portal_profile_queries::profile_22(&state.db, &conv_id, trimmed).await
    .map_err(|_| api_err(500, "db_error", "Could not send message."))?;

    let _ = crate::infrastructure::portal_profile_queries::profile_23(&state.db, &conv_id).await;

    Ok((
        PortalMessageItem {
            id: inserted.id,
            direction: inserted.direction,
            sender_name: inserted.sender_name,
            body: inserted.body,
            status: inserted.status,
            created_at: inserted.created_at,
        },
        inserted.created,
    ))
}
