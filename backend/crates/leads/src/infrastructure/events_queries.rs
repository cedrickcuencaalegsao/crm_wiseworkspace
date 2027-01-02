//! SQLx queries moved out of the application layer.

pub async fn events_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn events_2<'e, 'q, E, P0, P1, P2, P3, P4, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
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
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .fetch_one(__exec)
    .await
}

pub async fn events_3<'e, 'q, E, P0, P1, O>(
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
        SELECT e.id::text AS id,
               e.name,
               COALESCE(e.venue, '') AS venue,
               to_char(e.starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS starts_on,
               (SELECT COUNT(*) FROM lead_event_registrations r WHERE r.event_id = e.id) AS registrations
        FROM events e
        WHERE e.id = $1::uuid AND e.branch_id = $2::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn events_4<'e, 'q, E, P0, O>(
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
               trim(l.first_name || ' ' || l.last_name) AS name,
               COALESCE(l.email::text, '') AS email
        FROM lead_event_registrations r
        JOIN leads l ON l.id = r.lead_id
        WHERE r.event_id = $1::uuid
        ORDER BY r.registered_at DESC, l.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}
