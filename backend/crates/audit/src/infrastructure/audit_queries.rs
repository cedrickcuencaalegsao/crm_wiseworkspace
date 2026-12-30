//! SQLx queries moved out of the application layer.

pub async fn audit_1<'e, 'q, E, P0, P1, O>(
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
               to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS at,
               COALESCE(trim(u.first_name || ' ' || u.last_name), 'Staff') AS actor,
               a.action,
               a.entity_type,
               COALESCE(a.entity_id::text, '') AS entity_id,
               a.meta::text AS meta
        FROM audit_logs a
        LEFT JOIN staff_users u ON u.id = a.actor_id
        WHERE a.branch_id = $1::uuid
          AND ($2::text = '' OR a.entity_type = $2)
        ORDER BY a.created_at DESC, a.id DESC
        LIMIT 200
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn audit_2<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, ip_address, meta)
         VALUES (
            'staff',
            CAST($1 AS uuid),
            'unauthorized_access',
            'route',
            CAST(CAST($2 AS text) AS inet),
            jsonb_build_object('link', CAST($3 AS text))
         )",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn audit_3<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM staff_users WHERE id = CAST($1 AS uuid))")
        .bind(p0)
        .fetch_one(__exec)
        .await
}
