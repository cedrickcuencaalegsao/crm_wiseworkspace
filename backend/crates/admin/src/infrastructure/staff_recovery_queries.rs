//! SQLx queries moved out of the application layer.

pub async fn staff_recovery_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM staff_users WHERE email = $1::citext)
             OR EXISTS (SELECT 1 FROM staff_access_requests WHERE email = $1::citext AND status = 'pending')",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn staff_recovery_2<'e, 'q, E, P0, P1, P2, P3, O>(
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
        "INSERT INTO staff_access_requests (full_name, email, team, reason) VALUES ($1, $2::citext, $3, $4)
         RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .fetch_one(__exec)
    .await
}

pub async fn staff_recovery_3<'e, 'q, E>(
    __exec: E,
) -> Result<Vec<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "SELECT DISTINCT u.email::text AS email, u.first_name
           FROM staff_users u
           JOIN staff_assignments a ON a.staff_id = u.id AND a.is_primary
           JOIN roles r ON r.id = a.role_id
          WHERE u.status = 'active' AND lower(r.code) = 'admin'
          ORDER BY email",
    )
    .fetch_all(__exec)
    .await
}

pub async fn staff_recovery_4<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT id::text AS id, email::text AS email, first_name
           FROM staff_users
          WHERE email = $1::citext AND status = 'active'",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn staff_recovery_5<'e, 'q, E, P0, P1, O>(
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
        "SELECT EXISTS (
            SELECT 1 FROM staff_password_otps
             WHERE staff_id = $1::uuid
               AND consumed_at IS NULL
               AND created_at > now() - make_interval(secs => $2))",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn staff_recovery_6<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_password_otps SET consumed_at = now()
          WHERE staff_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_7<'e, 'q, E, P0, P1, O>(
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
        "INSERT INTO staff_password_otps (staff_id, code_hash, expires_at)
         VALUES ($1::uuid, $2, now() + interval '5 minutes')
         RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn staff_recovery_8<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                "UPDATE staff_password_otps SET consumed_at = now() WHERE id = $1::uuid",
            )
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_9<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT id::text AS id, code_hash, attempts, verified_at IS NOT NULL AS verified,
                expires_at <= now() AS expired
           FROM staff_password_otps
          WHERE staff_id = $1::uuid AND consumed_at IS NULL
          ORDER BY created_at DESC
          LIMIT 1",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn staff_recovery_10<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE staff_password_otps SET attempts = attempts + 1 WHERE id = $1::uuid")
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_11<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE staff_password_otps SET verified_at = now() WHERE id = $1::uuid")
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_12<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_password_otps SET consumed_at = now()
          WHERE id = $1::uuid AND consumed_at IS NULL AND expires_at > now()",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_13<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_users
            SET password_hash = $2, failed_login_count = 0, locked_until = NULL
          WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_14<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_sessions SET revoked_at = now()
          WHERE staff_id = $1::uuid AND revoked_at IS NULL",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_15<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_password_setup_links SET consumed_at = now()
          WHERE staff_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_16<'e, 'q, E, P0, P1, O>(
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
        "INSERT INTO staff_password_setup_links (staff_id, token_hash, expires_at)
         VALUES ($1::uuid, $2, now() + interval '5 minutes')
         RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn staff_recovery_17<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                "UPDATE staff_password_setup_links SET consumed_at = now() WHERE id = $1::uuid",
            )
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_18<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_password_setup_links SET consumed_at = now()
          WHERE access_request_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_19<'e, 'q, E, P0, P1, O>(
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
        "INSERT INTO staff_password_setup_links (access_request_id, token_hash, expires_at)
         VALUES ($1::uuid, $2, now() + interval '5 minutes')
         RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn staff_recovery_20<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                "UPDATE staff_password_setup_links SET consumed_at = now() WHERE id = $1::uuid",
            )
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_21<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_password_setup_links l SET consumed_at = now()
          WHERE l.token_hash = $1 AND l.consumed_at IS NULL AND l.expires_at > now()
          RETURNING l.staff_id::text AS staff_id, l.access_request_id::text AS access_request_id",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn staff_recovery_22<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM staff_users WHERE id = $1::uuid AND status = 'active')",
            )
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn staff_recovery_23<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_users
            SET password_hash = $2, failed_login_count = 0, locked_until = NULL
          WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_24<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_password_otps SET consumed_at = now()
          WHERE staff_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_25<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_sessions SET revoked_at = now()
          WHERE staff_id = $1::uuid AND revoked_at IS NULL",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn staff_recovery_26<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT status, email::text AS email, full_name,
                COALESCE(first_name, '') AS first_name, middle_name, COALESCE(last_name, '') AS last_name,
                phone, role_id::text AS role_id, department_id::text AS department_id, branch_id::text AS branch_id
           FROM staff_access_requests WHERE id = $1::uuid FOR UPDATE",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn staff_recovery_27<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT id::text AS id, status FROM staff_users WHERE email = $1::citext FOR UPDATE",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn staff_recovery_28<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                "UPDATE staff_users
                    SET password_hash = $2, status = 'active', failed_login_count = 0, locked_until = NULL
                  WHERE id = $1::uuid",
            )
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_29<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P5: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
                "INSERT INTO staff_users (email, password_hash, first_name, middle_name, last_name, phone, status)
                 VALUES ($1::citext, $2, $3, $4, $5, $6, 'active') RETURNING id::text",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .bind(p4)
            .bind(p5)
            .fetch_one(__exec)
            .await
}

pub async fn staff_recovery_30<'e, 'q, E, P0, P1, P2, P3>(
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
                "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, TRUE)",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .execute(__exec)
            .await
}

pub async fn staff_recovery_31<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_access_requests SET account_created_at = COALESCE(account_created_at, now()), updated_at = now()
          WHERE id = $1::uuid",
    )
    .bind(p0)
    .execute(__exec)
    .await
}
