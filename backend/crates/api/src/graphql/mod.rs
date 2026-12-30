//! Staff dashboard read models. Each query aggregates Postgres for one page.
//! Branch tokens only see their branch. A token with no branch sees every branch.

use std::sync::{Arc, OnceLock};

use async_graphql::{Context, EmptyMutation, EmptySubscription, Object, Schema, SimpleObject};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
    Router,
};
use sqlx::PgPool;

use crate::ApiState;

struct Ctx {
    db: PgPool,
    branch: Option<String>,
    staff_id: String,
}

struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn overview(&self, ctx: &Context<'_>) -> async_graphql::Result<Dashboard> {
        let ctx = ctx.data::<Ctx>()?;
        read_overview(&ctx.db, ctx.branch.as_deref()).await
    }

    async fn sales(&self, ctx: &Context<'_>) -> async_graphql::Result<Dashboard> {
        let ctx = ctx.data::<Ctx>()?;
        read_sales(&ctx.db, ctx.branch.as_deref()).await
    }

    async fn marketing(&self, ctx: &Context<'_>) -> async_graphql::Result<Dashboard> {
        let ctx = ctx.data::<Ctx>()?;
        read_marketing(&ctx.db, ctx.branch.as_deref()).await
    }

    async fn finance(&self, ctx: &Context<'_>) -> async_graphql::Result<Dashboard> {
        let ctx = ctx.data::<Ctx>()?;
        read_finance(&ctx.db, ctx.branch.as_deref()).await
    }

    async fn documentation(&self, ctx: &Context<'_>) -> async_graphql::Result<Dashboard> {
        let ctx = ctx.data::<Ctx>()?;
        read_documentation(&ctx.db, ctx.branch.as_deref()).await
    }

    async fn system(&self, ctx: &Context<'_>) -> async_graphql::Result<Dashboard> {
        let ctx = ctx.data::<Ctx>()?;
        read_system(&ctx.db).await
    }

    /// Branch leads, newest first. An admin sees every lead in the branch.
    /// Everyone else sees leads they captured and leads assigned to them.
    /// `perStage` keeps only the newest leads of each stage, at most 50.
    /// `search`, `officer` and `chip` apply the Sales board filters in the database.
    #[graphql(name = "leadBoard")]
    async fn lead_board(
        &self,
        ctx: &Context<'_>,
        per_stage: Option<i32>,
        search: Option<String>,
        officer: Option<String>,
        chip: Option<String>,
    ) -> async_graphql::Result<Vec<BoardLead>> {
        let ctx = ctx.data::<Ctx>()?;
        let filter = BoardFilter::new(search, officer, chip);
        read_lead_board(&ctx.db, &ctx.staff_id, per_stage, &filter).await
    }

    /// Real number of leads and average score per stage, with the same scope and filters as `leadBoard`.
    #[graphql(name = "leadBoardTotals")]
    async fn lead_board_totals(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        officer: Option<String>,
        chip: Option<String>,
    ) -> async_graphql::Result<Vec<StageTotal>> {
        let ctx = ctx.data::<Ctx>()?;
        let filter = BoardFilter::new(search, officer, chip);
        read_lead_board_totals(&ctx.db, &ctx.staff_id, &filter).await
    }

    /// New leads in the same scope as `leadBoard`.
    #[graphql(name = "newLeadCount")]
    async fn new_lead_count(&self, ctx: &Context<'_>) -> async_graphql::Result<i32> {
        let ctx = ctx.data::<Ctx>()?;
        read_new_lead_count(&ctx.db, &ctx.staff_id).await
    }

    /// Officers in the caller's branch. `role` is `marketing_officer` or `case_officer`.
    #[graphql(name = "leadOfficers")]
    async fn lead_officers(
        &self,
        ctx: &Context<'_>,
        role: String,
    ) -> async_graphql::Result<Vec<LeadOfficer>> {
        let ctx = ctx.data::<Ctx>()?;
        read_lead_officers(&ctx.db, &ctx.staff_id, &role).await
    }
}

/// One dashboard page: cards, chart series, and the short lists under them.
#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct Dashboard {
    cards: Vec<DashCard>,
    series: Vec<DashSeries>,
    groups: Vec<DashGroup>,
    leads: Vec<DashLead>,
    people: Vec<DashPerson>,
    activity: Vec<DashActivity>,
    logs: Vec<DashLog>,
    ranks: Vec<DashRank>,
    links: Vec<DashLink>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashCard {
    id: String,
    title: String,
    value: String,
    change: String,
    points: Vec<f64>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashSeries {
    name: String,
    points: Vec<f64>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashGroup {
    name: String,
    items: Vec<DashItem>,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashItem {
    name: String,
    value: f64,
    points: Vec<f64>,
}

#[derive(SimpleObject, Clone, Default, sqlx::FromRow)]
#[graphql(rename_fields = "camelCase")]
struct DashLead {
    name: String,
    interest: String,
    source: String,
    owner: String,
    received: String,
    status: String,
}

#[derive(SimpleObject, Clone, Default, sqlx::FromRow)]
#[graphql(rename_fields = "camelCase")]
struct LeadOfficer {
    id: String,
    name: String,
}

#[derive(SimpleObject, Clone, Default, sqlx::FromRow)]
#[graphql(rename_fields = "camelCase")]
struct BoardLead {
    id: String,
    lead_no: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    source: String,
    stage: String,
    is_fsw: bool,
    score: i32,
    assigned_to: String,
    assignee_name: String,
    created_by_name: String,
    created_on: String,
    deadline_at: String,
    deadline_flagged: bool,
}

/// Per-stage totals for the lead board, so column headers stay correct when only some cards are loaded.
#[derive(SimpleObject, Clone, Default, sqlx::FromRow)]
#[graphql(rename_fields = "camelCase")]
struct StageTotal {
    stage: String,
    total: i32,
    average_score: i32,
    unassigned: i32,
}

/// Sales board filters, applied in SQL before the per-stage limit.
struct BoardFilter {
    search: String,
    officer: String,
    chip: String,
}

impl BoardFilter {
    fn new(search: Option<String>, officer: Option<String>, chip: Option<String>) -> Self {
        Self {
            search: search.unwrap_or_default().trim().to_lowercase(),
            officer: officer.unwrap_or_default().trim().to_string(),
            chip: chip.unwrap_or_default().trim().to_lowercase(),
        }
    }
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashPerson {
    role: String,
    name: String,
    label: String,
    amount: f64,
    count: i32,
}

#[derive(SimpleObject, Clone, Default, sqlx::FromRow)]
#[graphql(rename_fields = "camelCase")]
struct DashActivity {
    client: String,
    service: String,
    method: String,
    owner: String,
    amount: f64,
    date: String,
    status: String,
}

#[derive(SimpleObject, Clone, Default, sqlx::FromRow)]
#[graphql(rename_fields = "camelCase")]
struct DashLog {
    time: String,
    level: String,
    service: String,
    message: String,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashRank {
    label: String,
    value: String,
}

#[derive(SimpleObject, Clone, Default)]
#[graphql(rename_fields = "camelCase")]
struct DashLink {
    label: String,
    count: i32,
    detail: String,
}

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new().route("/graphql", post(graphql))
}

async fn graphql(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    request: GraphQLRequest,
) -> Result<GraphQLResponse, StatusCode> {
    let Some(token) = bearer(&headers) else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let ctx = Ctx {
        db: state.db.clone(),
        branch: identity.branch_id.map(|id| id.to_string()),
        staff_id: identity.staff_id.to_string(),
    };
    let response = schema().execute(request.into_inner().data(ctx)).await;
    Ok(response.into())
}

fn schema() -> &'static Schema<QueryRoot, EmptyMutation, EmptySubscription> {
    static SCHEMA: OnceLock<Schema<QueryRoot, EmptyMutation, EmptySubscription>> = OnceLock::new();
    SCHEMA.get_or_init(|| Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish())
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

struct LeadScope {
    branch: String,
    /// Admin, marketing managers, and sales managers see every lead in the
    /// branch. Officers see leads they captured and leads assigned to them.
    sees_all: bool,
}

async fn lead_scope(db: &PgPool, staff_id: &str) -> async_graphql::Result<LeadScope> {
    let Some(access) = crate::lead_scope::lead_access(db, staff_id)
        .await
        .map_err(db_err)?
    else {
        return Err(async_graphql::Error::new("You cannot view leads."));
    };
    Ok(LeadScope {
        branch: access.branch_id,
        sees_all: access.sees_all,
    })
}

async fn read_new_lead_count(db: &PgPool, staff_id: &str) -> async_graphql::Result<i32> {
    let scope = lead_scope(db, staff_id).await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM leads
         WHERE branch_id = $1::uuid
           AND status = 'new'
           AND ($2::bool OR assigned_to = $3::uuid OR created_by = $3::uuid)",
    )
    .bind(&scope.branch)
    .bind(scope.sees_all)
    .bind(staff_id)
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    Ok(i32::try_from(count).unwrap_or(i32::MAX))
}

/// Filter conditions shared by the board rows and the board totals.
/// $4 search, $5 officer id, $6 chip.
const BOARD_FILTER_SQL: &str = "
    AND ($4 = ''
         OR position($4 in lower(l.first_name || ' ' || l.last_name)) > 0
         OR position($4 in lower(COALESCE(src.name, ''))) > 0)
    AND ($5 = '' OR l.assigned_to::text = $5)
    AND ($6 <> 'unassigned' OR l.assigned_to IS NULL)
    AND ($6 <> 'fsw' OR l.is_fsw)
    AND ($6 <> 'score' OR l.rank_score >= 70)";

async fn read_lead_board(
    db: &PgPool,
    staff_id: &str,
    per_stage: Option<i32>,
    filter: &BoardFilter,
) -> async_graphql::Result<Vec<BoardLead>> {
    let scope = lead_scope(db, staff_id).await?;
    // At most 50 per stage. None keeps the old behavior of returning every lead.
    let limit: Option<i32> = per_stage.map(|value: i32| value.clamp(1, 50));

    let sql = if limit.is_some() {
        // Match stage_id directly so each stage reads idx_leads_board_stage.
        // Leads with no stage are a separate lookup, so the OR does not hide that index.
        format!(
            "WITH stage_names AS (
                SELECT DISTINCT st.name AS stage, st.id AS stage_id
                FROM stages st
                UNION
                SELECT CASE WHEN s.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(s.status) END,
                    (SELECT st.id FROM stages st WHERE st.scope = 'lead' AND st.code = s.status LIMIT 1)
                FROM (VALUES ('new'), ('contacted'), ('qualified'), ('converted'), ('lost')) AS s(status)
             ),
             picked AS (
                SELECT l.*
                FROM stage_names sn
                CROSS JOIN LATERAL (
                    SELECT l.*
                    FROM (
                        (
                            SELECT l.id,
                                   l.lead_no,
                                   l.first_name,
                                   l.last_name,
                                   l.email,
                                   l.phone,
                                   l.source_id,
                                   l.stage_id,
                                   l.status,
                                   l.is_fsw,
                                   l.rank_score,
                                   l.assigned_to,
                                   l.created_by,
                                   l.created_at,
                                   l.deadline_at
                            FROM leads l
                            LEFT JOIN lead_sources src ON src.id = l.source_id
                            WHERE l.branch_id = $1::uuid
                              AND l.stage_id = sn.stage_id
                              AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)
                              {BOARD_FILTER_SQL}
                            ORDER BY l.created_at DESC, l.id DESC
                            LIMIT $7::int
                        )
                        UNION ALL
                        (
                            SELECT l.id,
                                   l.lead_no,
                                   l.first_name,
                                   l.last_name,
                                   l.email,
                                   l.phone,
                                   l.source_id,
                                   l.stage_id,
                                   l.status,
                                   l.is_fsw,
                                   l.rank_score,
                                   l.assigned_to,
                                   l.created_by,
                                   l.created_at,
                                   l.deadline_at
                            FROM leads l
                            LEFT JOIN lead_sources src ON src.id = l.source_id
                            WHERE l.branch_id = $1::uuid
                              AND l.stage_id IS NULL
                              AND initcap(l.status) = sn.stage
                              AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)
                              {BOARD_FILTER_SQL}
                            ORDER BY l.created_at DESC, l.id DESC
                            LIMIT $7::int
                        )
                    ) l
                    ORDER BY l.created_at DESC, l.id DESC
                    LIMIT $7::int
                ) l
             )
             SELECT l.id::text AS id,
                    l.lead_no,
                    l.first_name,
                    l.last_name,
                    COALESCE(l.email::text, '') AS email,
                    COALESCE(l.phone, '') AS phone,
                    COALESCE(src.name, '') AS source,
                    COALESCE(st.name, initcap(l.status)) AS stage,
                    l.is_fsw,
                    l.rank_score AS score,
                    COALESCE(l.assigned_to::text, '') AS assigned_to,
                    COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
                    COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
                    to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS created_on,
                    COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS'), '') AS deadline_at,
                    (l.deadline_at IS NOT NULL AND now() > l.deadline_at AND l.status NOT IN ('converted', 'lost')) AS deadline_flagged
             FROM picked l
             LEFT JOIN lead_sources src ON src.id = l.source_id
             LEFT JOIN stages st ON st.id = l.stage_id
             LEFT JOIN staff_users u ON u.id = l.assigned_to
             LEFT JOIN staff_users creator ON creator.id = l.created_by
             ORDER BY l.created_at DESC, l.id DESC"
        )
    } else {
        format!(
            "SELECT l.id::text AS id,
                    l.lead_no,
                    l.first_name,
                    l.last_name,
                    COALESCE(l.email::text, '') AS email,
                    COALESCE(l.phone, '') AS phone,
                    COALESCE(src.name, '') AS source,
                    COALESCE(st.name, initcap(l.status)) AS stage,
                    l.is_fsw,
                    l.rank_score AS score,
                    COALESCE(l.assigned_to::text, '') AS assigned_to,
                    COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
                    COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
                    to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS created_on,
                    COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS'), '') AS deadline_at,
                    (l.deadline_at IS NOT NULL AND now() > l.deadline_at AND l.status NOT IN ('converted', 'lost')) AS deadline_flagged
             FROM leads l
             LEFT JOIN lead_sources src ON src.id = l.source_id
             LEFT JOIN stages st ON st.id = l.stage_id
             LEFT JOIN staff_users u ON u.id = l.assigned_to
             LEFT JOIN staff_users creator ON creator.id = l.created_by
             WHERE l.branch_id = $1::uuid
               AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)
               {BOARD_FILTER_SQL}
               AND $7::int IS NULL
             ORDER BY l.created_at DESC, l.id DESC"
        )
    };

    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(&scope.branch)
        .bind(scope.sees_all)
        .bind(staff_id)
        .bind(&filter.search)
        .bind(&filter.officer)
        .bind(&filter.chip)
        .bind(limit)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

async fn read_lead_board_totals(
    db: &PgPool,
    staff_id: &str,
    filter: &BoardFilter,
) -> async_graphql::Result<Vec<StageTotal>> {
    let scope = lead_scope(db, staff_id).await?;
    let sql = format!(
        "SELECT COALESCE(st.name, initcap(l.status)) AS stage,
                COUNT(*)::int AS total,
                COALESCE(ROUND(AVG(l.rank_score)), 0)::int AS average_score,
                (COUNT(*) FILTER (WHERE l.assigned_to IS NULL))::int AS unassigned
         FROM leads l
         LEFT JOIN lead_sources src ON src.id = l.source_id
         LEFT JOIN stages st ON st.id = l.stage_id
         WHERE l.branch_id = $1::uuid
           AND ($2::bool OR l.assigned_to = $3::uuid OR l.created_by = $3::uuid)
           {BOARD_FILTER_SQL}
         GROUP BY 1"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(&scope.branch)
        .bind(scope.sees_all)
        .bind(staff_id)
        .bind(&filter.search)
        .bind(&filter.officer)
        .bind(&filter.chip)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

async fn read_lead_officers(
    db: &PgPool,
    staff_id: &str,
    role: &str,
) -> async_graphql::Result<Vec<LeadOfficer>> {
    if role != "marketing_officer" && role != "case_officer" {
        return Err(async_graphql::Error::new("Unknown officer role."));
    }
    let scope = lead_scope(db, staff_id).await?;
    sqlx::query_as(
        "SELECT DISTINCT s.id::text AS id,
                trim(s.first_name || ' ' || s.last_name) AS name
         FROM staff_users s
         JOIN staff_assignments a ON a.staff_id = s.id
         JOIN roles r ON r.id = a.role_id
         WHERE a.branch_id = $1::uuid
           AND r.code = $2
           AND s.status = 'active'
         ORDER BY name, id",
    )
    .bind(&scope.branch)
    .bind(role)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

fn db_err(error: sqlx::Error) -> async_graphql::Error {
    tracing::error!(%error, "dashboard query failed");
    async_graphql::Error::new("dashboard query failed")
}

fn year_points(rows: &[MonthValue]) -> Vec<f64> {
    let mut points = vec![0.0; 12];
    for row in rows {
        if (1..=12).contains(&row.month) {
            points[(row.month - 1) as usize] = row.value;
        }
    }
    points
}

fn group_months(name: &str, rows: Vec<LabelMonth>) -> DashGroup {
    let mut items: Vec<DashItem> = Vec::new();
    for row in rows {
        if !(1..=12).contains(&row.month) {
            continue;
        }
        if !items.iter().any(|item| item.name == row.label) {
            items.push(DashItem {
                name: row.label.clone(),
                value: 0.0,
                points: vec![0.0; 12],
            });
        }
        if let Some(item) = items.iter_mut().find(|item| item.name == row.label) {
            item.points[(row.month - 1) as usize] = row.value;
        }
    }
    for item in &mut items {
        item.value = item.points.iter().copied().sum();
    }
    DashGroup {
        name: name.to_string(),
        items,
    }
}

fn group_values(name: &str, rows: Vec<LabelValue>) -> DashGroup {
    DashGroup {
        name: name.to_string(),
        items: rows
            .into_iter()
            .map(|row| DashItem {
                name: row.label,
                value: row.value,
                points: Vec::new(),
            })
            .collect(),
    }
}

fn card(
    id: &str,
    title: &str,
    value: String,
    current: f64,
    previous: f64,
    points: Vec<f64>,
) -> DashCard {
    DashCard {
        id: id.to_string(),
        title: title.to_string(),
        value,
        change: pct_change(current, previous),
        points,
    }
}

fn pct_change(current: f64, previous: f64) -> String {
    if previous == 0.0 {
        return if current == 0.0 {
            "0% from last month".to_string()
        } else {
            "+100% from last month".to_string()
        };
    }
    let pct = (current - previous) / previous * 100.0;
    format!("{pct:+.1}% from last month")
}

fn money_text(amount: f64) -> String {
    let sign = if amount < 0.0 { "-" } else { "" };
    let cents = (amount.abs() * 100.0).round() as u64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{sign}${grouped}.{:02}", cents % 100)
}

fn count_text(value: f64) -> String {
    format!("{:.0}", value)
}

fn rate_text(value: f64) -> String {
    format!("{value:.1}%")
}

#[derive(sqlx::FromRow)]
struct MonthValue {
    month: i32,
    value: f64,
}

#[derive(sqlx::FromRow)]
struct LabelMonth {
    label: String,
    month: i32,
    value: f64,
}

#[derive(sqlx::FromRow)]
struct LabelValue {
    label: String,
    value: f64,
}

#[derive(sqlx::FromRow)]
struct CurrentPrevious {
    current: f64,
    previous: f64,
}

#[derive(sqlx::FromRow, Default)]
struct MetricSnapshot {
    success_rate: f64,
    error_rate: f64,
    queued_requests: f64,
    #[allow(dead_code)]
    pending_requests: f64,
    requests_per_second: f64,
}

async fn months(db: &PgPool, branch: Option<&str>, sql: &str) -> async_graphql::Result<Vec<f64>> {
    let rows: Vec<MonthValue> = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_all(db)
        .await
        .map_err(db_err)?;
    Ok(year_points(&rows))
}

async fn pair(
    db: &PgPool,
    branch: Option<&str>,
    sql: &str,
) -> async_graphql::Result<CurrentPrevious> {
    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_one(db)
        .await
        .map_err(db_err)
}

async fn number(db: &PgPool, branch: Option<&str>, sql: &str) -> async_graphql::Result<f64> {
    let (value,): (f64,) = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_one(db)
        .await
        .map_err(db_err)?;
    Ok(value)
}

async fn plain_number(db: &PgPool, sql: &str) -> async_graphql::Result<f64> {
    let (value,): (f64,) = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(db)
        .await
        .map_err(db_err)?;
    Ok(value)
}

async fn labels(
    db: &PgPool,
    branch: Option<&str>,
    sql: &str,
) -> async_graphql::Result<Vec<LabelValue>> {
    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

async fn label_months(
    db: &PgPool,
    branch: Option<&str>,
    sql: &str,
) -> async_graphql::Result<Vec<LabelMonth>> {
    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

async fn leads(
    db: &PgPool,
    branch: Option<&str>,
    sql: &str,
) -> async_graphql::Result<Vec<DashLead>> {
    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

async fn people(
    db: &PgPool,
    role: &str,
    branch: Option<&str>,
    sql: &str,
) -> async_graphql::Result<Vec<DashPerson>> {
    let rows: Vec<PersonRow> = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_all(db)
        .await
        .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|row| DashPerson {
            role: role.to_string(),
            name: row.name,
            label: row.label,
            amount: row.amount,
            count: row.count,
        })
        .collect())
}

async fn activity(
    db: &PgPool,
    branch: Option<&str>,
    sql: &str,
) -> async_graphql::Result<Vec<DashActivity>> {
    sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(branch)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

#[derive(sqlx::FromRow)]
struct PersonRow {
    name: String,
    label: String,
    amount: f64,
    count: i32,
}

const BRANCH_LEAD: &str = "($1::text IS NULL OR branch_id = $1::uuid)";
const BRANCH_CLIENT: &str = "($1::text IS NULL OR c.branch_id = $1::uuid)";
const BRANCH_PROPOSAL: &str = "($1::text IS NULL OR p.branch_id = $1::uuid)";

fn this_year(column: &str) -> String {
    format!("{column} >= date_trunc('year', now()) AND {column} < date_trunc('year', now()) + interval '1 year'")
}

fn month_pair(column: &str, expr: &str) -> String {
    let (aggregate, after) = expr.split_once("::float8").unwrap_or((expr, ""));
    let current = format!(
        "{column} >= date_trunc('month', now()) AND {column} < date_trunc('month', now()) + interval '1 month'"
    );
    let previous = format!(
        "{column} >= date_trunc('month', now()) - interval '1 month' AND {column} < date_trunc('month', now())"
    );
    format!(
        "COALESCE(({aggregate} FILTER (WHERE {current})){after}, 0)::float8 AS current,
         COALESCE(({aggregate} FILTER (WHERE {previous})){after}, 0)::float8 AS previous"
    )
}

/// One pass over every succeeded payment: monthly totals for this year,
/// the previous month for comparison, and the lifetime collected total.
struct PaymentYear {
    totals: Vec<f64>,
    averages: Vec<f64>,
    lifetime: f64,
    total_current: f64,
    total_previous: f64,
    avg_current: f64,
    avg_previous: f64,
    methods: DashGroup,
}

#[derive(sqlx::FromRow)]
struct PayBucket {
    label: String,
    year: i32,
    month: i32,
    value: f64,
    rows: i64,
}

#[derive(sqlx::FromRow)]
struct Clock {
    year: i32,
    month: i32,
}

async fn succeeded_payments(
    db: &PgPool,
    branch: Option<&str>,
) -> async_graphql::Result<PaymentYear> {
    let clock: Clock = sqlx::query_as(
        "SELECT EXTRACT(YEAR FROM now())::int AS year, EXTRACT(MONTH FROM now())::int AS month",
    )
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    let rows: Vec<PayBucket> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT p.method AS label,
                EXTRACT(YEAR FROM COALESCE(p.received_at, p.created_at))::int AS year,
                EXTRACT(MONTH FROM COALESCE(p.received_at, p.created_at))::int AS month,
                COALESCE(SUM(p.amount_minor), 0)::float8 / 100.0 AS value,
                COUNT(*)::bigint AS rows
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         WHERE p.status = 'succeeded' AND {BRANCH_CLIENT}
         GROUP BY 1, 2, 3"
    )))
    .bind(branch)
    .fetch_all(db)
    .await
    .map_err(db_err)?;

    let mut totals = vec![0.0; 12];
    let mut counts = vec![0i64; 12];
    let mut lifetime = 0.0;
    let mut prev_total = 0.0;
    let mut prev_count = 0i64;
    let mut methods: Vec<DashItem> = Vec::new();
    let prev_year = if clock.month == 1 {
        clock.year - 1
    } else {
        clock.year
    };
    let prev_month = if clock.month == 1 {
        12
    } else {
        clock.month - 1
    };
    for row in rows {
        if !(1..=12).contains(&row.month) {
            continue;
        }
        lifetime += row.value;
        if row.year == clock.year {
            let index = (row.month - 1) as usize;
            totals[index] += row.value;
            counts[index] += row.rows;
            if !methods.iter().any(|item| item.name == row.label) {
                methods.push(DashItem {
                    name: row.label.clone(),
                    value: 0.0,
                    points: vec![0.0; 12],
                });
            }
            if let Some(item) = methods.iter_mut().find(|item| item.name == row.label) {
                item.points[index] += row.value;
            }
        }
        if row.year == prev_year && row.month == prev_month {
            prev_total += row.value;
            prev_count += row.rows;
        }
    }
    for item in &mut methods {
        item.value = item.points.iter().copied().sum();
    }
    let averages: Vec<f64> = totals
        .iter()
        .zip(&counts)
        .map(|(total, count)| {
            if *count > 0 {
                total / *count as f64
            } else {
                0.0
            }
        })
        .collect();
    let current_index = (clock.month - 1) as usize;
    let current_count = counts[current_index];
    Ok(PaymentYear {
        lifetime,
        total_current: totals[current_index],
        total_previous: prev_total,
        avg_current: if current_count > 0 {
            totals[current_index] / current_count as f64
        } else {
            0.0
        },
        avg_previous: if prev_count > 0 {
            prev_total / prev_count as f64
        } else {
            0.0
        },
        totals,
        averages,
        methods: DashGroup {
            name: "methods".into(),
            items: methods,
        },
    })
}

async fn read_overview(db: &PgPool, branch: Option<&str>) -> async_graphql::Result<Dashboard> {
    let paid = succeeded_payments(db, branch).await?;

    let leads_pair = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM leads WHERE {BRANCH_LEAD}",
            month_pair("created_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let lead_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
             FROM leads WHERE {BRANCH_LEAD} AND {} GROUP BY 1",
            this_year("created_at")
        ),
    )
    .await?;

    let open_clients = number(
        db,
        branch,
        &format!(
            "SELECT COUNT(*)::float8 FROM clients c WHERE c.status IN ('active','on_hold') AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let open_pair = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM clients c WHERE c.status IN ('active','on_hold') AND {BRANCH_CLIENT}",
            month_pair("c.created_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let application_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM c.created_at)::int AS month, COUNT(*)::float8 AS value
             FROM clients c
             WHERE c.status IN ('active','on_hold') AND {BRANCH_CLIENT} AND {}
             GROUP BY 1",
            this_year("c.created_at")
        ),
    )
    .await?;

    let visa_filter = "(s.code = 'visa' OR c.status = 'completed')";
    let visas = number(
        db,
        branch,
        &format!(
            "SELECT COUNT(*)::float8 FROM clients c
             LEFT JOIN stages s ON s.id = c.stage_id
             WHERE {visa_filter} AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let visa_pair = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM clients c LEFT JOIN stages s ON s.id = c.stage_id WHERE {visa_filter} AND {BRANCH_CLIENT}",
            month_pair("c.updated_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let visa_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM c.updated_at)::int AS month, COUNT(*)::float8 AS value
             FROM clients c LEFT JOIN stages s ON s.id = c.stage_id
             WHERE {visa_filter} AND {BRANCH_CLIENT} AND {} GROUP BY 1",
            this_year("c.updated_at")
        ),
    )
    .await?;

    let snapshot = latest_metric(db).await?;
    let success_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(success_rate)::float8 AS value
         FROM system_metrics
         WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let error_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
         FROM error_reports
         WHERE severity IN ('error','critical') AND created_at >= date_trunc('year', now())
           AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let warn_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
         FROM error_reports
         WHERE severity = 'warning' AND created_at >= date_trunc('year', now())
           AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let request_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(requests_per_second)::float8 AS value
         FROM system_metrics
         WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let queue_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(queued_requests)::float8 AS value
         FROM system_metrics
         WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let pending_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(pending_requests)::float8 AS value
         FROM system_metrics
         WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;

    let methods = paid.methods.clone();
    let sources = group_months(
        "sources",
        label_months(
            db,
            branch,
            &format!(
                "SELECT COALESCE(s.name, 'Unknown') AS label,
                        EXTRACT(MONTH FROM l.created_at)::int AS month,
                        COUNT(*)::float8 AS value
                 FROM leads l LEFT JOIN lead_sources s ON s.id = l.source_id
                 WHERE ($1::text IS NULL OR l.branch_id = $1::uuid) AND {}
                 GROUP BY 1, 2",
                this_year("l.created_at")
            ),
        )
        .await?,
    );
    let mut funnel_rows = labels(
        db,
        branch,
        &format!("SELECT status AS label, COUNT(*)::float8 AS value FROM leads WHERE {BRANCH_LEAD} GROUP BY status"),
    )
    .await?;
    let order = ["new", "contacted", "qualified", "converted", "lost"];
    funnel_rows.sort_by_key(|row| {
        order
            .iter()
            .position(|status| *status == row.label)
            .unwrap_or(order.len())
    });
    let stages = group_values(
        "stages",
        labels(
            db,
            branch,
            &format!(
                "SELECT COALESCE(s.name, c.status) AS label, COUNT(*)::float8 AS value
                 FROM clients c LEFT JOIN stages s ON s.id = c.stage_id
                 WHERE c.status IN ('active','on_hold') AND {BRANCH_CLIENT}
                 GROUP BY 1 ORDER BY 2 DESC"
            ),
        )
        .await?,
    );
    let countries = group_months(
        "countries",
        label_months(
            db,
            branch,
            &format!(
                "SELECT COALESCE(co.name, 'Unknown') AS label,
                        EXTRACT(MONTH FROM c.updated_at)::int AS month,
                        COUNT(*)::float8 AS value
                 FROM clients c
                 LEFT JOIN stages s ON s.id = c.stage_id
                 LEFT JOIN countries co ON co.id = c.destination_country_id
                 WHERE {visa_filter} AND {BRANCH_CLIENT} AND {}
                 GROUP BY 1, 2",
                this_year("c.updated_at")
            ),
        )
        .await?,
    );

    let recent_payments = activity(
        db,
        branch,
        "SELECT trim(c.first_name || ' ' || c.last_name) AS client,
                p.method AS service,
                p.method AS method,
                COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS owner,
                p.amount_minor::float8 / 100.0 AS amount,
                to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS \"date\",
                CASE
                  WHEN p.status IN ('refunded','partially_refunded') THEN 'refunded'
                  WHEN p.status = 'succeeded' THEN 'paid'
                  ELSE 'pending'
                END AS status
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         LEFT JOIN staff_users u ON u.id = p.recorded_by
         WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
         ORDER BY COALESCE(p.received_at, p.created_at) DESC
         LIMIT 10",
    )
    .await?;
    let recent_leads = leads(
        db,
        branch,
        "SELECT trim(l.first_name || ' ' || l.last_name) AS name,
                COALESCE(st.name, l.status) AS interest,
                COALESCE(s.name, 'Unknown') AS source,
                COALESCE(trim(u.first_name || ' ' || u.last_name), 'Unassigned') AS owner,
                to_char(l.created_at, 'YYYY-MM-DD') AS received,
                l.status AS status
         FROM leads l
         LEFT JOIN lead_sources s ON s.id = l.source_id
         LEFT JOIN stages st ON st.id = l.stage_id
         LEFT JOIN staff_users u ON u.id = l.assigned_to
         WHERE ($1::text IS NULL OR l.branch_id = $1::uuid)
         ORDER BY l.created_at DESC
         LIMIT 10",
    )
    .await?;
    let agents = people(
        db,
        "agent",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Sales' AS label,
                COALESCE(SUM(p.amount_minor), 0)::float8 / 100.0 AS amount,
                COUNT(*)::int AS count
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         JOIN staff_users u ON u.id = p.recorded_by
         WHERE p.status = 'succeeded'
           AND COALESCE(p.received_at, p.created_at) >= date_trunc('month', now())
           AND ($1::text IS NULL OR c.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY amount DESC
         LIMIT 10",
    )
    .await?;
    let converters = people(
        db,
        "converter",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Sales' AS label,
                0::float8 AS amount,
                COUNT(*)::int AS count
         FROM leads l
         JOIN staff_users u ON u.id = l.assigned_to
         WHERE l.status = 'converted'
           AND l.updated_at >= date_trunc('month', now())
           AND ($1::text IS NULL OR l.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY count DESC
         LIMIT 10",
    )
    .await?;
    let officers = people(
        db,
        "officer",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Documentation' AS label,
                0::float8 AS amount,
                COUNT(*)::int AS count
         FROM clients c
         JOIN staff_users u ON u.id = c.case_officer_id
         WHERE c.status IN ('active','on_hold')
           AND ($1::text IS NULL OR c.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY count DESC
         LIMIT 10",
    )
    .await?;
    let approvers = people(
        db,
        "approver",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Sales' AS label,
                0::float8 AS amount,
                COUNT(*)::int AS count
         FROM proposal_approvals a
         JOIN proposals p ON p.id = a.proposal_id
         JOIN staff_users u ON u.id = a.approver_id
         WHERE a.status = 'approved'
           AND a.decided_at >= date_trunc('month', now())
           AND ($1::text IS NULL OR p.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY count DESC
         LIMIT 10",
    )
    .await?;
    let attention = activity(
        db,
        branch,
        "SELECT trim(c.first_name || ' ' || c.last_name) AS client,
                COALESCE(dt.name, 'Document') AS service,
                COALESCE(st.name, c.status) AS method,
                COALESCE(trim(u.first_name || ' ' || u.last_name), 'Unassigned') AS owner,
                EXTRACT(DAY FROM now() - d.created_at)::float8 AS amount,
                COALESCE(to_char(d.expires_on, 'YYYY-MM-DD'), to_char(d.created_at, 'YYYY-MM-DD')) AS \"date\",
                CASE
                  WHEN d.expires_on < CURRENT_DATE THEN 'overdue'
                  WHEN d.expires_on <= CURRENT_DATE + 30 THEN 'due_soon'
                  ELSE 'waiting'
                END AS status
         FROM client_documents d
         JOIN clients c ON c.id = d.client_id
         JOIN document_types dt ON dt.id = d.document_type_id
         LEFT JOIN stages st ON st.id = c.stage_id
         LEFT JOIN staff_users u ON u.id = c.case_officer_id
         WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
           AND (d.status <> 'stored' OR d.expires_on <= CURRENT_DATE + 30)
         ORDER BY d.expires_on NULLS LAST, d.created_at DESC
         LIMIT 10",
    )
    .await?;
    let approvals = activity(
        db,
        branch,
        "SELECT trim(c.first_name || ' ' || c.last_name) AS client,
                COALESCE(st.name, 'Proposal') AS service,
                COALESCE(co.name, 'Unknown') AS method,
                trim(u.first_name || ' ' || u.last_name) AS owner,
                GREATEST(EXTRACT(DAY FROM COALESCE(a.decided_at, now()) - p.created_at), 0)::float8 AS amount,
                to_char(COALESCE(a.decided_at, a.created_at), 'YYYY-MM-DD') AS \"date\",
                'approved' AS status
         FROM proposal_approvals a
         JOIN proposals p ON p.id = a.proposal_id
         JOIN clients c ON c.id = p.client_id
         JOIN staff_users u ON u.id = a.approver_id
         LEFT JOIN stages st ON st.id = c.stage_id
         LEFT JOIN countries co ON co.id = c.destination_country_id
         WHERE a.status = 'approved' AND ($1::text IS NULL OR p.branch_id = $1::uuid)
         ORDER BY COALESCE(a.decided_at, a.created_at) DESC
         LIMIT 10",
    )
    .await?;
    let logs = logs(db).await?;
    let hotspots = group_values(
        "hotspots",
        labels(
            db,
            branch,
            "SELECT COALESCE(route, 'unknown') AS label, COUNT(*)::float8 AS value
             FROM error_reports
             WHERE created_at >= date_trunc('day', now()) AND ($1::text IS NULL OR TRUE)
             GROUP BY 1
             ORDER BY value DESC
             LIMIT 8",
        )
        .await?,
    );

    let mut people_rows = agents;
    people_rows.extend(converters);
    people_rows.extend(officers);
    people_rows.extend(approvers);
    let mut activity_rows = recent_payments;
    activity_rows.extend(attention);
    activity_rows.extend(approvals);

    Ok(Dashboard {
        cards: vec![
            card(
                "total-revenue",
                "Total Revenue",
                money_text(paid.lifetime),
                paid.total_current,
                paid.total_previous,
                paid.totals.clone(),
            ),
            card(
                "new-leads",
                "New Leads",
                count_text(leads_pair.current),
                leads_pair.current,
                leads_pair.previous,
                lead_points.clone(),
            ),
            card(
                "active-applications",
                "Active Applications",
                count_text(open_clients),
                open_pair.current,
                open_pair.previous,
                application_points.clone(),
            ),
            card(
                "approved-visas",
                "Approved Visas",
                count_text(visas),
                visa_pair.current,
                visa_pair.previous,
                visa_points.clone(),
            ),
            card(
                "system-performance",
                "System Performance",
                rate_text(snapshot.success_rate),
                snapshot.success_rate,
                0.0,
                success_points.clone(),
            ),
        ],
        series: vec![
            DashSeries {
                name: "revenue".into(),
                points: paid.totals.clone(),
            },
            DashSeries {
                name: "leads".into(),
                points: lead_points,
            },
            DashSeries {
                name: "applications".into(),
                points: application_points,
            },
            DashSeries {
                name: "visas".into(),
                points: visa_points,
            },
            DashSeries {
                name: "uptime".into(),
                points: success_points,
            },
            DashSeries {
                name: "errors".into(),
                points: error_points,
            },
            DashSeries {
                name: "warnings".into(),
                points: warn_points,
            },
            DashSeries {
                name: "requests".into(),
                points: request_points,
            },
            DashSeries {
                name: "queue".into(),
                points: queue_points,
            },
            DashSeries {
                name: "pending".into(),
                points: pending_points,
            },
        ],
        groups: vec![
            methods,
            sources,
            group_values("funnel", funnel_rows),
            stages,
            countries,
            hotspots,
            group_values(
                "health",
                vec![
                    LabelValue {
                        label: "Success".into(),
                        value: snapshot.success_rate,
                    },
                    LabelValue {
                        label: "Errors".into(),
                        value: snapshot.error_rate,
                    },
                ],
            ),
        ],
        leads: recent_leads,
        people: people_rows,
        activity: activity_rows,
        logs,
        ranks: Vec::new(),
        links: Vec::new(),
    })
}

async fn latest_metric(db: &PgPool) -> async_graphql::Result<MetricSnapshot> {
    let row = sqlx::query_as::<_, MetricSnapshot>(
        "SELECT success_rate::float8 AS success_rate,
                error_rate::float8 AS error_rate,
                queued_requests::float8 AS queued_requests,
                pending_requests::float8 AS pending_requests,
                requests_per_second::float8 AS requests_per_second
         FROM system_metrics
         ORDER BY captured_at DESC
         LIMIT 1",
    )
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    Ok(row.unwrap_or_default())
}

async fn logs(db: &PgPool) -> async_graphql::Result<Vec<DashLog>> {
    sqlx::query_as(
        "SELECT to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SS') AS time,
                CASE severity WHEN 'warning' THEN 'warn' WHEN 'critical' THEN 'error' ELSE severity END AS level,
                source AS service,
                message
         FROM error_reports
         ORDER BY created_at DESC
         LIMIT 12",
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}

async fn read_sales(db: &PgPool, branch: Option<&str>) -> async_graphql::Result<Dashboard> {
    let paid = succeeded_payments(db, branch).await?;
    let win = pair(
        db,
        branch,
        &format!(
            "SELECT CASE WHEN COUNT(*) FILTER (WHERE created_at >= date_trunc('month', now())) = 0 THEN 0
                         ELSE COUNT(*) FILTER (WHERE status = 'converted' AND created_at >= date_trunc('month', now()))::float8
                              / COUNT(*) FILTER (WHERE created_at >= date_trunc('month', now()))::float8 * 100 END AS current,
                    CASE WHEN COUNT(*) FILTER (WHERE created_at >= date_trunc('month', now()) - interval '1 month' AND created_at < date_trunc('month', now())) = 0 THEN 0
                         ELSE COUNT(*) FILTER (WHERE status = 'converted' AND created_at >= date_trunc('month', now()) - interval '1 month' AND created_at < date_trunc('month', now()))::float8
                              / COUNT(*) FILTER (WHERE created_at >= date_trunc('month', now()) - interval '1 month' AND created_at < date_trunc('month', now()))::float8 * 100 END AS previous
             FROM leads WHERE {BRANCH_LEAD}"
        ),
    )
    .await?;
    let win_rows: Vec<WinMonth> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT EXTRACT(MONTH FROM created_at)::int AS month,
                COUNT(*) FILTER (WHERE status = 'converted')::float8 AS won,
                COUNT(*)::float8 AS total
         FROM leads
         WHERE {BRANCH_LEAD} AND {}
         GROUP BY 1",
        this_year("created_at")
    )))
    .bind(branch)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    let mut win_points = vec![0.0; 12];
    for row in win_rows {
        if (1..=12).contains(&row.month) && row.total > 0.0 {
            win_points[(row.month - 1) as usize] = row.won / row.total * 100.0;
        }
    }
    let pipeline = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM proposals p
             WHERE p.status IN ('draft','pending_approval','approved','sent','viewed','negotiation')
               AND {BRANCH_PROPOSAL}",
            month_pair("p.created_at", "SUM(p.total_minor)::float8 / 100.0")
        ),
    )
    .await?;
    let pipeline_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM p.created_at)::int AS month,
                    COALESCE(SUM(p.total_minor), 0)::float8 / 100.0 AS value
             FROM proposals p
             WHERE p.status IN ('draft','pending_approval','approved','sent','viewed','negotiation')
               AND {BRANCH_PROPOSAL} AND {}
             GROUP BY 1",
            this_year("p.created_at")
        ),
    )
    .await?;
    let products = group_months(
        "products",
        label_months(
            db,
            branch,
            &format!(
                "SELECT pi.kind AS label,
                        EXTRACT(MONTH FROM p.created_at)::int AS month,
                        COALESCE(SUM(pi.unit_price_minor * pi.quantity - pi.discount_minor), 0)::float8 / 100.0 AS value
                 FROM proposals p
                 JOIN LATERAL (
                   SELECT id FROM proposal_versions
                   WHERE proposal_id = p.id
                   ORDER BY version_no DESC
                   LIMIT 1
                 ) pv ON true
                 JOIN proposal_items pi ON pi.version_id = pv.id
                 WHERE p.status = 'accepted' AND {BRANCH_PROPOSAL} AND {}
                 GROUP BY 1, 2",
                this_year("p.created_at")
            ),
        )
        .await?,
    );
    let pipeline_stages = group_values(
        "pipeline-stages",
        labels(
            db,
            branch,
            &format!(
                "SELECT CASE p.status
                          WHEN 'draft' THEN 'Discovery'
                          WHEN 'pending_approval' THEN 'Discovery'
                          WHEN 'approved' THEN 'Verbal commit'
                          WHEN 'sent' THEN 'Proposal'
                          WHEN 'viewed' THEN 'Proposal'
                          WHEN 'negotiation' THEN 'Negotiation'
                          ELSE p.status
                        END AS label,
                        COALESCE(SUM(p.total_minor), 0)::float8 / 100.0 AS value
                 FROM proposals p
                 WHERE p.status IN ('draft','pending_approval','approved','sent','viewed','negotiation')
                   AND {BRANCH_PROPOSAL}
                 GROUP BY 1
                 ORDER BY value DESC"
            ),
        )
        .await?,
    );
    let funnel = group_values(
        "funnel",
        labels(
            db,
            branch,
            &format!(
                "SELECT status AS label, COUNT(*)::float8 AS value FROM leads WHERE {BRANCH_LEAD} GROUP BY status"
            ),
        )
        .await?,
    );
    let open_by_product = group_values(
        "pipeline-products",
        labels(
            db,
            branch,
            &format!(
                "SELECT pi.kind AS label,
                        COALESCE(SUM(pi.unit_price_minor * pi.quantity - pi.discount_minor), 0)::float8 / 100.0 AS value
                 FROM proposals p
                 JOIN LATERAL (
                   SELECT id FROM proposal_versions WHERE proposal_id = p.id ORDER BY version_no DESC LIMIT 1
                 ) pv ON true
                 JOIN proposal_items pi ON pi.version_id = pv.id
                 WHERE p.status IN ('draft','pending_approval','approved','sent','viewed','negotiation')
                   AND {BRANCH_PROPOSAL}
                 GROUP BY 1
                 ORDER BY value DESC"
            ),
        )
        .await?,
    );
    let avg_by_product = group_values(
        "avg-products",
        labels(
            db,
            branch,
            &format!(
                "SELECT pi.kind AS label,
                        COALESCE(AVG(pi.unit_price_minor * pi.quantity - pi.discount_minor), 0)::float8 / 100.0 AS value
                 FROM proposals p
                 JOIN LATERAL (
                   SELECT id FROM proposal_versions WHERE proposal_id = p.id ORDER BY version_no DESC LIMIT 1
                 ) pv ON true
                 JOIN proposal_items pi ON pi.version_id = pv.id
                 WHERE p.status = 'accepted'
                   AND p.created_at >= date_trunc('month', now())
                   AND {BRANCH_PROPOSAL}
                 GROUP BY 1"
            ),
        )
        .await?,
    );

    let lead_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM leads WHERE {BRANCH_LEAD}"),
    )
    .await?;
    let client_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM clients c WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let proposal_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM proposals p WHERE {BRANCH_PROPOSAL}"),
    )
    .await?;
    let approval_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM proposals p WHERE p.status = 'pending_approval' AND {BRANCH_PROPOSAL}"),
    )
    .await?;
    let appointment_count = number(
        db,
        branch,
        "SELECT COUNT(*)::float8 FROM calendar_events e
         WHERE e.kind = 'meeting'
           AND ($1::text IS NULL OR EXISTS (
             SELECT 1 FROM staff_assignments a WHERE a.staff_id = e.owner_id AND a.branch_id = $1::uuid
           ))",
    )
    .await?;
    let follow_count = number(
        db,
        branch,
        "SELECT COUNT(*)::float8 FROM tasks t
         WHERE t.status IN ('open','in_progress')
           AND t.related_type = 'proposal'
           AND ($1::text IS NULL OR EXISTS (
             SELECT 1 FROM staff_assignments a WHERE a.staff_id = t.assignee_id AND a.branch_id = $1::uuid
           ))",
    )
    .await?;
    let contract_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM contracts k JOIN clients c ON c.id = k.client_id WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let payment_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM payments p JOIN clients c ON c.id = p.client_id WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let school_count = plain_number(db, "SELECT COUNT(*)::float8 FROM schools").await?;
    let deals = activity(
        db,
        branch,
        "SELECT trim(c.first_name || ' ' || c.last_name) AS client,
                COALESCE(pr.proposal_no, p.method) AS service,
                p.method AS method,
                COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS owner,
                p.amount_minor::float8 / 100.0 AS amount,
                to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS \"date\",
                CASE WHEN p.status = 'succeeded' THEN 'paid' WHEN p.status IN ('refunded','partially_refunded') THEN 'refunded' ELSE 'pending' END AS status
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         LEFT JOIN proposals pr ON pr.id = p.proposal_id
         LEFT JOIN staff_users u ON u.id = p.recorded_by
         WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
         ORDER BY COALESCE(p.received_at, p.created_at) DESC
         LIMIT 10",
    )
    .await?;
    let opportunities = leads(
        db,
        branch,
        "SELECT trim(l.first_name || ' ' || l.last_name) AS name,
                COALESCE(st.name, l.status) AS interest,
                COALESCE(s.name, 'Unknown') AS source,
                COALESCE(trim(u.first_name || ' ' || u.last_name), 'Unassigned') AS owner,
                to_char(l.created_at, 'YYYY-MM-DD') AS received,
                l.status
         FROM leads l
         LEFT JOIN lead_sources s ON s.id = l.source_id
         LEFT JOIN stages st ON st.id = l.stage_id
         LEFT JOIN staff_users u ON u.id = l.assigned_to
         WHERE l.status NOT IN ('converted','lost')
           AND ($1::text IS NULL OR l.branch_id = $1::uuid)
         ORDER BY l.created_at DESC
         LIMIT 10",
    )
    .await?;
    let closers = people(
        db,
        "closer",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Sales' AS label,
                COALESCE(SUM(p.amount_minor), 0)::float8 / 100.0 AS amount,
                COUNT(*)::int AS count
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         JOIN staff_users u ON u.id = p.recorded_by
         WHERE p.status = 'succeeded'
           AND COALESCE(p.received_at, p.created_at) >= date_trunc('month', now())
           AND ($1::text IS NULL OR c.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY amount DESC
         LIMIT 10",
    )
    .await?;
    let wins = people(
        db,
        "converter",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Sales' AS label,
                0::float8 AS amount,
                COUNT(*)::int AS count
         FROM leads l
         JOIN staff_users u ON u.id = l.assigned_to
         WHERE l.status = 'converted'
           AND l.updated_at >= date_trunc('month', now())
           AND ($1::text IS NULL OR l.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY count DESC
         LIMIT 10",
    )
    .await?;
    let mut ranks = Vec::new();
    for person in &wins {
        ranks.push(DashRank {
            label: person.name.clone(),
            value: format!("{} converted", person.count),
        });
    }
    let lookup = appointment_count + school_count + contract_count + payment_count;
    let rank_count = ranks.len() as f64;
    Ok(Dashboard {
        cards: vec![
            card(
                "closed-revenue",
                "Closed Revenue",
                money_text(paid.total_current),
                paid.total_current,
                paid.total_previous,
                paid.totals.clone(),
            ),
            card(
                "win-rate",
                "Win Rate",
                rate_text(win.current),
                win.current,
                win.previous,
                win_points.clone(),
            ),
            card(
                "open-pipeline",
                "Open Pipeline",
                money_text(pipeline.current),
                pipeline.current,
                pipeline.previous,
                pipeline_points.clone(),
            ),
            card(
                "avg-deal-size",
                "Avg Deal Size",
                money_text(paid.avg_current),
                paid.avg_current,
                paid.avg_previous,
                paid.averages.clone(),
            ),
        ],
        series: vec![
            DashSeries {
                name: "closed".into(),
                points: paid.totals.clone(),
            },
            DashSeries {
                name: "win-rate".into(),
                points: win_points,
            },
            DashSeries {
                name: "pipeline".into(),
                points: pipeline_points,
            },
            DashSeries {
                name: "avg-deal".into(),
                points: paid.averages.clone(),
            },
        ],
        groups: vec![
            products,
            pipeline_stages,
            funnel,
            open_by_product,
            avg_by_product,
        ],
        leads: opportunities,
        people: {
            let mut rows = closers;
            rows.extend(wins);
            rows
        },
        activity: deals,
        logs: Vec::new(),
        ranks,
        links: vec![
            link(
                "Leads",
                lead_count,
                "Listings, assignments, engagements, and the top 50.",
            ),
            link(
                "Pipeline",
                lead_count + client_count,
                "Visual pipeline with custom stages.",
            ),
            link(
                "Clients",
                client_count,
                "Profiles, engagements, payments, stages, documents, and endorsement.",
            ),
            link(
                "Proposals",
                proposal_count,
                "Study programs and other services, with confirmation.",
            ),
            link(
                "Appointments",
                appointment_count,
                "Booking with conflict detection.",
            ),
            link(
                "Follow-ups",
                follow_count,
                "After a proposal is sent or viewed.",
            ),
            link(
                "Lookups",
                lookup,
                "Appointments, schools and programs, contracts, and payments.",
            ),
            link(
                "Approvals",
                approval_count,
                "Multi-level approval when the price or discount needs it.",
            ),
            link("Rankings", rank_count, "Team rankings and performance."),
        ],
    })
}

#[derive(sqlx::FromRow)]
struct WinMonth {
    month: i32,
    won: f64,
    total: f64,
}

fn link(label: &str, count: f64, detail: &str) -> DashLink {
    DashLink {
        label: label.to_string(),
        count: count.round() as i32,
        detail: detail.to_string(),
    }
}

async fn read_marketing(db: &PgPool, branch: Option<&str>) -> async_graphql::Result<Dashboard> {
    let generated = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM leads WHERE {BRANCH_LEAD}",
            month_pair("created_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let lead_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
             FROM leads WHERE {BRANCH_LEAD} AND {} GROUP BY 1",
            this_year("created_at")
        ),
    )
    .await?;
    let fsw = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM leads WHERE is_fsw AND {BRANCH_LEAD}",
            month_pair("created_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let fsw_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
             FROM leads WHERE is_fsw AND {BRANCH_LEAD} AND {} GROUP BY 1",
            this_year("created_at")
        ),
    )
    .await?;
    let events = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM events WHERE ($1::text IS NULL OR branch_id = $1::uuid)",
            month_pair("starts_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let event_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM starts_at)::int AS month, COUNT(*)::float8 AS value
             FROM events WHERE ($1::text IS NULL OR branch_id = $1::uuid) AND {} GROUP BY 1",
            this_year("starts_at")
        ),
    )
    .await?;
    let registrations = number(
        db,
        branch,
        "SELECT COUNT(*)::float8
         FROM lead_event_registrations r
         JOIN events e ON e.id = r.event_id
         WHERE ($1::text IS NULL OR e.branch_id = $1::uuid)",
    )
    .await?;
    let sources = group_values(
        "sources",
        labels(
            db,
            branch,
            "SELECT COALESCE(s.name, 'Unknown') AS label, COUNT(*)::float8 AS value
             FROM leads l
             LEFT JOIN lead_sources s ON s.id = l.source_id
             WHERE ($1::text IS NULL OR l.branch_id = $1::uuid)
             GROUP BY 1
             ORDER BY value DESC",
        )
        .await?,
    );
    let source_months = group_months(
        "source-months",
        label_months(
            db,
            branch,
            &format!(
                "SELECT COALESCE(s.name, 'Unknown') AS label,
                        EXTRACT(MONTH FROM l.created_at)::int AS month,
                        COUNT(*)::float8 AS value
                 FROM leads l LEFT JOIN lead_sources s ON s.id = l.source_id
                 WHERE ($1::text IS NULL OR l.branch_id = $1::uuid) AND {}
                 GROUP BY 1, 2",
                this_year("l.created_at")
            ),
        )
        .await?,
    );
    let marketers = group_values(
        "marketers",
        labels(
            db,
            branch,
            "SELECT trim(u.first_name || ' ' || u.last_name) AS label,
                    COUNT(DISTINCT l.id)::float8 AS value
             FROM staff_users u
             JOIN staff_assignments a ON a.staff_id = u.id
             JOIN roles r ON r.id = a.role_id
             LEFT JOIN leads l
               ON l.created_by = u.id
              AND ($1::text IS NULL OR l.branch_id = $1::uuid)
             WHERE ($1::text IS NULL OR a.branch_id = $1::uuid)
               AND (r.code IN ('marketing_officer', 'marketing_manager') OR l.id IS NOT NULL)
             GROUP BY u.id, u.first_name, u.last_name
             ORDER BY value DESC, label ASC",
        )
        .await?,
    );
    let qualified_marketers = group_values(
        "qualified-marketers",
        labels(
            db,
            branch,
            "SELECT trim(u.first_name || ' ' || u.last_name) AS label,
                    COUNT(DISTINCT l.id)::float8 AS value
             FROM staff_users u
             JOIN staff_assignments a ON a.staff_id = u.id
             JOIN roles r ON r.id = a.role_id
             LEFT JOIN leads l
               ON l.created_by = u.id
              AND l.status IN ('qualified', 'converted')
              AND ($1::text IS NULL OR l.branch_id = $1::uuid)
             WHERE ($1::text IS NULL OR a.branch_id = $1::uuid)
               AND (r.code IN ('marketing_officer', 'marketing_manager') OR l.id IS NOT NULL)
             GROUP BY u.id, u.first_name, u.last_name
             ORDER BY value DESC, label ASC",
        )
        .await?,
    );
    let recent = leads(
        db,
        branch,
        "SELECT trim(l.first_name || ' ' || l.last_name) AS name,
                COALESCE(st.name, l.status) AS interest,
                COALESCE(s.name, 'Unknown') AS source,
                COALESCE(trim(u.first_name || ' ' || u.last_name), 'Unassigned') AS owner,
                to_char(l.created_at, 'YYYY-MM-DD') AS received,
                l.status
         FROM leads l
         LEFT JOIN lead_sources s ON s.id = l.source_id
         LEFT JOIN stages st ON st.id = l.stage_id
         LEFT JOIN staff_users u ON u.id = l.assigned_to
         WHERE ($1::text IS NULL OR l.branch_id = $1::uuid)
         ORDER BY l.created_at DESC
         LIMIT 10",
    )
    .await?;
    let lead_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM leads WHERE {BRANCH_LEAD}"),
    )
    .await?;
    let event_count = number(
        db,
        branch,
        "SELECT COUNT(*)::float8 FROM events WHERE ($1::text IS NULL OR branch_id = $1::uuid)",
    )
    .await?;
    let fsw_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM leads WHERE is_fsw AND {BRANCH_LEAD}"),
    )
    .await?;
    let walk_in_count = number(
        db,
        branch,
        "SELECT COUNT(*)::float8
         FROM leads l
         JOIN lead_sources s ON s.id = l.source_id
         WHERE s.name = 'Walk-in'
           AND ($1::text IS NULL OR l.branch_id = $1::uuid)",
    )
    .await?;
    let website_count = number(
        db,
        branch,
        "SELECT COUNT(*)::float8
         FROM leads l
         JOIN lead_sources s ON s.id = l.source_id
         WHERE s.name = 'Website'
           AND ($1::text IS NULL OR l.branch_id = $1::uuid)",
    )
    .await?;
    let mut ranks = Vec::new();
    for item in &sources.items {
        ranks.push(DashRank {
            label: item.name.clone(),
            value: count_text(item.value),
        });
    }
    ranks.truncate(5);
    Ok(Dashboard {
        cards: vec![
            card("leads-generated", "Leads Generated", count_text(generated.current), generated.current, generated.previous, lead_points),
            card("fsw-leads", "FSW Leads", count_text(fsw.current), fsw.current, fsw.previous, fsw_points),
            card("events", "Events", count_text(events.current), events.current, events.previous, event_points),
            card("registrations", "Registrations", count_text(registrations), registrations, 0.0, vec![0.0; 12]),
        ],
        series: Vec::new(),
        groups: vec![sources, source_months, marketers, qualified_marketers],
        leads: recent,
        people: Vec::new(),
        activity: Vec::new(),
        logs: Vec::new(),
        ranks,
        links: vec![
            link("Leads", lead_count, "Add, update, assign, notes, reassignment history, duplicates, and import or export."),
            link("Events", event_count, &format!("{registrations:.0} lead registrations")),
            link("FSW leads", fsw_count, "FSW leads management."),
            link("Web forms", website_count, "Capture a lead into the lead list."),
            link("Walk-in", walk_in_count, "Register a walk-in into the lead list."),
        ],
    })
}

async fn read_finance(db: &PgPool, branch: Option<&str>) -> async_graphql::Result<Dashboard> {
    let paid = succeeded_payments(db, branch).await?;
    let outstanding = number(
        db,
        branch,
        &format!(
            "SELECT COALESCE(SUM(GREATEST(i.total_minor - COALESCE(paid.amount, 0), 0)), 0)::float8 / 100.0
             FROM invoices i
             JOIN clients c ON c.id = i.client_id
             LEFT JOIN (
               SELECT p.invoice_id,
                      SUM(
                        CASE
                          WHEN p.status = 'succeeded' THEN p.amount_minor
                          WHEN p.status = 'partially_refunded' THEN GREATEST(
                            p.amount_minor - COALESCE((
                              SELECT SUM(r.amount_minor)
                              FROM refunds r
                              WHERE r.payment_id = p.id AND r.status = 'succeeded'
                            ), 0),
                            0
                          )
                          ELSE 0
                        END
                      ) AS amount
               FROM payments p
               WHERE p.invoice_id IS NOT NULL
               GROUP BY p.invoice_id
             ) paid ON paid.invoice_id = i.id
             WHERE i.status IN ('issued','partially_paid') AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let refunds = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM refunds r
             JOIN payments p ON p.id = r.payment_id
             JOIN clients c ON c.id = p.client_id
             WHERE r.status = 'succeeded' AND {BRANCH_CLIENT}",
            month_pair("r.created_at", "SUM(r.amount_minor)::float8 / 100.0")
        ),
    )
    .await?;
    let refund_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM r.created_at)::int AS month,
                    COALESCE(SUM(r.amount_minor), 0)::float8 / 100.0 AS value
             FROM refunds r
             JOIN payments p ON p.id = r.payment_id
             JOIN clients c ON c.id = p.client_id
             WHERE r.status = 'succeeded' AND {BRANCH_CLIENT} AND {}
             GROUP BY 1",
            this_year("r.created_at")
        ),
    )
    .await?;
    let renewals = number(
        db,
        branch,
        &format!(
            "SELECT COUNT(*)::float8 FROM contracts k
             JOIN clients c ON c.id = k.client_id
             WHERE k.status IN ('signed','active')
               AND k.expires_on IS NOT NULL
               AND k.expires_on <= CURRENT_DATE + 90
               AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let currencies = group_values(
        "currencies",
        labels(
            db,
            branch,
            "SELECT trim(p.currency) AS label,
                    COALESCE(SUM(p.amount_minor), 0)::float8 / 100.0 AS value
             FROM payments p
             JOIN clients c ON c.id = p.client_id
             WHERE p.status = 'succeeded' AND ($1::text IS NULL OR c.branch_id = $1::uuid)
             GROUP BY 1
             ORDER BY value DESC",
        )
        .await?,
    );
    let recent = activity(
        db,
        branch,
        "SELECT trim(c.first_name || ' ' || c.last_name) AS client,
                COALESCE(pr.proposal_no, 'Payment') AS service,
                trim(p.currency) AS method,
                '' AS owner,
                p.amount_minor::float8 / 100.0 AS amount,
                to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS \"date\",
                CASE WHEN p.status = 'succeeded' THEN 'paid' WHEN p.status IN ('refunded','partially_refunded') THEN 'refunded' ELSE 'pending' END AS status
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         LEFT JOIN proposals pr ON pr.id = p.proposal_id
         WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
         ORDER BY COALESCE(p.received_at, p.created_at) DESC
         LIMIT 8",
    )
    .await?;
    let client_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM clients c WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let payment_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM payments p JOIN clients c ON c.id = p.client_id WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let contract_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM contracts k JOIN clients c ON c.id = k.client_id WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let invoice_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM invoices i JOIN clients c ON c.id = i.client_id WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let collected_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM payments p JOIN clients c ON c.id = p.client_id WHERE p.status = 'succeeded' AND {BRANCH_CLIENT}"),
    )
    .await?;
    let mut ranks = Vec::new();
    for item in &currencies.items {
        ranks.push(DashRank {
            label: item.name.clone(),
            value: money_text(item.value),
        });
    }
    Ok(Dashboard {
        cards: vec![
            card(
                "collected",
                "Collected",
                money_text(paid.total_current),
                paid.total_current,
                paid.total_previous,
                paid.totals.clone(),
            ),
            card(
                "outstanding",
                "Outstanding",
                money_text(outstanding),
                outstanding,
                0.0,
                vec![outstanding; 12],
            ),
            card(
                "refunds",
                "Refunds",
                money_text(refunds.current),
                refunds.current,
                refunds.previous,
                refund_points,
            ),
            card(
                "expiring",
                "Renewals",
                count_text(renewals),
                renewals,
                0.0,
                vec![renewals; 12],
            ),
        ],
        series: vec![DashSeries {
            name: "collected".into(),
            points: paid.totals.clone(),
        }],
        groups: vec![currencies],
        leads: Vec::new(),
        people: Vec::new(),
        activity: recent,
        logs: Vec::new(),
        ranks: ranks.clone(),
        links: vec![
            link(
                "Client lookup",
                client_count,
                "Find a client before recording a payment or contract.",
            ),
            link(
                "Payments",
                payment_count,
                "Payments for confirmed proposals.",
            ),
            link(
                "Contracts",
                contract_count,
                "Initial consultation, education services, generic services, and retainer.",
            ),
            link(
                "Invoices",
                invoice_count,
                "Partial payments, refunds, reminders, and direct payment.",
            ),
            link("Renewals", renewals, "Contract renewals and expiry alerts."),
            link(
                "Revenue",
                collected_count,
                "Collected payments, kept in the currency they were recorded in.",
            ),
        ],
    })
}

async fn read_documentation(db: &PgPool, branch: Option<&str>) -> async_graphql::Result<Dashboard> {
    let stored = pair(
        db,
        branch,
        &format!(
            "SELECT {} FROM client_documents d JOIN clients c ON c.id = d.client_id
             WHERE d.status = 'stored' AND {BRANCH_CLIENT}",
            month_pair("d.created_at", "COUNT(*)::float8")
        ),
    )
    .await?;
    let stored_points = months(
        db,
        branch,
        &format!(
            "SELECT EXTRACT(MONTH FROM d.created_at)::int AS month, COUNT(*)::float8 AS value
             FROM client_documents d JOIN clients c ON c.id = d.client_id
             WHERE d.status = 'stored' AND {BRANCH_CLIENT} AND {}
             GROUP BY 1",
            this_year("d.created_at")
        ),
    )
    .await?;
    let pending = number(
        db,
        branch,
        &format!(
            "SELECT COUNT(*)::float8 FROM client_documents d JOIN clients c ON c.id = d.client_id
             WHERE d.status = 'uploading' AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let failed = number(
        db,
        branch,
        &format!(
            "SELECT COUNT(*)::float8 FROM client_documents d JOIN clients c ON c.id = d.client_id
             WHERE d.status = 'failed' AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let expiring = number(
        db,
        branch,
        &format!(
            "SELECT COUNT(*)::float8 FROM client_documents d JOIN clients c ON c.id = d.client_id
             WHERE d.expires_on IS NOT NULL AND d.expires_on <= CURRENT_DATE + 90 AND {BRANCH_CLIENT}"
        ),
    )
    .await?;
    let by_type = group_values(
        "doc-types",
        labels(
            db,
            branch,
            "SELECT dt.name AS label, COUNT(*)::float8 AS value
             FROM client_documents d
             JOIN clients c ON c.id = d.client_id
             JOIN document_types dt ON dt.id = d.document_type_id
             WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
             GROUP BY 1
             ORDER BY value DESC",
        )
        .await?,
    );
    let by_status = group_values(
        "doc-status",
        labels(
            db,
            branch,
            "SELECT d.status AS label, COUNT(*)::float8 AS value
             FROM client_documents d
             JOIN clients c ON c.id = d.client_id
             WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
             GROUP BY 1",
        )
        .await?,
    );
    let officers = people(
        db,
        "officer",
        branch,
        "SELECT trim(u.first_name || ' ' || u.last_name) AS name,
                'Documentation' AS label,
                0::float8 AS amount,
                COUNT(*)::int AS count
         FROM clients c
         JOIN staff_users u ON u.id = c.case_officer_id
         WHERE c.status IN ('active','on_hold') AND ($1::text IS NULL OR c.branch_id = $1::uuid)
         GROUP BY u.id, u.first_name, u.last_name
         ORDER BY count DESC
         LIMIT 10",
    )
    .await?;
    let attention = activity(
        db,
        branch,
        "SELECT trim(c.first_name || ' ' || c.last_name) AS client,
                dt.name AS service,
                COALESCE(st.name, c.status) AS method,
                COALESCE(trim(u.first_name || ' ' || u.last_name), 'Unassigned') AS owner,
                EXTRACT(DAY FROM now() - d.created_at)::float8 AS amount,
                COALESCE(to_char(d.expires_on, 'YYYY-MM-DD'), '') AS \"date\",
                CASE
                  WHEN d.expires_on < CURRENT_DATE THEN 'overdue'
                  WHEN d.expires_on <= CURRENT_DATE + 30 THEN 'due_soon'
                  ELSE 'waiting'
                END AS status
         FROM client_documents d
         JOIN clients c ON c.id = d.client_id
         JOIN document_types dt ON dt.id = d.document_type_id
         LEFT JOIN stages st ON st.id = c.stage_id
         LEFT JOIN staff_users u ON u.id = c.case_officer_id
         WHERE ($1::text IS NULL OR c.branch_id = $1::uuid)
           AND (d.status <> 'stored' OR (d.expires_on IS NOT NULL AND d.expires_on <= CURRENT_DATE + 90))
         ORDER BY d.expires_on NULLS LAST
         LIMIT 10",
    )
    .await?;
    let client_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM clients c WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let doc_count = number(
        db,
        branch,
        &format!("SELECT COUNT(*)::float8 FROM client_documents d JOIN clients c ON c.id = d.client_id WHERE {BRANCH_CLIENT}"),
    )
    .await?;
    let mut ranks = Vec::new();
    for item in by_type.items.iter().take(5) {
        ranks.push(DashRank {
            label: item.name.clone(),
            value: count_text(item.value),
        });
    }
    Ok(Dashboard {
        cards: vec![
            card(
                "documents-received",
                "Documents Received",
                count_text(stored.current),
                stored.current,
                stored.previous,
                stored_points,
            ),
            card(
                "pending-uploads",
                "Pending Uploads",
                count_text(pending),
                pending,
                0.0,
                vec![pending; 12],
            ),
            card(
                "expiring-documents",
                "Expiring",
                count_text(expiring),
                expiring,
                0.0,
                vec![expiring; 12],
            ),
            card(
                "failed-uploads",
                "Failed Uploads",
                count_text(failed),
                failed,
                0.0,
                vec![failed; 12],
            ),
        ],
        series: Vec::new(),
        groups: vec![by_type, by_status],
        leads: Vec::new(),
        people: officers,
        activity: attention,
        logs: Vec::new(),
        ranks,
        links: vec![
            link(
                "Clients",
                client_count,
                "Assign officers, and look up clients, proposals, and contracts.",
            ),
            link(
                "Documents",
                doc_count,
                "Upload, watermarked download, and access log.",
            ),
            link(
                "Stages",
                client_count,
                "Client progress from intake through completion.",
            ),
            link(
                "Reminders",
                expiring,
                "Documents with an expiry date inside 90 days.",
            ),
        ],
    })
}

async fn read_system(db: &PgPool) -> async_graphql::Result<Dashboard> {
    let branch = None;
    let snapshot = latest_metric(db).await?;
    let success_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(success_rate)::float8 AS value
         FROM system_metrics WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE) GROUP BY 1",
    )
    .await?;
    let queue_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(queued_requests)::float8 AS value
         FROM system_metrics WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE) GROUP BY 1",
    )
    .await?;
    let pending_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(pending_requests)::float8 AS value
         FROM system_metrics WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE) GROUP BY 1",
    )
    .await?;
    let request_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM captured_at)::int AS month, AVG(requests_per_second)::float8 AS value
         FROM system_metrics WHERE captured_at >= date_trunc('year', now()) AND ($1::text IS NULL OR TRUE) GROUP BY 1",
    )
    .await?;
    let error_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
         FROM error_reports
         WHERE severity IN ('error','critical') AND created_at >= date_trunc('year', now())
           AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let warn_points = months(
        db,
        branch,
        "SELECT EXTRACT(MONTH FROM created_at)::int AS month, COUNT(*)::float8 AS value
         FROM error_reports
         WHERE severity = 'warning' AND created_at >= date_trunc('year', now())
           AND ($1::text IS NULL OR TRUE)
         GROUP BY 1",
    )
    .await?;
    let error_pair = pair(
        db,
        branch,
        "SELECT COUNT(*) FILTER (WHERE created_at >= date_trunc('month', now()) AND severity IN ('error','critical'))::float8 AS current,
                COUNT(*) FILTER (
                  WHERE created_at >= date_trunc('month', now()) - interval '1 month'
                    AND created_at < date_trunc('month', now())
                    AND severity IN ('error','critical')
                )::float8 AS previous
         FROM error_reports
         WHERE ($1::text IS NULL OR TRUE)",
    )
    .await?;
    let success_pair = pair(
        db,
        branch,
        "SELECT COALESCE(AVG(success_rate) FILTER (WHERE captured_at >= date_trunc('month', now())), 0)::float8 AS current,
                COALESCE(AVG(success_rate) FILTER (
                  WHERE captured_at >= date_trunc('month', now()) - interval '1 month'
                    AND captured_at < date_trunc('month', now())
                ), 0)::float8 AS previous
         FROM system_metrics
         WHERE ($1::text IS NULL OR TRUE)",
    )
    .await?;
    let queue_pair = pair(
        db,
        branch,
        "SELECT COALESCE(AVG(queued_requests) FILTER (WHERE captured_at >= date_trunc('month', now())), 0)::float8 AS current,
                COALESCE(AVG(queued_requests) FILTER (
                  WHERE captured_at >= date_trunc('month', now()) - interval '1 month'
                    AND captured_at < date_trunc('month', now())
                ), 0)::float8 AS previous
         FROM system_metrics
         WHERE ($1::text IS NULL OR TRUE)",
    )
    .await?;
    let rate_pair = pair(
        db,
        branch,
        "SELECT COALESCE(AVG(requests_per_second) FILTER (WHERE captured_at >= date_trunc('month', now())), 0)::float8 AS current,
                COALESCE(AVG(requests_per_second) FILTER (
                  WHERE captured_at >= date_trunc('month', now()) - interval '1 month'
                    AND captured_at < date_trunc('month', now())
                ), 0)::float8 AS previous
         FROM system_metrics
         WHERE ($1::text IS NULL OR TRUE)",
    )
    .await?;
    let hotspots = group_values(
        "hotspots",
        labels(
            db,
            branch,
            "SELECT COALESCE(NULLIF(route, ''), source) AS label, COUNT(*)::float8 AS value
             FROM error_reports
             WHERE ($1::text IS NULL OR TRUE)
             GROUP BY 1
             ORDER BY value DESC
             LIMIT 8",
        )
        .await?,
    );
    let log_rows = logs(db).await?;
    Ok(Dashboard {
        cards: vec![
            card(
                "uptime",
                "Uptime",
                rate_text(snapshot.success_rate),
                success_pair.current,
                success_pair.previous,
                success_points.clone(),
            ),
            card(
                "api-latency",
                "Queue Depth",
                count_text(snapshot.queued_requests),
                queue_pair.current,
                queue_pair.previous,
                queue_points.clone(),
            ),
            card(
                "errors",
                "Errors",
                count_text(error_pair.current),
                error_pair.current,
                error_pair.previous,
                error_points.clone(),
            ),
            card(
                "retries",
                "Request Rate",
                format!("{:.1}", snapshot.requests_per_second),
                rate_pair.current,
                rate_pair.previous,
                request_points.clone(),
            ),
        ],
        series: vec![
            DashSeries {
                name: "uptime".into(),
                points: success_points,
            },
            DashSeries {
                name: "queue".into(),
                points: queue_points,
            },
            DashSeries {
                name: "pending".into(),
                points: pending_points,
            },
            DashSeries {
                name: "requests".into(),
                points: request_points,
            },
            DashSeries {
                name: "errors".into(),
                points: error_points,
            },
            DashSeries {
                name: "warnings".into(),
                points: warn_points,
            },
        ],
        groups: vec![
            hotspots,
            group_values(
                "health",
                vec![
                    LabelValue {
                        label: "Success".into(),
                        value: snapshot.success_rate,
                    },
                    LabelValue {
                        label: "Errors".into(),
                        value: snapshot.error_rate,
                    },
                ],
            ),
        ],
        leads: Vec::new(),
        people: Vec::new(),
        activity: Vec::new(),
        logs: log_rows,
        ranks: Vec::new(),
        links: Vec::new(),
    })
}
