//! SQLx queries moved out of the application layer.

pub async fn calendar_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM staff_assignments a
          JOIN roles r ON r.id = a.role_id
          WHERE a.staff_id = $1::uuid AND r.code = 'case_officer'
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn calendar_2<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
        FROM case_officer_effective_slots($2::date, $3::date) s
        WHERE s.staff_id = $1::uuid
        ORDER BY s.slot_on, s.starts_at
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_3<'e, 'q, E, O>(
    __exec: E,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(__exec)
    .await
}

pub async fn calendar_4<'e, 'q, E, O>(
    __exec: E,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(__exec)
    .await
}

pub async fn calendar_5<'e, 'q, E, O>(
    __exec: E,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(__exec)
    .await
}

pub async fn calendar_6<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        SELECT to_char(s.starts_at, 'HH24:MI')
        FROM case_officer_effective_slots($2::date, $2::date) s
        WHERE s.staff_id = $1::uuid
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
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_7<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "DELETE FROM case_officer_schedule_slots WHERE staff_id = $1::uuid AND slot_on >= $2::date",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn calendar_8<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "INSERT INTO case_officer_schedule_slots (staff_id, slot_on, starts_at) VALUES ($1::uuid, $2::date, $3::time)",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn calendar_9<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        SELECT r.code
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_10<'e, 'q, E, O>(
    __exec: E,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Manila')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(__exec)
    .await
}

pub async fn calendar_11<'e, 'q, E, O>(
    __exec: E,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT id::text FROM branches")
            .fetch_all(__exec)
            .await
}

pub async fn calendar_12<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
            "SELECT DISTINCT branch_id::text FROM staff_assignments WHERE staff_id = $1::uuid",
        )
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn calendar_13<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
               (SELECT count(*) FROM clients c WHERE c.case_officer_id = u.id) AS clients,
               (SELECT count(*) FROM lead_engagements e
                  JOIN leads l ON l.id = e.lead_id
                 WHERE l.assigned_to = u.id) AS engagements,
               (SELECT count(*) FROM calendar_events ce
                  JOIN leads l ON l.id = ce.related_id AND ce.related_type = 'lead'
                 WHERE ce.owner_id = u.id AND ce.kind = 'follow_up'
                   AND l.status NOT IN ('converted', 'lost')) AS follow_ups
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
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_14<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT s.staff_id::text AS staff_id,
               to_char(s.slot_on, 'YYYY-MM-DD') AS date,
               to_char(s.starts_at, 'HH24:MI') AS start,
               (placed.id IS NOT NULL) AS booked,
               COALESCE(placed.id::text, '') AS lead_id,
               COALESCE(placed.name, '') AS lead_name,
               COALESCE(placed.status, '') AS lead_status,
               COALESCE(placed.flagged, FALSE) AS deadline_flagged
        FROM case_officer_effective_slots($2::date, $3::date) s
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
        ORDER BY s.slot_on, s.starts_at
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_15<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT DISTINCT staff_id::text AS staff_id,
               to_char(absent_on, 'YYYY-MM-DD') AS date
        FROM staff_absences
        WHERE staff_id::text = ANY($1)
          AND absent_on BETWEEN $2::date AND $3::date
        ORDER BY date
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_16<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_17<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        SELECT count(*) FROM leads
        WHERE assigned_to IS NULL
          AND status NOT IN ('converted', 'lost')
          AND branch_id::text = ANY($1)
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn calendar_18<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT count(*) FROM proposals WHERE status = 'pending_approval' AND branch_id::text = ANY($1)",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn calendar_19<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_20<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_all(__exec)
    .await
}

pub async fn calendar_21<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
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
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn calendar_22<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO staff_absences (staff_id, absent_on, created_by)
        VALUES ($1::uuid, $2::date, $3::uuid)
        ON CONFLICT (staff_id, absent_on) DO NOTHING
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn calendar_23<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM staff_absences WHERE staff_id = $1::uuid AND absent_on = $2::date")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn calendar_24<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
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
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn calendar_25<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

/// Replace this officer's repeating schedule from `date` forward.
/// Later versions of the same officer are removed so the new schedule
/// continues every day with no end date. Other officers are not touched.
pub async fn replace_schedule_version<'e, E>(
    __exec: E,
    staff: &str,
    date: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "DELETE FROM case_officer_schedule_versions WHERE staff_id = $1::uuid AND effective_from >= $2::date",
    )
    .bind(staff)
    .bind(date)
    .execute(__exec)
    .await
}

pub async fn insert_schedule_version<'e, E>(
    __exec: E,
    staff: &str,
    date: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO case_officer_schedule_versions (staff_id, effective_from) VALUES ($1::uuid, $2::date)",
    )
    .bind(staff)
    .bind(date)
    .execute(__exec)
    .await
}

pub async fn insert_template_slot<'e, E>(
    __exec: E,
    staff: &str,
    date: &str,
    start: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO case_officer_schedule_template_slots (staff_id, effective_from, starts_at) VALUES ($1::uuid, $2::date, $3::time)",
    )
    .bind(staff)
    .bind(date)
    .bind(start)
    .execute(__exec)
    .await
}

pub async fn remember_opened_start<'e, E>(
    __exec: E,
    staff: &str,
    start: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO case_officer_schedule_opened_starts (staff_id, starts_at) VALUES ($1::uuid, $2::time) ON CONFLICT DO NOTHING",
    )
    .bind(staff)
    .bind(start)
    .execute(__exec)
    .await
}

/// Lead engagements recorded on leads in the manager's branches.
pub async fn team_engagements<'e, E>(__exec: E, branches: &[String]) -> Result<i64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query_scalar(
        r#"
        SELECT count(*)
        FROM lead_engagements e
        JOIN leads l ON l.id = e.lead_id
        WHERE l.branch_id::text = ANY($1)
        "#,
    )
    .bind(branches)
    .fetch_one(__exec)
    .await
}

/// Follow-ups: the follow-up calendar block of each lead still open in the
/// manager's branches.
pub async fn team_follow_ups<'e, E>(__exec: E, branches: &[String]) -> Result<i64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query_scalar(
        r#"
        SELECT count(*)
        FROM calendar_events ce
        JOIN leads l ON l.id = ce.related_id AND ce.related_type = 'lead'
        WHERE ce.kind = 'follow_up'
          AND l.status NOT IN ('converted', 'lost')
          AND l.branch_id::text = ANY($1)
        "#,
    )
    .bind(branches)
    .fetch_one(__exec)
    .await
}
