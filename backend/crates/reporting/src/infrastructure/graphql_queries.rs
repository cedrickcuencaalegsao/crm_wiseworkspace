//! SQLx queries moved out of the application layer.
use crate::application::graphql::MetricSnapshot;

pub async fn graphql_1<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM leads
         WHERE branch_id = $1::uuid
           AND status = 'new'
           AND ($2::bool OR assigned_to = $3::uuid OR created_by = $3::uuid)",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_one(__exec)
    .await
}

pub async fn graphql_2<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, O>(
    __exec: E, c0: &str, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P5: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P6: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .bind(p5)
        .bind(p6)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_3<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
    __exec: E, c0: &str, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P5: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .bind(p5)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_4<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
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
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn graphql_5<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_6<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn graphql_7<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn graphql_8<'e, 'q, E, O>(
    __exec: E, c0: &str,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .fetch_one(__exec)
        .await
}

pub async fn graphql_9<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_10<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_11<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_12<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_13<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(c0.to_owned()))
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn graphql_14<'e, 'q, E, O>(
    __exec: E,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT EXTRACT(YEAR FROM now())::int AS year, EXTRACT(MONTH FROM now())::int AS month",
    )
    .fetch_one(__exec)
    .await
}

pub async fn graphql_15<'e, 'q, E, P0, O>(
    __exec: E, branch_client: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT p.method AS label,
                EXTRACT(YEAR FROM COALESCE(p.received_at, p.created_at))::int AS year,
                EXTRACT(MONTH FROM COALESCE(p.received_at, p.created_at))::int AS month,
                COALESCE(SUM(p.amount_minor), 0)::float8 / 100.0 AS value,
                COUNT(*)::bigint AS rows
         FROM payments p
         JOIN clients c ON c.id = p.client_id
         WHERE p.status = 'succeeded' AND {branch_client}
         GROUP BY 1, 2, 3"
    )))
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn graphql_16<'e, 'q, E>(
    __exec: E,
) -> Result<Option<MetricSnapshot>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query_as::<_, MetricSnapshot>(
        "SELECT success_rate::float8 AS success_rate,
                error_rate::float8 AS error_rate,
                queued_requests::float8 AS queued_requests,
                pending_requests::float8 AS pending_requests,
                requests_per_second::float8 AS requests_per_second
         FROM system_metrics
         ORDER BY captured_at DESC
         LIMIT 1",
    )
    .fetch_optional(__exec)
    .await
}

pub async fn graphql_17<'e, 'q, E, O>(
    __exec: E,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SS') AS time,
                CASE severity WHEN 'warning' THEN 'warn' WHEN 'critical' THEN 'error' ELSE severity END AS level,
                source AS service,
                message
         FROM error_reports
         ORDER BY created_at DESC
         LIMIT 12",
    )
    .fetch_all(__exec)
    .await
}

pub async fn graphql_18<'e, 'q, E, P0, O>(
    __exec: E, branch_lead: &str, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT EXTRACT(MONTH FROM created_at)::int AS month,
                COUNT(*) FILTER (WHERE status = 'converted')::float8 AS won,
                COUNT(*)::float8 AS total
         FROM leads
         WHERE {branch_lead} AND {}
         GROUP BY 1",
        this_year("created_at")
    )))
    .bind(p0)
    .fetch_all(__exec)
    .await
}

// SQL text moved out of the upper layers.
/// Filter conditions shared by the board rows and the board totals.
/// $4 search, $5 officer id, $6 chip.
pub(crate) const BOARD_FILTER_SQL: &str = "
    AND ($4 = ''
         OR position($4 in lower(l.first_name || ' ' || l.last_name)) > 0
         OR position($4 in lower(COALESCE(src.name, ''))) > 0)
    AND ($5 = '' OR l.assigned_to::text = $5)
    AND ($6 <> 'unassigned' OR l.assigned_to IS NULL)
    AND ($6 <> 'fsw' OR l.is_fsw)
    AND ($6 <> 'score' OR l.rank_score >= 70)";

pub(crate) const BRANCH_LEAD: &str = "($1::text IS NULL OR branch_id = $1::uuid)";

pub(crate) const BRANCH_CLIENT: &str = "($1::text IS NULL OR c.branch_id = $1::uuid)";

pub(crate) const BRANCH_PROPOSAL: &str = "($1::text IS NULL OR p.branch_id = $1::uuid)";

// SQL text moved out of the upper layers.
pub fn this_year(column: &str) -> String {
    format!("{column} >= date_trunc('year', now()) AND {column} < date_trunc('year', now()) + interval '1 year'")
}

pub fn month_pair(column: &str, expr: &str) -> String {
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
