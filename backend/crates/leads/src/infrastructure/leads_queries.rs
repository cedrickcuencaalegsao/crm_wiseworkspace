//! SQLx queries moved out of the application layer.

pub async fn leads_1<'e, 'q, E, P0, O>(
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
            WHERE a.staff_id = $1::uuid
              AND r.code IN ('case_officer', 'sales_manager', 'admin')
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn leads_2<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT lead_no, first_name, last_name FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_3<'e, 'q, E, P0, P1, O>(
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
        "SELECT status = 'converted' FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn leads_4<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn leads_5<'e, 'q, E, P0, P1, O>(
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
        SELECT DISTINCT a.staff_id::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.branch_id = $1::uuid
          AND r.code::text = ANY($2)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_6<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT DISTINCT ON (a.staff_id)
               a.staff_id::text,
               r.code::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.branch_id = $1::uuid
          AND r.code::text IN ('admin', 'sales_manager', 'marketing_manager')
        ORDER BY a.staff_id,
                 CASE r.code::text
                   WHEN 'admin' THEN 0
                   WHEN 'sales_manager' THEN 1
                   ELSE 2
                 END
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn leads_7<'e, 'q, E, P0, O>(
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
          SELECT 1 FROM countries
          WHERE is_active
            AND dial_code IS NOT NULL
            AND $1 LIKE dial_code || '%'
            AND length($1) > length(dial_code)
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn leads_8<'e, 'q, E, O>(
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

pub async fn leads_9<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        SELECT c.id::text
        FROM countries c
        WHERE c.id = $1::uuid
          AND c.is_active
          AND c.is_destination
          AND (NOT $2 OR EXISTS (
                SELECT 1 FROM schools s WHERE s.country_id = c.id AND s.is_active))
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_10<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT id::text FROM partner_institutions WHERE id = $1::uuid AND is_active",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_11<'e, 'q, E, O>(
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

pub async fn leads_12<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('lead_distribution:' || $1::text))")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn leads_13<'e, 'q, E>(
    __exec: E,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('leads_lead_no'))")
        .execute(__exec)
        .await
}

pub async fn leads_14<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14, P15, P16, P17, P18, P19, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8, p9: P9, p10: P10, p11: P11, p12: P12, p13: P13, p14: P14, p15: P15, p16: P16, p17: P17, p18: P18, p19: P19,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P5: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P6: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P7: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P8: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P9: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P10: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P11: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P12: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P13: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P14: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P15: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P16: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P17: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P18: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P19: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(lead_no FROM '([0-9]+)$') AS bigint)), 0) + 1 AS n
          FROM leads
          WHERE lead_no ~ '^LD-[0-9]{4}-[0-9]+$'
        )
        INSERT INTO leads (
          branch_id, lead_no, first_name, last_name, email, phone,
          source_id, interest, stage_id, status, is_fsw, rank_score, assigned_to, created_by,
          partner_institution_id,
          middle_name, home_address, home_latitude, home_longitude,
          inquiry_type, inquiry_other, destination_country_id,
          date_of_birth, social_media
        )
        SELECT $1::uuid,
               'LD-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(7, length(next_no.n::text)), '0'),
               $2, $3, $4, $5,
               $6::uuid, $7,
               (SELECT id FROM stages WHERE scope = 'lead' AND code = 'new'),
               'new', $8, 0, $9::uuid, $10::uuid, $11::uuid,
               $12, $13, $14, $15, $16, $17, $18::uuid,
               $19::date, $20::jsonb
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .bind(p5)
    .bind(p6)
    .bind(p7)
    .bind(p8)
    .bind(p9)
    .bind(p10)
    .bind(p11)
    .bind(p12)
    .bind(p13)
    .bind(p14)
    .bind(p15)
    .bind(p16)
    .bind(p17)
    .bind(p18)
    .bind(p19)
    .fetch_one(__exec)
    .await
}

pub async fn leads_15<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "INSERT INTO lead_event_registrations (lead_id, event_id) VALUES ($1::uuid, $2::uuid)",
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn leads_16<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT
          EXISTS (
            SELECT 1
            FROM leads
            WHERE ($3::uuid IS NULL OR id <> $3::uuid)
              AND $1::text <> ''
              AND email IS NOT NULL
              AND btrim(email::text) <> ''
              AND lower(btrim(email::text)) = lower(btrim($1))
          ) AS email_taken,
          EXISTS (
            SELECT 1
            FROM leads
            WHERE ($3::uuid IS NULL OR id <> $3::uuid)
              AND regexp_replace(btrim($2), '[^0-9+]', '', 'g') <> ''
              AND phone IS NOT NULL
              AND btrim(phone) <> ''
              AND regexp_replace(btrim(phone), '[^0-9+]', '', 'g')
                = regexp_replace(btrim($2), '[^0-9+]', '', 'g')
          ) AS phone_taken
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_one(__exec)
    .await
}

pub async fn leads_17<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT id::text FROM lead_sources WHERE lower(name) = lower($1) AND is_active",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_18<'e, 'q, E, P0, P1, O>(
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
            AND r.code IN ('marketing_officer', 'case_officer', 'sales_manager')
        )
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn leads_19<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT id::text, code FROM stages WHERE scope = 'lead' AND name = $1")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn leads_20<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT source_id::text FROM leads WHERE id = $1::uuid")
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn leads_21<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT stage_id::text, status FROM leads WHERE id = $1::uuid")
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn leads_22<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS author,
               c.body,
               to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
        FROM lead_comments c
        JOIN leads l ON l.id = c.lead_id
        JOIN staff_users u ON u.id = c.author_id
        WHERE c.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY c.created_at DESC, c.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_23<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT COALESCE(trim(f.first_name || ' ' || f.last_name), '') AS from_name,
               COALESCE(trim(t.first_name || ' ' || t.last_name), '') AS to_name,
               COALESCE(a.reason, '') AS reason,
               COALESCE(trim(b.first_name || ' ' || b.last_name), '') AS assigned_by,
               to_char(a.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS assigned_at
        FROM lead_assignments a
        JOIN leads l ON l.id = a.lead_id
        JOIN staff_users t ON t.id = a.to_staff_id
        JOIN staff_users b ON b.id = a.assigned_by
        LEFT JOIN staff_users f ON f.id = a.from_staff_id
        WHERE a.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY a.assigned_at DESC, a.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_24<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS officer,
               to_char(s.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS starts_at,
               to_char(s.ends_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS ends_at,
               COALESCE(s.location, '') AS location,
               s.status,
               COALESCE(s.notes, '') AS notes
        FROM lead_schedules s
        JOIN leads l ON l.id = s.lead_id
        JOIN staff_users u ON u.id = s.staff_id
        WHERE s.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY s.starts_at DESC, s.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_25<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT e.name,
               to_char(r.registered_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS registered_at,
               r.attended
        FROM lead_event_registrations r
        JOIN leads l ON l.id = r.lead_id
        JOIN events e ON e.id = r.event_id
        WHERE r.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY r.registered_at DESC, r.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_26<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT e.id::text AS id,
               e.kind,
               e.summary,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS staff,
               to_char(e.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS occurred_at
        FROM lead_engagements e
        JOIN leads l ON l.id = e.lead_id
        JOIN staff_users u ON u.id = e.staff_id
        WHERE e.lead_id = $1::uuid AND l.branch_id = $2::uuid
        ORDER BY e.occurred_at DESC, e.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_27<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT a.id::text AS id,
               COALESCE(a.meta->'changes'->'stage'->>'from', '') AS from_stage,
               COALESCE(a.meta->'changes'->'stage'->>'to', '') AS to_stage,
               COALESCE(a.meta->>'reason', '') AS reason,
               COALESCE(NULLIF(trim(u.first_name || ' ' || u.last_name), ''), 'System') AS changed_by,
               to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS changed_at
        FROM audit_logs a
        JOIN leads l ON l.id = a.entity_id
        LEFT JOIN staff_users u ON u.id = a.actor_id
        WHERE a.entity_type = 'lead'
          AND a.entity_id = $1::uuid
          AND l.branch_id = $2::uuid
          AND a.meta->'changes' ? 'stage'
        ORDER BY a.created_at DESC, a.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn leads_28<'e, 'q, E, P0, P1, O>(
    __exec: E, c0: &'static str, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(c0)
        .bind(p0)
        .bind(p1)
        .fetch_optional(__exec)
        .await
}

pub async fn leads_29<'e, 'q, E, P0, P1, O>(
    __exec: E, c0: &'static str, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(c0)
        .bind(p0)
        .bind(p1)
        .fetch_optional(__exec)
        .await
}

pub async fn leads_30<'e, 'q, E, P0, P1, P2, O>(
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
        "INSERT INTO lead_comments (lead_id, author_id, body) VALUES ($1::uuid, $2::uuid, $3) RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_one(__exec)
    .await
}

pub async fn leads_31<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE leads SET assigned_to = $1::uuid WHERE id = $2::uuid AND branch_id = $3::uuid",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn leads_32<'e, 'q, E, P0, P1, P2, P3, P4, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        INSERT INTO lead_assignments (lead_id, from_staff_id, to_staff_id, reason, assigned_by)
        VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5::uuid)
        RETURNING id::text
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .fetch_one(__exec)
    .await
}

pub async fn leads_33<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5,
) -> Result<Option<O>, sqlx::Error>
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
    sqlx::query_as(
        r#"
        WITH manila AS (
          SELECT timezone('Asia/Manila', now()) AS local_now
        ),
        picked AS (
          SELECT (
            date_trunc('day', local_now)
            + ((($1::int - EXTRACT(DOW FROM local_now)::int + 7) % 7) * INTERVAL '1 day')
            + $2::time
          ) AS start_local,
          local_now
          FROM manila
        ),
        next_start AS (
          SELECT CASE
            WHEN start_local <= local_now THEN start_local + INTERVAL '7 days'
            ELSE start_local
          END AS start_local
          FROM picked
        )
        INSERT INTO lead_schedules (lead_id, staff_id, starts_at, ends_at, notes)
        SELECT l.id,
               COALESCE(l.assigned_to, $3::uuid),
               start_local AT TIME ZONE 'Asia/Manila',
               (start_local + INTERVAL '1 hour') AT TIME ZONE 'Asia/Manila',
               $4
        FROM next_start
        JOIN leads l ON l.id = $5::uuid AND l.branch_id = $6::uuid
        RETURNING id::text,
                  to_char(starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .bind(p5)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_34<'e, 'q, E, P0, P1, P2, P3, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        INSERT INTO lead_engagements (lead_id, staff_id, kind, summary)
        VALUES ($1::uuid, $2::uuid, $3, $4)
        RETURNING id::text
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .fetch_one(__exec)
    .await
}

pub async fn leads_35<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT status FROM proposals WHERE lead_id = $1::uuid")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn leads_36<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        WITH next_no AS (
          SELECT GREATEST(
            COALESCE((
              SELECT MAX(CAST(substring(lead_no FROM '([0-9]+)$') AS bigint))
              FROM leads
              WHERE lead_no ~ '^LD-[0-9]{4}-[0-9]+$'
            ), 0),
            COALESCE((
              SELECT MAX(CAST(substring(payload->>'lead_no' FROM '([0-9]+)$') AS bigint))
              FROM archive_records
              WHERE source_table = 'leads'
                AND payload->>'lead_no' ~ '^LD-[0-9]{4}-[0-9]+$'
            ), 0)
          ) + 1 AS n
        )
        INSERT INTO clients (
          branch_id, client_no, lead_id, first_name, middle_name, last_name, email, phone,
          date_of_birth, nationality_country_id, residence_country_id, destination_country_id,
          preferred_language, timezone,
          stage_id, status, case_officer_id, created_by
        )
        SELECT l.branch_id,
               'CL-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               l.id,
               l.first_name,
               NULLIF(TRIM(l.middle_name), ''),
               l.last_name,
               NULLIF(l.email::text, '')::citext,
               NULLIF(l.phone, ''),
               l.date_of_birth,
               l.nationality_country_id,
               l.residence_country_id,
               l.destination_country_id,
               NULLIF(TRIM(l.preferred_language), ''),
               NULLIF(TRIM(l.timezone), ''),
               (SELECT id FROM stages WHERE scope = 'client' AND code = 'intake'),
               'active',
               l.assigned_to,
               $2::uuid
        FROM leads l
        CROSS JOIN next_no
        WHERE l.id = $1::uuid AND l.branch_id = $3::uuid
        RETURNING id::text, client_no
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_37<'e, 'q, E, P0, P1, O>(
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
        "SELECT COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END)
         FROM leads l
         LEFT JOIN stages st ON st.id = l.stage_id
         WHERE l.id = $1::uuid AND l.branch_id = $2::uuid",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn leads_38<'e, 'q, E, P0, P1, P2>(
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
        UPDATE leads
        SET status = 'converted',
            stage_id = (SELECT id FROM stages WHERE scope = 'lead' AND code = 'converted'),
            converted_client_id = $1::uuid
        WHERE id = $2::uuid AND branch_id = $3::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn leads_39<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE proposals SET client_id = $1::uuid WHERE lead_id = $2::uuid AND client_id IS NULL",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn leads_40<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO client_engagements (client_id, staff_id, kind, summary, occurred_at)
        SELECT $1::uuid, staff_id, kind, summary, occurred_at
        FROM lead_engagements
        WHERE lead_id = $2::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn leads_41<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO client_stage_history (client_id, stage_id, changed_by)
        SELECT $1::uuid, id, $2::uuid
        FROM stages
        WHERE scope = 'client' AND code = 'intake'
        "#,
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn leads_42<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT COALESCE(trim(c.email::text), ''), COALESCE(trim(l.email::text), '')
        FROM clients c
        LEFT JOIN leads l ON l.id = $2::uuid
        WHERE c.id = $1::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_43<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE clients SET email = $2::citext WHERE id = $1::uuid AND COALESCE(trim(email::text), '') = ''",
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn leads_44<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO portal_users (client_id, email, password_hash, preferred_language, status)
        SELECT c.id, c.email, '!invited', c.preferred_language, 'invited'
        FROM clients c
        WHERE c.id = $1::uuid
          AND c.email IS NOT NULL
          AND trim(c.email::text) != ''
          AND NOT EXISTS (SELECT 1 FROM portal_users pu WHERE pu.client_id = c.id)
          AND NOT EXISTS (SELECT 1 FROM portal_users pu WHERE pu.email = c.email)
        "#,
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn leads_45<'e, 'q, E, P0, O>(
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
            SELECT 1 FROM jobs
            WHERE queue = 'mail'
              AND kind = 'send_email'
              AND payload->>'event' = 'lead_converted'
              AND payload->>'client_id' = $1
              AND status IN ('queued', 'running', 'succeeded')
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn leads_46<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            r#"
            INSERT INTO jobs (queue, kind, payload)
            VALUES (
                'mail',
                'send_email',
                jsonb_build_object('event', 'lead_converted', 'client_id', $1::text, 'lead_id', $2::text)
            )
            "#,
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn leads_47<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.client_no,
               trim(c.first_name || ' ' || c.last_name) AS name
        FROM clients c
        WHERE c.branch_id = $1::uuid
        ORDER BY c.client_no
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn leads_48<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.client_no,
               c.first_name,
               c.last_name,
               COALESCE(c.email::text, '') AS email,
               COALESCE(c.phone, '') AS phone,
               COALESCE(st.name, '') AS stage,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS case_officer
        FROM clients c
        LEFT JOIN stages st ON st.id = c.stage_id
        LEFT JOIN staff_users u ON u.id = c.case_officer_id
        WHERE c.id = $1::uuid AND c.branch_id = $2::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_49<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT status FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid FOR UPDATE",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_50<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT status, assigned_to::text FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid FOR UPDATE",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn leads_51<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P5: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, ip_address, meta)
         VALUES ('staff', $1::uuid, $2, 'lead', $3::uuid, $4::uuid, NULLIF($5, '')::inet, $6::jsonb)",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .bind(p5)
    .execute(__exec)
    .await
}

pub async fn leads_52<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT to_char($1::date + $2::int, 'YYYY-MM-DD')")
            .bind(p0)
            .bind(p1)
            .fetch_one(__exec)
            .await
}

pub async fn leads_53<'e, 'q, E, P0, P1, O>(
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
            SELECT DISTINCT u.id::text
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id AND a.branch_id = $1::uuid
            JOIN roles r ON r.id = a.role_id AND r.code = 'case_officer'
            WHERE NOT EXISTS (
                SELECT 1
                FROM staff_absences ab
                WHERE ab.staff_id = u.id
                  AND ab.absent_on = $2::date
              )
            ORDER BY u.id::text
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn leads_54<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
            r#"
            SELECT e.owner_id::text,
                   to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'HH24:MI'),
                   to_char(
                     COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour')
                       AT TIME ZONE 'Asia/Manila',
                     'HH24:MI'
                   )
            FROM calendar_events e
            JOIN leads l ON l.id = e.related_id AND e.related_type = 'lead'
            WHERE l.branch_id = $1::uuid
              AND (e.starts_at AT TIME ZONE 'Asia/Manila')::date = $2::date
            ORDER BY e.starts_at, e.created_at, e.id
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn leads_55<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
            r#"
            SELECT s.staff_id::text, to_char(s.starts_at, 'HH24:MI')
            FROM case_officer_effective_slots($2::date, $2::date) s
            WHERE s.staff_id::text = ANY($1::text[])
            ORDER BY s.starts_at
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn leads_56<'e, 'q, E, P0, P1, P2>(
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
        INSERT INTO lead_assignments (lead_id, to_staff_id, reason, assigned_by)
        VALUES ($1::uuid, $2::uuid, 'Initial assignment', $3::uuid)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn leads_57<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT trim(first_name || ' ' || last_name) FROM leads WHERE id = $1::uuid",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn leads_58<'e, 'q, E, P0, P1, P2, P3, P4>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO calendar_events (
          owner_id, kind, title, starts_at, ends_at, timezone, related_type, related_id
        )
        VALUES (
          $1::uuid,
          'follow_up',
          $2,
          (($3::date + $4::time) AT TIME ZONE 'Asia/Manila'),
          (($3::date + $4::time) AT TIME ZONE 'Asia/Manila') + INTERVAL '1 hour',
          'Asia/Manila',
          'lead',
          $5::uuid
        )
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .execute(__exec)
    .await
}

pub async fn leads_59<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "DELETE FROM calendar_events WHERE related_type = 'lead' AND related_id = $1::uuid",
        )
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn leads_60<'e, 'q, E, P0, P1, P2>(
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
        UPDATE calendar_events
        SET owner_id = $1::uuid, title = $2
        WHERE related_type = 'lead' AND related_id = $3::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn leads_61<'e, 'q, E, P0, P1, P2>(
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
        INSERT INTO calendar_events (
          owner_id, kind, title, starts_at, ends_at, timezone, related_type, related_id
        )
        SELECT $1::uuid, 'follow_up', $2, l.created_at, l.created_at + INTERVAL '1 hour',
               'Asia/Manila', 'lead', l.id
        FROM leads l
        WHERE l.id = $3::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn leads_62<'e, 'q, E, P0, O>(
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
          WHERE a.staff_id = $1::uuid
            AND r.code IN ('admin', 'sales_manager', 'marketing_manager')
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn leads_63<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT id::text FROM countries WHERE id = $1::uuid AND is_active")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn leads_64<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT COALESCE(middle_name, ''), COALESCE(preferred_language, ''), COALESCE(timezone, '')
         FROM leads WHERE id = $1::uuid",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn leads_65<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14, P15, P16, P17, P18, P19>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8, p9: P9, p10: P10, p11: P11, p12: P12, p13: P13, p14: P14, p15: P15, p16: P16, p17: P17, p18: P18, p19: P19,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P5: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P6: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P7: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P8: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P9: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P10: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P11: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P12: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P13: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P14: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P15: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P16: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P17: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P18: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P19: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        UPDATE leads
        SET first_name = $1,
            last_name = $2,
            email = $3,
            phone = $4,
            source_id = $5::uuid,
            interest = $6,
            stage_id = $7::uuid,
            status = $8,
            is_fsw = $9,
            assigned_to = $10::uuid,
            middle_name = NULLIF($13, ''),
            partner_institution_id = $14::uuid,
            nationality_country_id = $15::uuid,
            residence_country_id = $16::uuid,
            preferred_language = NULLIF($17, ''),
            timezone = NULLIF($18, ''),
            home_address = $19,
            rank_score = $20
        WHERE id = $11::uuid AND branch_id = $12::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .bind(p5)
    .bind(p6)
    .bind(p7)
    .bind(p8)
    .bind(p9)
    .bind(p10)
    .bind(p11)
    .bind(p12)
    .bind(p13)
    .bind(p14)
    .bind(p15)
    .bind(p16)
    .bind(p17)
    .bind(p18)
    .bind(p19)
    .execute(__exec)
    .await
}

pub async fn leads_66<'e, 'q, E, P0, P1, P2, P3>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                r#"
                INSERT INTO lead_assignments (lead_id, from_staff_id, to_staff_id, assigned_by)
                VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid)
                "#,
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .execute(__exec)
            .await
}

use crate::application::leads::{
    CoAssignmentCountItem, CoEngagementCountItem, EngagementFeedItem, LeadListItem,
    ReassignmentHistoryItem,
};

pub async fn lead_list_encoded(
    db: &sqlx::PgPool,
    sql: String,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
    fetch_limit: i64,
    offset: i64,
) -> Result<Vec<LeadListItem>, sqlx::Error> {
    let mut q = sqlx::query_as::<_, LeadListItem>(sqlx::AssertSqlSafe(sql))
        .bind(branch_id)
        .bind(sees_all)
        .bind(staff_id);
    for value in binds {
        q = q.bind(value);
    }
    q.bind(fetch_limit).bind(offset).fetch_all(db).await
}

pub async fn lead_list_assigned(
    db: &sqlx::PgPool,
    sql: String,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
    fetch_cap: i64,
    limit_plus_one: i64,
    offset: i64,
) -> Result<Vec<LeadListItem>, sqlx::Error> {
    let mut q = sqlx::query_as::<_, LeadListItem>(sqlx::AssertSqlSafe(sql))
        .bind(branch_id)
        .bind(sees_all)
        .bind(staff_id);
    for value in binds {
        q = q.bind(value);
    }
    q.bind(fetch_cap)
        .bind(limit_plus_one)
        .bind(offset)
        .fetch_all(db)
        .await
}

pub async fn lead_list_count(
    db: &sqlx::PgPool,
    count_sql: &str,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
) -> Result<i64, sqlx::Error> {
    let mut count_query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_sql.to_owned()));
    count_query = count_query.bind(branch_id).bind(sees_all).bind(staff_id);
    for value in binds {
        count_query = count_query.bind(value);
    }
    count_query.fetch_one(db).await
}

pub async fn co_assignment_rows(
    db: &sqlx::PgPool,
    sql: String,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
) -> Result<Vec<CoAssignmentCountItem>, sqlx::Error> {
    let mut q = sqlx::query_as::<_, CoAssignmentCountItem>(sqlx::AssertSqlSafe(sql))
        .bind(branch_id)
        .bind(sees_all)
        .bind(staff_id);
    for value in binds {
        q = q.bind(value);
    }
    q.fetch_all(db).await
}

pub async fn co_engagement_rows(
    db: &sqlx::PgPool,
    sql: String,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
) -> Result<Vec<CoEngagementCountItem>, sqlx::Error> {
    let mut q = sqlx::query_as::<_, CoEngagementCountItem>(sqlx::AssertSqlSafe(sql))
        .bind(branch_id)
        .bind(sees_all)
        .bind(staff_id);
    for value in binds {
        q = q.bind(value);
    }
    q.fetch_all(db).await
}

pub async fn engagement_feed_rows(
    db: &sqlx::PgPool,
    sql: String,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
    limit_plus_one: i64,
    offset: i64,
) -> Result<Vec<EngagementFeedItem>, sqlx::Error> {
    let mut q = sqlx::query_as::<_, EngagementFeedItem>(sqlx::AssertSqlSafe(sql))
        .bind(branch_id)
        .bind(sees_all)
        .bind(staff_id);
    for value in binds {
        q = q.bind(value);
    }
    q.bind(limit_plus_one).bind(offset).fetch_all(db).await
}

pub async fn reassignment_history_rows(
    db: &sqlx::PgPool,
    sql: String,
    branch_id: &str,
    sees_all: bool,
    staff_id: &str,
    binds: &[String],
    limit_plus_one: i64,
    offset: i64,
) -> Result<Vec<ReassignmentHistoryItem>, sqlx::Error> {
    let mut q = sqlx::query_as::<_, ReassignmentHistoryItem>(sqlx::AssertSqlSafe(sql))
        .bind(branch_id)
        .bind(sees_all)
        .bind(staff_id);
    for value in binds {
        q = q.bind(value);
    }
    q.bind(limit_plus_one).bind(offset).fetch_all(db).await
}

// SQL text moved out of the upper layers.
pub(crate) const LEAD_SQL: &str = r#"
SELECT l.id::text AS id,
       l.lead_no,
       l.first_name,
       COALESCE(l.middle_name, '') AS middle_name,
       l.last_name,
       COALESCE(l.email::text, '') AS email,
       COALESCE(l.phone, '') AS phone,
       COALESCE(nat.name, '') AS nationality,
       COALESCE(res.name, '') AS residence,
       COALESCE(l.preferred_language, '') AS preferred_language,
       COALESCE(l.timezone, '') AS timezone,
       COALESCE(src.name, '') AS source,
       COALESCE(l.interest, '') AS interest,
       COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
       l.status,
       l.is_fsw,
       l.rank_score AS score,
       l.assigned_to::text AS assigned_to,
       COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
       COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
       COALESCE(c.client_no, '') AS client_no,
       COALESCE(partner.name, '') AS partner_name,
       COALESCE(partner.kind, '') AS partner_kind,
       COALESCE(l.partner_institution_id::text, '') AS partner_institution_id,
       COALESCE(l.nationality_country_id::text, '') AS nationality_country_id,
       COALESCE(l.residence_country_id::text, '') AS residence_country_id,
       COALESCE(l.home_address, '') AS home_address,
       to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
       to_char(l.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at,
       COALESCE(to_char(l.deadline_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'), '') AS deadline_at,
       (l.deadline_at IS NOT NULL AND now() > l.deadline_at) AS deadline_passed
FROM leads l
LEFT JOIN lead_sources src ON src.id = l.source_id
LEFT JOIN partner_institutions partner ON partner.id = l.partner_institution_id
LEFT JOIN stages st ON st.id = l.stage_id
LEFT JOIN staff_users u ON u.id = l.assigned_to
LEFT JOIN staff_users creator ON creator.id = l.created_by
LEFT JOIN countries nat ON nat.id = l.nationality_country_id
LEFT JOIN countries res ON res.id = l.residence_country_id
LEFT JOIN clients c ON c.id = l.converted_client_id
WHERE l.id = $1::uuid AND l.branch_id = $2::uuid
"#;

/// True when a lead already has the same full name (first, middle, last;
/// trimmed, inner spaces collapsed, case-insensitive) and the same birthday.
pub async fn leads_67<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<bool, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM leads
          WHERE date_of_birth = $2::date
            AND lower(regexp_replace(btrim(concat_ws(' ',
                  nullif(btrim(first_name), ''),
                  nullif(btrim(coalesce(middle_name, '')), ''),
                  nullif(btrim(last_name), '')
                )), '\s+', ' ', 'g'))
              = lower(regexp_replace(btrim($1), '\s+', ' ', 'g'))
        )
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}
