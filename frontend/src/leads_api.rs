//! Lead reads from `leadBoard`, and lead writes through `/api/leads`.

use dioxus::prelude::*;
use serde::Deserialize;

/// Bumped after a lead is created, moved, or deleted so the shell refetches the count.
#[derive(Clone, Copy)]
pub struct NewLeadRefresh {
    tick: Signal<u32>,
}

impl NewLeadRefresh {
    pub fn bump(self) {
        let mut tick = self.tick;
        tick.with_mut(|tick| *tick = tick.saturating_add(1));
    }

    /// Current refresh generation. Reading it subscribes the caller.
    pub fn generation(self) -> u32 {
        (self.tick)()
    }
}

pub fn provide_new_lead_refresh(tick: Signal<u32>) {
    use_context_provider(|| NewLeadRefresh { tick });
}

pub fn use_new_lead_refresh() -> NewLeadRefresh {
    use_context()
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoardLead {
    pub id: String,
    pub lead_no: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub source: String,
    pub stage: String,
    pub is_fsw: bool,
    pub score: i32,
    #[serde(default)]
    pub assigned_to: String,
    #[serde(default)]
    pub assignee_name: String,
    #[serde(default)]
    pub created_by_name: String,
    pub created_on: String,
    #[serde(default, rename = "deadlineAt")]
    pub deadline_at: String,
    #[serde(default, rename = "deadlineFlagged")]
    pub deadline_flagged: bool,
}

impl BoardLead {
    pub fn name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StageTotal {
    pub stage: String,
    pub total: i32,
    pub average_score: i32,
    pub unassigned: i32,
}

/// Newest leads per stage for the kanban, plus the real totals of each stage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KanbanPage {
    pub leads: Vec<BoardLead>,
    pub totals: Vec<StageTotal>,
}

/// Filters for the kanban request. Empty strings mean no filter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KanbanFilter {
    pub search: String,
    pub officer: String,
    pub chip: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[allow(dead_code)]
pub struct LeadRecord {
    pub id: String,
    pub lead_no: String,
    pub first_name: String,
    #[serde(default)]
    pub middle_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    #[serde(default)]
    pub nationality: String,
    #[serde(default)]
    pub residence: String,
    #[serde(default)]
    pub preferred_language: String,
    #[serde(default)]
    pub timezone: String,
    pub source: String,
    #[serde(default)]
    pub interest: String,
    pub stage: String,
    #[serde(default)]
    pub status: String,
    pub is_fsw: bool,
    pub score: i32,
    #[serde(default)]
    pub assigned_to: Option<String>,
    #[serde(default)]
    pub assignee_name: String,
    #[serde(default)]
    pub created_by_name: String,
    #[serde(default)]
    pub client_no: String,
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub comments: Vec<LeadComment>,
    #[serde(default)]
    pub assignments: Vec<LeadAssignment>,
    #[serde(default)]
    pub schedules: Vec<LeadSchedule>,
    #[serde(default)]
    pub events: Vec<LeadEvent>,
    #[serde(default)]
    pub engagements: Vec<LeadEngagement>,
    #[serde(default)]
    pub stage_changes: Vec<LeadStageChange>,
    /// Present on create. Names the officer, or says nobody was available.
    #[serde(default)]
    pub assignment_note: String,
    #[serde(default)]
    pub partner_name: String,
    #[serde(default)]
    pub partner_kind: String,
    #[serde(default)]
    pub deadline_at: String,
    #[serde(default)]
    pub deadline_flagged: bool,
    #[serde(default)]
    pub partner_institution_id: String,
    #[serde(default)]
    pub nationality_country_id: String,
    #[serde(default)]
    pub residence_country_id: String,
    #[serde(default)]
    pub home_address: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PartnerOption {
    pub id: String,
    #[allow(dead_code)]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub country_id: String,
}

pub async fn fetch_partners(
    token: &str,
    kind: &str,
    query: &str,
) -> Result<Vec<PartnerOption>, ApiFailure> {
    read_json(
        reqwest::Method::GET,
        token,
        &format!(
            "/api/partners?kind={}&q={}",
            urlencoding_piece(kind),
            urlencoding_piece(query)
        ),
        None,
    )
    .await
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CountryOption {
    pub id: String,
    #[allow(dead_code)]
    pub iso2: String,
    pub name: String,
    #[serde(default)]
    pub dial_code: String,
    #[serde(default)]
    pub is_destination: bool,
    /// Destination country with at least one active school.
    #[serde(default)]
    pub student_available: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct UniqueCheck {
    #[serde(default)]
    pub email_taken: bool,
    #[serde(default)]
    pub phone_taken: bool,
}

/// Checks whether an email or phone number already belongs to a lead in the database.
pub async fn check_lead_unique(
    token: &str,
    email: &str,
    phone: &str,
    exclude_id: Option<&str>,
) -> Result<UniqueCheck, ApiFailure> {
    let mut path = format!(
        "/api/leads/check-unique?email={}&phone={}",
        urlencoding_piece(email.trim()),
        urlencoding_piece(phone.trim()),
    );
    if let Some(id) = exclude_id.map(str::trim).filter(|id| !id.is_empty()) {
        path.push_str("&exclude_id=");
        path.push_str(&urlencoding_piece(id));
    }
    read_json(reqwest::Method::GET, token, &path, None).await
}

/// Active countries from the masterlist (`GET /api/countries`), with dial codes.
pub async fn fetch_countries(token: &str) -> Result<Vec<CountryOption>, ApiFailure> {
    read_json(reqwest::Method::GET, token, "/api/countries", None).await
}

fn urlencoding_piece(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadComment {
    pub author: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadAssignment {
    pub from_name: String,
    pub to_name: String,
    pub reason: String,
    pub assigned_by: String,
    pub assigned_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadSchedule {
    pub officer: String,
    pub starts_at: String,
    pub ends_at: String,
    pub location: String,
    pub status: String,
    pub notes: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadEngagement {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub staff: String,
    pub occurred_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadStageChange {
    pub id: String,
    #[serde(default)]
    pub from_stage: String,
    #[serde(default)]
    pub to_stage: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub changed_by: String,
    pub changed_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ClientRecord {
    #[allow(dead_code)]
    pub id: String,
    pub client_no: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub stage: String,
    pub case_officer: String,
}

impl ClientRecord {
    pub fn name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ConvertedLead {
    pub id: String,
    pub client_no: String,
    /// Set on the conversion response: "queued", "skipped_no_email", or none.
    #[serde(default)]
    pub welcome_email_status: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadEvent {
    pub name: String,
    pub registered_at: String,
    pub attended: bool,
}

impl LeadRecord {
    pub fn name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }

    pub fn full_name(&self) -> String {
        let middle = self.middle_name.trim();
        if middle.is_empty() {
            self.name()
        } else {
            format!("{} {middle} {}", self.first_name, self.last_name)
        }
    }
}

pub struct ApiFailure {
    pub status: u16,
    pub message: String,
}


const BOARD_QUERY: &str = "query { leadBoard { id leadNo firstName lastName email phone source stage isFsw score assignedTo assigneeName createdByName createdOn } }";
/// Newest leads of each stage shown on the kanban.
pub const KANBAN_PER_STAGE: i32 = 50;
const KANBAN_QUERY: &str = "query($perStage: Int, $search: String, $officer: String, $chip: String) { leadBoard(perStage: $perStage, search: $search, officer: $officer, chip: $chip) { id leadNo firstName lastName email phone source stage isFsw score assignedTo assigneeName createdByName createdOn } leadBoardTotals(search: $search, officer: $officer, chip: $chip) { stage total averageScore unassigned } }";
const COUNT_QUERY: &str = "query { newLeadCount }";
const OFFICER_QUERY: &str = "query($role: String!) { leadOfficers(role: $role) { id name } }";

/// Shown when a stage change would mark a lead converted without opening a folio.
pub const CONVERT_ON_LEAD: &str = "Open the lead and convert it to a client folio.";

#[derive(Clone, Debug, Deserialize)]
struct LeadOfficer {
    id: String,
    name: String,
}

/// Unassigned first, then officers from the branch list.
pub fn officer_choices(people: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut options = vec![("".to_owned(), "Unassigned".to_owned())];
    for person in people {
        if person.0.is_empty() || options.iter().any(|(id, _)| id == &person.0) {
            continue;
        }
        options.push(person);
    }
    options
}

/// Keeps the saved assignee selectable when they are outside this department's list.
pub fn with_current_assignee(
    mut people: Vec<(String, String)>,
    id: &str,
    name: &str,
) -> Vec<(String, String)> {
    if id.is_empty() || people.iter().any(|(existing, _)| existing == id) {
        return people;
    }
    let label = if name.trim().is_empty() {
        id.to_owned()
    } else {
        name.to_owned()
    };
    people.push((id.to_owned(), label));
    people
}

pub async fn fetch_officers(token: &str, role: &str) -> Result<Vec<(String, String)>, String> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/graphql"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "query": OFFICER_QUERY,
            "variables": { "role": role },
        }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| "Officers could not be read.".to_owned())?;
    if let Some(message) = body
        .get("errors")
        .and_then(|errors| errors.as_array())
        .and_then(|errors| errors.first())
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
    {
        return Err(message.to_owned());
    }
    let rows = body
        .get("data")
        .and_then(|data| data.get("leadOfficers"))
        .cloned()
        .ok_or_else(|| "Officers could not be read.".to_owned())?;
    let rows: Vec<LeadOfficer> =
        serde_json::from_value(rows).map_err(|_| "Officers could not be read.".to_owned())?;
    Ok(rows.into_iter().map(|row| (row.id, row.name)).collect())
}


/// True when `value` is a staff UUID the lead API will accept.
pub fn is_staff_id(value: &str) -> bool {
    let mut groups = value.trim().split('-');
    for width in [8, 4, 4, 4, 12] {
        let Some(group) = groups.next() else {
            return false;
        };
        if group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return false;
        }
    }
    groups.next().is_none()
}

pub async fn fetch_board(token: &str) -> Result<Vec<BoardLead>, String> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/graphql"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "query": BOARD_QUERY }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| "The lead board could not be read.".to_owned())?;
    if let Some(message) = body
        .get("errors")
        .and_then(|errors| errors.as_array())
        .and_then(|errors| errors.first())
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
    {
        return Err(message.to_owned());
    }
    let rows = body
        .get("data")
        .and_then(|data| data.get("leadBoard"))
        .cloned()
        .ok_or_else(|| "The lead board could not be read.".to_owned())?;
    serde_json::from_value(rows).map_err(|_| "The lead board could not be read.".to_owned())
}

pub async fn fetch_kanban(token: &str, filter: &KanbanFilter) -> Result<KanbanPage, String> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/graphql"))
        .bearer_auth(token)
        .json(&serde_json::json!({
            "query": KANBAN_QUERY,
            "variables": {
                "perStage": KANBAN_PER_STAGE,
                "search": filter.search,
                "officer": filter.officer,
                "chip": filter.chip,
            },
        }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| "The lead board could not be read.".to_owned())?;
    if let Some(message) = body
        .get("errors")
        .and_then(|errors| errors.as_array())
        .and_then(|errors| errors.first())
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
    {
        return Err(message.to_owned());
    }
    let data = body
        .get("data")
        .ok_or_else(|| "The lead board could not be read.".to_owned())?;
    let leads: Vec<BoardLead> = serde_json::from_value(
        data.get("leadBoard")
            .cloned()
            .ok_or_else(|| "The lead board could not be read.".to_owned())?,
    )
    .map_err(|_| "The lead board could not be read.".to_owned())?;
    let totals: Vec<StageTotal> = serde_json::from_value(
        data.get("leadBoardTotals")
            .cloned()
            .ok_or_else(|| "The lead board could not be read.".to_owned())?,
    )
    .map_err(|_| "The lead board could not be read.".to_owned())?;
    Ok(KanbanPage { leads, totals })
}

pub async fn fetch_new_lead_count(token: &str) -> Result<u32, String> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/graphql"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "query": COUNT_QUERY }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| "The new-lead count could not be read.".to_owned())?;
    if let Some(message) = body
        .get("errors")
        .and_then(|errors| errors.as_array())
        .and_then(|errors| errors.first())
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
    {
        return Err(message.to_owned());
    }
    let count = body
        .get("data")
        .and_then(|data| data.get("newLeadCount"))
        .and_then(|count| count.as_i64())
        .ok_or_else(|| "The new-lead count could not be read.".to_owned())?;
    Ok(u32::try_from(count).unwrap_or(0))
}

pub async fn create_lead(token: &str, body: serde_json::Value) -> Result<LeadRecord, ApiFailure> {
    send(reqwest::Method::POST, token, "/api/leads", Some(body)).await
}

#[derive(Clone, Debug, Deserialize)]
pub struct MarketingEventRow {
    pub id: String,
    pub name: String,
    pub venue: String,
    pub starts_on: String,
    pub registrations: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EventRegistrant {
    pub id: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MarketingEventDetail {
    #[allow(dead_code)]
    pub id: String,
    pub name: String,
    pub venue: String,
    pub starts_on: String,
    pub registrants: Vec<EventRegistrant>,
}

pub async fn fetch_marketing_events(token: &str) -> Result<Vec<MarketingEventRow>, ApiFailure> {
    read_json(reqwest::Method::GET, token, "/api/marketing-events", None).await
}

pub async fn create_marketing_event(
    token: &str,
    body: serde_json::Value,
) -> Result<MarketingEventRow, ApiFailure> {
    read_json(
        reqwest::Method::POST,
        token,
        "/api/marketing-events",
        Some(body),
    )
    .await
}

pub async fn fetch_marketing_event(
    token: &str,
    id: &str,
) -> Result<MarketingEventDetail, ApiFailure> {
    read_json(
        reqwest::Method::GET,
        token,
        &format!("/api/marketing-events/{id}"),
        None,
    )
    .await
}

pub async fn register_for_event(
    token: &str,
    id: &str,
    body: serde_json::Value,
) -> Result<LeadRecord, ApiFailure> {
    read_json(
        reqwest::Method::POST,
        token,
        &format!("/api/marketing-events/{id}/registrations"),
        Some(body),
    )
    .await
}

pub async fn get_lead(token: &str, id: &str) -> Result<LeadRecord, ApiFailure> {
    send(
        reqwest::Method::GET,
        token,
        &format!("/api/leads/{id}"),
        None,
    )
    .await
}

pub async fn patch_lead(
    token: &str,
    id: &str,
    body: serde_json::Value,
) -> Result<LeadRecord, ApiFailure> {
    send(
        reqwest::Method::PATCH,
        token,
        &format!("/api/leads/{id}"),
        Some(body),
    )
    .await
}

pub async fn comment_lead(token: &str, id: &str, body: &str) -> Result<LeadRecord, ApiFailure> {
    send(
        reqwest::Method::POST,
        token,
        &format!("/api/leads/{id}/comments"),
        Some(serde_json::json!({ "body": body })),
    )
    .await
}

pub async fn reassign_lead(
    token: &str,
    id: &str,
    to_staff_id: &str,
    reason: &str,
) -> Result<LeadRecord, ApiFailure> {
    send(
        reqwest::Method::POST,
        token,
        &format!("/api/leads/{id}/assignments"),
        Some(serde_json::json!({ "to_staff_id": to_staff_id, "reason": reason })),
    )
    .await
}

pub async fn schedule_lead(token: &str, id: &str, slot: &str) -> Result<LeadRecord, ApiFailure> {
    send(
        reqwest::Method::POST,
        token,
        &format!("/api/leads/{id}/schedules"),
        Some(serde_json::json!({ "slot": slot })),
    )
    .await
}

pub async fn engage_lead(
    token: &str,
    id: &str,
    kind: &str,
    summary: &str,
) -> Result<LeadRecord, ApiFailure> {
    send(
        reqwest::Method::POST,
        token,
        &format!("/api/leads/{id}/engagements"),
        Some(serde_json::json!({ "kind": kind, "summary": summary })),
    )
    .await
}

pub async fn convert_lead(token: &str, id: &str) -> Result<ConvertedLead, ApiFailure> {
    let response = reqwest::Client::new()
        .post(crate::api_url(&format!("/api/leads/{id}/convert")))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| unreachable_failure())?;
    if !response.status().is_success() {
        return Err(failure_from(response).await);
    }
    response.json().await.map_err(|_| ApiFailure {
        status: 500,
        message: "The client folio could not be read.".to_owned(),
    })
}

pub async fn get_client(token: &str, id: &str) -> Result<ClientRecord, ApiFailure> {
    let response = reqwest::Client::new()
        .get(crate::api_url(&format!("/api/clients/{id}")))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| unreachable_failure())?;
    if !response.status().is_success() {
        return Err(failure_from(response).await);
    }
    response.json().await.map_err(|_| ApiFailure {
        status: 500,
        message: "The client folio could not be read.".to_owned(),
    })
}

pub async fn delete_lead(token: &str, id: &str) -> Result<(), ApiFailure> {
    let response = reqwest::Client::new()
        .delete(crate::api_url(&format!("/api/leads/{id}")))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| unreachable_failure())?;
    if response.status().is_success() {
        return Ok(());
    }
    Err(failure_from(response).await)
}

async fn read_json<T: serde::de::DeserializeOwned>(
    method: reqwest::Method,
    token: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<T, ApiFailure> {
    let request = reqwest::Client::new()
        .request(method, crate::api_url(path))
        .bearer_auth(token);
    let request = if let Some(body) = body {
        request.json(&body)
    } else {
        request
    };
    let response = request.send().await.map_err(|_| unreachable_failure())?;
    if !response.status().is_success() {
        return Err(failure_from(response).await);
    }
    response.json().await.map_err(|_| ApiFailure {
        status: 500,
        message: "The response could not be read.".to_owned(),
    })
}

async fn send(
    method: reqwest::Method,
    token: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<LeadRecord, ApiFailure> {
    let request = reqwest::Client::new()
        .request(method, crate::api_url(path))
        .bearer_auth(token);
    let request = if let Some(body) = body {
        request.json(&body)
    } else {
        request
    };
    let response = request.send().await.map_err(|_| unreachable_failure())?;
    if !response.status().is_success() {
        return Err(failure_from(response).await);
    }
    response.json().await.map_err(|_| ApiFailure {
        status: 500,
        message: "The lead could not be read.".to_owned(),
    })
}

async fn failure_from(response: reqwest::Response) -> ApiFailure {
    let status = response.status().as_u16();
    let message = response
        .json::<ErrorBody>()
        .await
        .map(|body| body.message)
        .unwrap_or_else(|_| fallback(status));
    ApiFailure { status, message }
}

fn unreachable_failure() -> ApiFailure {
    ApiFailure {
        status: 0,
        message: "Can't reach the server. Please try again.".to_owned(),
    }
}

/// Today's date in Asia/Manila, `YYYY-MM-DD`.
pub fn manila_today() -> String {
    let millis = js_sys::Date::now() + 8.0 * 3_600_000.0;
    let init = wasm_bindgen::JsValue::from_f64(millis);
    let date = js_sys::Date::new(&init);
    format!(
        "{:04}-{:02}-{:02}",
        date.get_utc_full_year(),
        date.get_utc_month() + 1,
        date.get_utc_date()
    )
}

/// Calendar tone that matches the lead board accent for this stage.
pub fn stage_tone(stage: &str) -> &'static str {
    match stage.to_ascii_lowercase().as_str() {
        "contacted" => "purple",
        "qualified" | "under internal review" => "orange",
        "converted" => "teal",
        "lost" => "red",
        _ => "blue",
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CalendarLead {
    pub id: String,
    pub title: String,
    pub date: String,
    pub start: String,
    pub end_at: String,
    pub officer: String,
    #[serde(default)]
    pub officer_name: String,
    pub stage: String,
    #[serde(default)]
    pub converted: bool,
    pub lead_id: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CalendarAbsence {
    pub officer: String,
    pub date: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CalendarOfficer {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CalendarPayload {
    #[serde(default)]
    pub events: Vec<CalendarLead>,
    #[serde(default)]
    pub absences: Vec<CalendarAbsence>,
    #[serde(default)]
    pub officers: Vec<CalendarOfficer>,
}

pub async fn fetch_calendar(token: &str) -> Result<CalendarPayload, String> {
    let response = reqwest::Client::new()
        .get(crate::api_url("/api/calendar"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    if !response.status().is_success() {
        return Err("The calendar could not be read.".to_owned());
    }
    response
        .json()
        .await
        .map_err(|_| "The calendar could not be read.".to_owned())
}

pub async fn mark_absent(token: &str, officer: &str, date: &str) -> Result<(), String> {
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/calendar/absences"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "officer": officer, "date": date }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().is_success() {
        Ok(())
    } else if response.status().as_u16() == 401 {
        Err("Sign in to continue.".to_owned())
    } else {
        Err("The absence could not be saved.".to_owned())
    }
}

pub async fn clear_absent(token: &str, officer: &str, date: &str) -> Result<(), String> {
    let response = reqwest::Client::new()
        .delete(crate::api_url(&format!(
            "/api/calendar/absences?officer={officer}&date={date}"
        )))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().is_success() {
        Ok(())
    } else if response.status().as_u16() == 401 {
        Err("Sign in to continue.".to_owned())
    } else {
        Err("The absence could not be cleared.".to_owned())
    }
}


#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct SlotChoice {
    pub start: String,
    pub end: String,
    pub period: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct OpenSlot {
    pub date: String,
    pub start: String,
    #[serde(default)]
    pub booked: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ScheduleSlots {
    #[serde(default)]
    pub choices: Vec<SlotChoice>,
    #[serde(default)]
    pub slots: Vec<OpenSlot>,
    #[serde(default)]
    pub today: String,
    #[serde(default)]
    pub daily_target: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct TeamOfficer {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub open_leads: i64,
    #[serde(default)]
    pub overdue_leads: i64,
    #[serde(default)]
    pub converted_leads: i64,
    #[serde(default)]
    pub clients: i64,
    #[serde(default)]
    pub engagements: i64,
    #[serde(default)]
    pub follow_ups: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct TeamSlot {
    pub staff_id: String,
    pub date: String,
    pub start: String,
    #[serde(default)]
    pub booked: bool,
    #[serde(default)]
    pub lead_id: String,
    #[serde(default)]
    pub lead_name: String,
    #[serde(default)]
    pub lead_status: String,
    #[serde(default)]
    pub deadline_flagged: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct TeamAbsence {
    pub staff_id: String,
    pub date: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct TeamOverdueLead {
    pub id: String,
    #[serde(default)]
    pub lead_no: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub staff_id: String,
    #[serde(default)]
    pub officer_name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub deadline_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct TeamSchedule {
    #[serde(default)]
    pub choices: Vec<SlotChoice>,
    #[serde(default)]
    pub officers: Vec<TeamOfficer>,
    #[serde(default)]
    pub slots: Vec<TeamSlot>,
    #[serde(default)]
    pub absences: Vec<TeamAbsence>,
    #[serde(default)]
    pub overdue: Vec<TeamOverdueLead>,
    #[serde(default)]
    pub unassigned_leads: i64,
    #[serde(default)]
    pub pending_approvals: i64,
    #[serde(default)]
    pub engagements: i64,
    #[serde(default)]
    pub follow_ups: i64,
    #[serde(default)]
    pub today: String,
    #[serde(default)]
    pub daily_target: u32,
    #[serde(default)]
    pub all_branches: bool,
}

/// Sales manager: every case officer's opened slots and the leads placed in them.
pub async fn fetch_team_schedule(token: &str, from: &str, to: &str) -> Result<TeamSchedule, String> {
    let response = reqwest::Client::new()
        .get(crate::api_url(&format!("/api/calendar/team-schedule-slots?from={from}&to={to}")))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    if !response.status().is_success() {
        let message = response
            .json::<ErrorBody>()
            .await
            .ok()
            .map(|body| body.message)
            .filter(|message| !message.is_empty())
            .unwrap_or_else(|| "The team schedules could not be read.".to_owned());
        return Err(message);
    }
    response
        .json()
        .await
        .map_err(|_| "The team schedules could not be read.".to_owned())
}

async fn slots_response(response: reqwest::Response) -> Result<ScheduleSlots, String> {
    if response.status().as_u16() == 401 {
        return Err("Sign in to continue.".to_owned());
    }
    if !response.status().is_success() {
        let message = response
            .json::<ErrorBody>()
            .await
            .ok()
            .map(|body| body.message)
            .filter(|message| !message.is_empty())
            .unwrap_or_else(|| "The schedule could not be saved.".to_owned());
        return Err(message);
    }
    response
        .json()
        .await
        .map_err(|_| "The schedule could not be read.".to_owned())
}

pub async fn fetch_schedule_slots(token: &str, from: &str, to: &str) -> Result<ScheduleSlots, String> {
    let response = reqwest::Client::new()
        .get(crate::api_url(&format!("/api/calendar/schedule-slots?from={from}&to={to}")))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    slots_response(response).await
}

pub async fn save_schedule_slots(token: &str, date: &str, starts: &[String]) -> Result<ScheduleSlots, String> {
    let response = reqwest::Client::new()
        .put(crate::api_url("/api/calendar/schedule-slots"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "date": date, "starts": starts }))
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    slots_response(response).await
}

fn fallback(status: u16) -> String {
    match status {
        401 => "Sign in to continue.".to_owned(),
        403 => "You cannot change leads.".to_owned(),
        404 => "Lead not found.".to_owned(),
        409 => "This email address or phone number is already used by another lead.".to_owned(),
        _ => "Something went wrong.".to_owned(),
    }
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    message: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeadListFilter {
    pub sort: String,
    pub scope: String,
    pub q: String,
    pub stage: String,
    pub source: String,
    pub date_from: String,
    pub date_to: String,
    pub page: u32,
    pub limit: u32,
    /// Rows per page sent as `per_page` (10, 25, 50, 100). 0 falls back to `limit`.
    pub per_page: u32,
    /// Staff id of the encoder.
    pub encoded_by: String,
    /// Staff id of the assignee, or "unassigned".
    pub assigned_to: String,
    pub min_score: String,
    pub max_score: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct LeadListItem {
    pub id: String,
    pub lead_no: String,
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub source: String,
    pub stage: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub score: i32,
    #[serde(default)]
    pub is_fsw: bool,
    #[serde(default)]
    pub assigned_to: Option<String>,
    #[serde(default)]
    pub assignee_name: String,
    #[serde(default)]
    pub created_by_name: String,
    #[serde(default)]
    pub assigned_by_name: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub assigned_at: String,
    #[serde(default)]
    pub assignment_source: String,
    #[serde(default)]
    pub deadline_at: String,
    #[serde(default)]
    pub deadline_flagged: bool,
}

impl LeadListItem {
    pub fn name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct LeadListResponse {
    #[serde(default)]
    pub items: Vec<LeadListItem>,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub per_page: u32,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub has_more: bool,
}

pub async fn fetch_lead_list(
    token: &str,
    filter: &LeadListFilter,
) -> Result<LeadListResponse, ApiFailure> {
    let mut params: Vec<String> = Vec::new();
    let sort = if filter.sort.trim().is_empty() {
        "encoded"
    } else {
        filter.sort.trim()
    };
    params.push(format!("sort={}", urlencoding_piece(sort)));
    if !filter.scope.trim().is_empty() && !filter.scope.eq_ignore_ascii_case("all") {
        params.push(format!("scope={}", urlencoding_piece(filter.scope.trim())));
    }
    let page = filter.page.max(1);
    let limit = if filter.limit == 0 {
        50
    } else {
        filter.limit.clamp(1, 100)
    };
    params.push(format!("page={page}"));
    params.push(format!("limit={limit}"));
    if !filter.q.trim().is_empty() {
        params.push(format!("q={}", urlencoding_piece(filter.q.trim())));
    }
    if !filter.stage.trim().is_empty() && !filter.stage.eq_ignore_ascii_case("all") {
        params.push(format!("stage={}", urlencoding_piece(filter.stage.trim())));
    }
    if !filter.source.trim().is_empty() && !filter.source.eq_ignore_ascii_case("all") {
        params.push(format!(
            "source={}",
            urlencoding_piece(filter.source.trim())
        ));
    }
    if !filter.date_from.trim().is_empty() {
        params.push(format!(
            "date_from={}",
            urlencoding_piece(filter.date_from.trim())
        ));
    }
    if !filter.date_to.trim().is_empty() {
        params.push(format!(
            "date_to={}",
            urlencoding_piece(filter.date_to.trim())
        ));
    }
    if filter.per_page > 0 {
        params.push(format!("per_page={}", filter.per_page));
    }
    if !filter.encoded_by.trim().is_empty() {
        params.push(format!(
            "encoded_by={}",
            urlencoding_piece(filter.encoded_by.trim())
        ));
    }
    if !filter.assigned_to.trim().is_empty() {
        params.push(format!(
            "assigned_to={}",
            urlencoding_piece(filter.assigned_to.trim())
        ));
    }
    if !filter.min_score.trim().is_empty() {
        params.push(format!(
            "min_score={}",
            urlencoding_piece(filter.min_score.trim())
        ));
    }
    if !filter.max_score.trim().is_empty() {
        params.push(format!(
            "max_score={}",
            urlencoding_piece(filter.max_score.trim())
        ));
    }
    let path = format!("/api/leads?{}", params.join("&"));
    read_json(reqwest::Method::GET, token, &path, None).await
}

/// Formats a UTC ISO-8601 timestamp ("YYYY-MM-DDTHH:MM:SSZ") in Asia/Manila time ("YYYY-MM-DD HH:MM PHT").
pub fn format_manila_timestamp(utc_iso: &str) -> String {
    let trimmed = utc_iso.trim();
    if trimmed.is_empty() {
        return "—".to_owned();
    }
    let parsed = js_sys::Date::parse(trimmed);
    if !parsed.is_finite() {
        return trimmed.to_owned();
    }
    let millis = parsed + 8.0 * 3_600_000.0;
    let init = wasm_bindgen::JsValue::from_f64(millis);
    let date = js_sys::Date::new(&init);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} PHT",
        date.get_utc_full_year(),
        date.get_utc_month() + 1,
        date.get_utc_date(),
        date.get_utc_hours(),
        date.get_utc_minutes(),
    )
}


#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CoAssignmentCountItem {
    pub staff_id: String,
    pub officer_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub active_leads: i64,
    #[serde(default)]
    pub converted_leads: i64,
    #[serde(default)]
    pub total_assigned_leads: i64,
    #[serde(default)]
    pub assignment_events: i64,
    #[serde(default)]
    pub last_assigned_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct CoAssignmentCountResponse {
    #[serde(default)]
    pub items: Vec<CoAssignmentCountItem>,
    #[serde(default)]
    pub total_officers: usize,
    #[serde(default)]
    pub total_active_leads: i64,
    #[serde(default)]
    pub total_assigned_leads: i64,
    #[serde(default)]
    pub total_assignment_events: i64,
}

pub async fn fetch_co_assignment_counts(
    token: &str,
    q: &str,
    date_from: &str,
    date_to: &str,
) -> Result<CoAssignmentCountResponse, ApiFailure> {
    let mut params: Vec<String> = Vec::new();
    if !q.trim().is_empty() {
        params.push(format!("q={}", urlencoding_piece(q.trim())));
    }
    if !date_from.trim().is_empty() {
        params.push(format!("date_from={}", urlencoding_piece(date_from.trim())));
    }
    if !date_to.trim().is_empty() {
        params.push(format!("date_to={}", urlencoding_piece(date_to.trim())));
    }
    let path = if params.is_empty() {
        "/api/leads/co-assignment-counts".to_owned()
    } else {
        format!("/api/leads/co-assignment-counts?{}", params.join("&"))
    };
    read_json(reqwest::Method::GET, token, &path, None).await
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CoEngagementCountItem {
    pub staff_id: String,
    pub officer_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub total_engagements: i64,
    #[serde(default)]
    pub leads_engaged: i64,
    #[serde(default)]
    pub calls: i64,
    #[serde(default)]
    pub meetings: i64,
    #[serde(default)]
    pub emails: i64,
    #[serde(default)]
    pub chats: i64,
    #[serde(default)]
    pub visits: i64,
    #[serde(default)]
    pub other: i64,
    #[serde(default)]
    pub last_engaged_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct CoEngagementCountResponse {
    #[serde(default)]
    pub items: Vec<CoEngagementCountItem>,
    #[serde(default)]
    pub total_officers: usize,
    #[serde(default)]
    pub total_engagements: i64,
}

pub async fn fetch_co_engagement_counts(
    token: &str,
    q: &str,
    kind: &str,
    date_from: &str,
    date_to: &str,
) -> Result<CoEngagementCountResponse, ApiFailure> {
    let mut params: Vec<String> = Vec::new();
    if !q.trim().is_empty() {
        params.push(format!("q={}", urlencoding_piece(q.trim())));
    }
    if !kind.trim().is_empty() && !kind.eq_ignore_ascii_case("all") {
        params.push(format!("kind={}", urlencoding_piece(kind.trim())));
    }
    if !date_from.trim().is_empty() {
        params.push(format!("date_from={}", urlencoding_piece(date_from.trim())));
    }
    if !date_to.trim().is_empty() {
        params.push(format!("date_to={}", urlencoding_piece(date_to.trim())));
    }
    let path = if params.is_empty() {
        "/api/leads/co-engagement-counts".to_owned()
    } else {
        format!("/api/leads/co-engagement-counts?{}", params.join("&"))
    };
    read_json(reqwest::Method::GET, token, &path, None).await
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngagementFeedFilter {
    pub scope: String,
    pub q: String,
    pub kind: String,
    pub date_from: String,
    pub date_to: String,
    pub page: u32,
    pub limit: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct EngagementFeedItem {
    pub id: String,
    pub lead_id: String,
    pub lead_no: String,
    pub lead_name: String,
    pub stage: String,
    #[serde(default)]
    pub staff_id: String,
    pub staff_name: String,
    #[serde(default)]
    pub assignee_name: String,
    pub kind: String,
    pub summary: String,
    pub occurred_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct EngagementFeedResponse {
    #[serde(default)]
    pub items: Vec<EngagementFeedItem>,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub has_more: bool,
}

pub async fn fetch_engagement_feed(
    token: &str,
    filter: &EngagementFeedFilter,
) -> Result<EngagementFeedResponse, ApiFailure> {
    let mut params: Vec<String> = Vec::new();
    let scope = if filter.scope.trim().is_empty() {
        "all"
    } else {
        filter.scope.trim()
    };
    params.push(format!("scope={}", urlencoding_piece(scope)));
    let page = filter.page.max(1);
    let limit = if filter.limit == 0 {
        50
    } else {
        filter.limit.clamp(1, 100)
    };
    params.push(format!("page={page}"));
    params.push(format!("limit={limit}"));
    if !filter.q.trim().is_empty() {
        params.push(format!("q={}", urlencoding_piece(filter.q.trim())));
    }
    if !filter.kind.trim().is_empty() && !filter.kind.eq_ignore_ascii_case("all") {
        params.push(format!("kind={}", urlencoding_piece(filter.kind.trim())));
    }
    if !filter.date_from.trim().is_empty() {
        params.push(format!(
            "date_from={}",
            urlencoding_piece(filter.date_from.trim())
        ));
    }
    if !filter.date_to.trim().is_empty() {
        params.push(format!(
            "date_to={}",
            urlencoding_piece(filter.date_to.trim())
        ));
    }
    let path = format!("/api/leads/engagements?{}", params.join("&"));
    read_json(reqwest::Method::GET, token, &path, None).await
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReassignmentHistoryFilter {
    pub q: String,
    pub date_from: String,
    pub date_to: String,
    pub page: u32,
    pub limit: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ReassignmentHistoryItem {
    pub id: String,
    pub lead_id: String,
    pub lead_no: String,
    pub lead_name: String,
    pub stage: String,
    #[serde(default)]
    pub from_staff_name: String,
    pub to_staff_name: String,
    pub assigned_by_name: String,
    #[serde(default)]
    pub reason: String,
    pub assigned_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ReassignmentHistoryResponse {
    #[serde(default)]
    pub items: Vec<ReassignmentHistoryItem>,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub has_more: bool,
}

pub async fn fetch_reassignment_history(
    token: &str,
    filter: &ReassignmentHistoryFilter,
) -> Result<ReassignmentHistoryResponse, ApiFailure> {
    let mut params: Vec<String> = Vec::new();
    let page = filter.page.max(1);
    let limit = if filter.limit == 0 {
        50
    } else {
        filter.limit.clamp(1, 100)
    };
    params.push(format!("page={page}"));
    params.push(format!("limit={limit}"));
    if !filter.q.trim().is_empty() {
        params.push(format!("q={}", urlencoding_piece(filter.q.trim())));
    }
    if !filter.date_from.trim().is_empty() {
        params.push(format!(
            "date_from={}",
            urlencoding_piece(filter.date_from.trim())
        ));
    }
    if !filter.date_to.trim().is_empty() {
        params.push(format!(
            "date_to={}",
            urlencoding_piece(filter.date_to.trim())
        ));
    }
    let path = format!("/api/leads/reassignments?{}", params.join("&"));
    read_json(reqwest::Method::GET, token, &path, None).await
}
