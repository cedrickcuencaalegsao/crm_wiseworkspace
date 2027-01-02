//! SQLx queries moved out of the application layer.
use crate::domain::admin_rules::AuditQuery;

pub async fn admin_1<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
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
        "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
         VALUES ('staff', $1::uuid, $2, $3, $4::uuid, $5::uuid, $6::jsonb)",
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

pub async fn admin_2<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM staff_assignments WHERE staff_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_3<'e, 'q, E, P0, P1, P2, P3, P4>(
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
            "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, $5)",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .execute(__exec)
        .await
}

pub async fn admin_4<'e, 'q, E, P0, P1, P2, P3, P4, O>(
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
        "INSERT INTO staff_users (email, password_hash, first_name, last_name, phone, status)
         VALUES ($1, $2, $3, $4, NULLIF($5, ''), 'active') RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .fetch_one(__exec)
    .await
}

pub async fn admin_5<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
                "SELECT bool_or(code = 'admin') FROM roles WHERE id::text = ANY($1)",
            )
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn admin_6<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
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
        "UPDATE staff_users SET
            first_name = COALESCE(NULLIF($2, ''), first_name),
            last_name = COALESCE(NULLIF($3, ''), last_name),
            email = COALESCE(NULLIF($4, ''), email),
            phone = CASE WHEN $5::text IS NULL THEN phone ELSE NULLIF($5, '') END,
            status = COALESCE(NULLIF($6, ''), status)
         WHERE id = $1::uuid",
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

pub async fn admin_7<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_users SET password_hash = $2, failed_login_count = 0, locked_until = NULL WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn admin_8<'e, 'q, E, P0, P1, P2, O>(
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
        "INSERT INTO roles (code, name, description, is_system) VALUES ($1, $2, NULLIF($3, ''), FALSE) RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_one(__exec)
    .await
}

pub async fn admin_9<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE roles SET name = COALESCE(NULLIF($2, ''), name),
            description = CASE WHEN $3::text IS NULL THEN description ELSE NULLIF($3, '') END
         WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn admin_10<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM roles WHERE id = $1::uuid)")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn admin_11<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT COUNT(*) FROM permissions WHERE id::text = ANY($1)")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn admin_12<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "DELETE FROM role_permissions WHERE role_id = $1::uuid AND NOT (permission_id::text = ANY($2))",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn admin_13<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO role_permissions (role_id, permission_id)
         SELECT $1::uuid, p.id FROM permissions p WHERE p.id::text = ANY($2)
         ON CONFLICT DO NOTHING",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn admin_14<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM roles WHERE id = $1::uuid)")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn admin_15<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM staff_users WHERE id = $1::uuid)")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn admin_16<'e, 'q, E, P0, P1, P2, P3>(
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
         SELECT $1::uuid, d.id, $3::uuid, b.id,
                NOT EXISTS (SELECT 1 FROM staff_assignments a WHERE a.staff_id = $1::uuid)
         FROM departments d, branches b
         WHERE d.id = $2::uuid AND b.id = $4::uuid
           AND NOT EXISTS (
             SELECT 1 FROM staff_assignments a
             WHERE a.staff_id = $1::uuid AND a.department_id = d.id AND a.role_id = $3::uuid AND a.branch_id = b.id
           )",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .execute(__exec)
    .await
}

pub async fn admin_17<'e, 'q, E, P0, P1, P2, P3, O>(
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
            "SELECT EXISTS (SELECT 1 FROM staff_assignments WHERE staff_id = $1::uuid AND department_id = $2::uuid AND role_id = $3::uuid AND branch_id = $4::uuid)",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .fetch_one(__exec)
        .await
}

pub async fn admin_18<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT a.staff_id::text, a.is_primary, r.code = 'admin',
                (SELECT COUNT(*) FROM staff_assignments x WHERE x.staff_id = a.staff_id)
         FROM staff_assignments a JOIN roles r ON r.id = a.role_id
         WHERE a.id = $1::uuid AND a.role_id = $2::uuid",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn admin_19<'e, 'q, E, P0, P1, O>(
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
            "SELECT COUNT(DISTINCT a.staff_id) FROM staff_assignments a
             JOIN staff_users u ON u.id = a.staff_id
             WHERE a.role_id = $1::uuid AND a.staff_id <> $2::uuid AND u.status = 'active'",
        )
        .bind(p0)
        .bind(p1)
        .fetch_one(__exec)
        .await
}

pub async fn admin_20<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM staff_assignments WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_21<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE staff_assignments SET is_primary = TRUE
             WHERE id = (SELECT id FROM staff_assignments WHERE staff_id = $1::uuid ORDER BY created_at, id LIMIT 1)",
        )
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_22<'e, 'q, E, P0, P1, O>(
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
        "INSERT INTO departments (code, name) VALUES ($1, $2) RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn admin_23<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE departments SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active) WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn admin_24<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT value::text FROM app_settings WHERE key = $1")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn admin_25<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO app_settings (key, value, updated_by, updated_at) VALUES ($1, $2::jsonb, $3::uuid, now())
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn admin_26<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE staff_users SET mfa_enabled = $2 WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn admin_27<'e, 'q, E, P0, P1>(
    __exec: E, c0: &str, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(c0))
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn admin_28<'e, 'q, E, P0, P1>(
    __exec: E, c0: &str, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(c0))
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn admin_29<'e, 'q, E, P0, P1>(
    __exec: E, c0: &str, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(c0))
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn admin_30<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT assigned_to::text FROM leads WHERE id = $1::uuid")
                        .bind(p0)
                        .fetch_optional(__exec)
                        .await
}

pub async fn admin_31<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE leads SET assigned_to = $2::uuid WHERE id = $1::uuid")
                    .bind(p0)
                    .bind(p1)
                    .execute(__exec)
                    .await
}

pub async fn admin_32<'e, 'q, E, P0, P1, P2, P3>(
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
                        "INSERT INTO lead_assignments (lead_id, from_staff_id, to_staff_id, reason, assigned_by)
                         VALUES ($1::uuid, $2::uuid, $3::uuid, 'Reassigned by admin', $4::uuid)",
                    )
                    .bind(p0)
                    .bind(p1)
                    .bind(p2)
                    .bind(p3)
                    .execute(__exec)
                    .await
}

pub async fn admin_33<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE clients SET case_officer_id = $2::uuid WHERE id = $1::uuid")
                    .bind(p0)
                    .bind(p1)
                    .execute(__exec)
                    .await
}

pub async fn admin_34<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET owner_id = $2::uuid WHERE id = $1::uuid")
                        .bind(p0)
                        .bind(p1)
                        .execute(__exec)
                        .await
}

pub async fn admin_35<'e, 'q, E, P0, O>(
    __exec: E, c0: &str, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM {} WHERE id = $1::uuid)",
        c0
    )))
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn admin_36<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
            "SELECT status = 'converted' OR converted_client_id IS NOT NULL FROM leads WHERE id = $1::uuid",
        )
        .bind(p0)
        .fetch_optional(__exec)
        .await
}

pub async fn admin_37<'e, 'q, E, P0>(
    __exec: E, c0: &str, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(c0))
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_38<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM package_services WHERE package_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_39<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "INSERT INTO package_services (package_id, service_id) VALUES ($1::uuid, $2::uuid) ON CONFLICT DO NOTHING",
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn admin_40<'e, 'q, E, P0, P1, P2, P3, P4, O>(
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
            "INSERT INTO services (code, name, description, default_price_minor, currency) VALUES ($1, $2, NULLIF($3, ''), $4, $5) RETURNING id::text",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .fetch_one(__exec)
        .await
}

pub async fn admin_41<'e, 'q, E, P0, P1, P2, P3, P4, O>(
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
            "INSERT INTO packages (code, name, description, price_minor, currency) VALUES ($1, $2, NULLIF($3, ''), $4, $5) RETURNING id::text",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .fetch_one(__exec)
        .await
}

pub async fn admin_42<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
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
            "UPDATE services SET name = COALESCE(NULLIF($2, ''), name),
                description = CASE WHEN $3::text IS NULL THEN description ELSE NULLIF($3, '') END,
                default_price_minor = COALESCE($4, default_price_minor),
                currency = COALESCE($5, currency),
                is_active = COALESCE($6, is_active)
             WHERE id = $1::uuid",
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

pub async fn admin_43<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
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
            "UPDATE packages SET name = COALESCE(NULLIF($2, ''), name),
                description = CASE WHEN $3::text IS NULL THEN description ELSE NULLIF($3, '') END,
                price_minor = COALESCE($4, price_minor),
                currency = COALESCE($5, currency),
                is_active = COALESCE($6, is_active)
             WHERE id = $1::uuid",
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

pub async fn admin_44<'e, 'q, E, P0>(
    __exec: E, table: &str, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {table} WHERE id = $1::uuid"
    )))
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn admin_45<'e, 'q, E, P0, P1, P2, P3, O>(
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
            "INSERT INTO document_types (code, name, requires_expiry, is_sensitive) VALUES ($1, $2, $3, $4) RETURNING id::text",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .fetch_one(__exec)
        .await
}

pub async fn admin_46<'e, 'q, E, P0, P1, P2, P3, P4, O>(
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
                "INSERT INTO stages (scope, code, name, sort_order, department_id) VALUES ($1, $2, $3, COALESCE($4, 0), $5::uuid) RETURNING id::text",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .bind(p4)
            .fetch_one(__exec)
            .await
}

pub async fn admin_47<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
                "INSERT INTO programs (school_id, name, level, duration_months, tuition_minor, currency) VALUES ($1::uuid, $2, NULLIF($3, ''), $4, $5, $6) RETURNING id::text",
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

pub async fn admin_48<'e, 'q, E, P0, P1, P2, P3, O>(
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
                "INSERT INTO schools (name, country_id, city, website) VALUES ($1, $2::uuid, NULLIF($3, ''), NULLIF($4, '')) RETURNING id::text",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .fetch_one(__exec)
            .await
}

pub async fn admin_49<'e, 'q, E, P0, P1, O>(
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
            "INSERT INTO lead_sources (code, name) VALUES ($1, $2) RETURNING id::text",
        )
        .bind(p0)
        .bind(p1)
        .fetch_one(__exec)
        .await
}

pub async fn admin_50<'e, 'q, E, P0, P1, P2, P3, O>(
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
                "INSERT INTO countries (iso2, name, dial_code, is_destination) VALUES ($1, $2, NULLIF($3, ''), $4) RETURNING id::text",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .fetch_one(__exec)
            .await
}

pub async fn admin_51<'e, 'q, E, P0, P1, P2, P3, P4>(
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
            "UPDATE document_types SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                requires_expiry = COALESCE($4, requires_expiry), is_sensitive = COALESCE($5, is_sensitive) WHERE id = $1::uuid",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .execute(__exec)
        .await
}

pub async fn admin_52<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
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
                "UPDATE stages SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                    sort_order = COALESCE($4, sort_order),
                    department_id = CASE WHEN $5 THEN $6::uuid ELSE department_id END
                 WHERE id = $1::uuid",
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

pub async fn admin_53<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7,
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
{
    sqlx::query(
                "UPDATE programs SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                    school_id = COALESCE($4::uuid, school_id),
                    level = CASE WHEN $5::text IS NULL THEN level ELSE NULLIF($5, '') END,
                    duration_months = COALESCE($6, duration_months),
                    tuition_minor = COALESCE($7, tuition_minor),
                    currency = COALESCE($8, currency)
                 WHERE id = $1::uuid",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .bind(p4)
            .bind(p5)
            .bind(p6)
            .bind(p7)
            .execute(__exec)
            .await
}

pub async fn admin_54<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6,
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
{
    sqlx::query(
                "UPDATE schools SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                    country_id = CASE WHEN $4 THEN $5::uuid ELSE country_id END,
                    city = CASE WHEN $6::text IS NULL THEN city ELSE NULLIF($6, '') END,
                    website = CASE WHEN $7::text IS NULL THEN website ELSE NULLIF($7, '') END
                 WHERE id = $1::uuid",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .bind(p4)
            .bind(p5)
            .bind(p6)
            .execute(__exec)
            .await
}

pub async fn admin_55<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE lead_sources SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active) WHERE id = $1::uuid",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn admin_56<'e, 'q, E, P0, P1, P2, P3, P4>(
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
            "UPDATE countries SET name = COALESCE(NULLIF($2, ''), name), is_active = COALESCE($3, is_active),
                is_destination = COALESCE($4, is_destination),
                dial_code = CASE WHEN $5::text IS NULL THEN dial_code ELSE NULLIF($5, '') END
             WHERE id = $1::uuid",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .execute(__exec)
        .await
}

pub async fn admin_57<'e, 'q, E, P0>(
    __exec: E, c0: &str, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {} WHERE id = $1::uuid",
        c0
    )))
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn admin_58<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8,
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
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "INSERT INTO schools (name, country_id, city, website, commission_rate, commission_note, entry_requirements, application_fee_minor, fee_currency)
         VALUES ($1, $2::uuid, NULLIF($3, ''), NULLIF($4, ''), $5::float8, NULLIF($6, ''), NULLIF($7, ''), $8, $9) RETURNING id::text",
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
    .fetch_one(__exec)
    .await
}

pub async fn admin_59<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8, p9: P9, p10: P10, p11: P11, p12: P12,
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
{
    sqlx::query(
        "UPDATE schools SET name = COALESCE(NULLIF($2, ''), name),
            country_id = CASE WHEN $3 THEN $4::uuid ELSE country_id END,
            city = CASE WHEN $5::text IS NULL THEN city ELSE NULLIF($5, '') END,
            website = CASE WHEN $6::text IS NULL THEN website ELSE NULLIF($6, '') END,
            commission_rate = CASE WHEN $7 THEN $8::float8 ELSE commission_rate END,
            commission_note = CASE WHEN $9::text IS NULL THEN commission_note ELSE NULLIF($9, '') END,
            entry_requirements = CASE WHEN $10::text IS NULL THEN entry_requirements ELSE NULLIF($10, '') END,
            application_fee_minor = COALESCE($11, application_fee_minor),
            fee_currency = COALESCE($12, fee_currency),
            is_active = COALESCE($13, is_active)
         WHERE id = $1::uuid",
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
    .execute(__exec)
    .await
}

pub async fn admin_60<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM schools WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_61<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<String>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar::<_, String>("SELECT school_id::text FROM programs WHERE id = $1::uuid")
        .bind(p0)
        .fetch_optional(__exec)
        .await
}

pub async fn admin_62<'e, 'q, E, P0, P1, P2, P3, O>(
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
        "INSERT INTO program_intakes (program_id, name, starts_on, closes_on)
         VALUES ($1::uuid, $2, NULLIF($3, '')::date, NULLIF($4, '')::date) RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .fetch_one(__exec)
    .await
}

pub async fn admin_63<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT p.school_id::text FROM program_intakes i JOIN programs p ON p.id = i.program_id WHERE i.id = $1::uuid",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn admin_64<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM program_intakes WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_65<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
        "INSERT INTO country_checklists (country_id, kind, document_type_id, label, is_required, sort_order)
         VALUES ($1::uuid, $2, $3::uuid, $4, $5, COALESCE($6, 0)) RETURNING id::text",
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

pub async fn admin_66<'e, 'q, E, P0, P1, P2, P3>(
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
        "UPDATE country_checklists SET label = COALESCE(NULLIF($2, ''), label),
            is_required = COALESCE($3, is_required), sort_order = COALESCE($4, sort_order)
         WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .execute(__exec)
    .await
}

pub async fn admin_67<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM country_checklists WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_68<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
        "INSERT INTO fee_schedule (code, name, amount_minor, currency, country_id, branch_id)
         VALUES ($1, $2, COALESCE($3, 0), $4, $5::uuid, $6::uuid) RETURNING id::text",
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

pub async fn admin_69<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8,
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
{
    sqlx::query(
        "UPDATE fee_schedule SET name = COALESCE(NULLIF($2, ''), name),
            amount_minor = COALESCE($3, amount_minor), currency = COALESCE($4, currency),
            country_id = CASE WHEN $5 THEN $6::uuid ELSE country_id END,
            branch_id = CASE WHEN $7 THEN $8::uuid ELSE branch_id END,
            is_active = COALESCE($9, is_active)
         WHERE id = $1::uuid",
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
    .execute(__exec)
    .await
}

pub async fn admin_70<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM fee_schedule WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_71<'e, 'q, E, P0, P1, P2, P3, O>(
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
        "INSERT INTO branches (code, name, country_code, timezone) VALUES ($1, $2, $3, COALESCE(NULLIF($4, ''), 'Asia/Manila')) RETURNING id::text",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .fetch_one(__exec)
    .await
}

pub async fn admin_72<'e, 'q, E, P0, P1, P2, P3, P4>(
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
        "UPDATE branches SET name = COALESCE(NULLIF($2, ''), name), country_code = COALESCE($3, country_code),
            timezone = COALESCE(NULLIF($4, ''), timezone), is_active = COALESCE($5, is_active)
         WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .bind(p4)
    .execute(__exec)
    .await
}

pub async fn admin_73<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff_users WHERE id = $1::uuid AND status = 'active')",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn admin_74<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE clients SET case_officer_id = $2::uuid WHERE id = $1::uuid")
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn admin_75<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE client_assignments SET unassigned_at = now()
             WHERE client_id = $1::uuid AND assignment_role = 'case_officer' AND unassigned_at IS NULL",
        )
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_76<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "INSERT INTO client_assignments (client_id, staff_id, department_id, assignment_role, assigned_by)
             SELECT $1::uuid, $2::uuid, d.id, 'case_officer', $3::uuid
             FROM departments d
             ORDER BY CASE WHEN d.code = 'sales' THEN 0 ELSE 1 END, d.name
             LIMIT 1",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn admin_77<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT source_table, source_id::text FROM archive_records WHERE id = $1::uuid",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn admin_78<'e, 'q, E, P0, O>(
    __exec: E, table: &str, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1::uuid)"
    )))
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn admin_79<'e, 'q, E, P0>(
    __exec: E, c0: &str, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(sqlx::AssertSqlSafe(c0))
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_80<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM archive_records WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_81<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT full_name, email::text AS email, COALESCE(team, '') AS team, COALESCE(reason, '') AS reason,
                COALESCE(first_name, '') AS first_name, COALESCE(middle_name, '') AS middle_name,
                COALESCE(last_name, '') AS last_name, COALESCE(phone, '') AS phone,
                COALESCE(role_id::text, '') AS role_id, COALESCE(department_id::text, '') AS department_id,
                COALESCE(branch_id::text, '') AS branch_id, status
           FROM staff_access_requests WHERE id = $1::uuid FOR UPDATE",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn admin_82<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8, p9: P9, p10: P10, p11: P11,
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
{
    sqlx::query(
        "UPDATE staff_access_requests SET
            first_name = NULLIF($2, ''), middle_name = $3, last_name = NULLIF($4, ''),
            email = CASE WHEN $5 = '' THEN email ELSE $5::citext END,
            phone = $6, team = $7, reason = $8,
            full_name = CASE WHEN $9 = '' THEN full_name ELSE $9 END,
            role_id = $10::uuid, department_id = $11::uuid, branch_id = $12::uuid,
            updated_at = now()
          WHERE id = $1::uuid",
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
    .execute(__exec)
    .await
}

pub async fn admin_83<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT id::text FROM staff_users WHERE email = $1::citext")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn admin_84<'e, 'q, E, P0, P1, P2, O>(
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
            "SELECT EXISTS (SELECT 1 FROM roles WHERE id = $1::uuid)
                AND EXISTS (SELECT 1 FROM departments WHERE id = $2::uuid)
                AND EXISTS (SELECT 1 FROM branches WHERE id = $3::uuid)",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .fetch_one(__exec)
        .await
}

pub async fn admin_85<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE staff_access_requests
                SET status = 'approved', reviewed_by = $2::uuid, reviewed_at = now(), updated_at = now()
              WHERE id = $1::uuid",
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn admin_86<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT id::text AS id, status,
                EXISTS (SELECT 1 FROM staff_assignments sa WHERE sa.staff_id = staff_users.id) AS has_role
           FROM staff_users WHERE email = $1::citext FOR UPDATE",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn admin_87<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE staff_users SET status = 'active', failed_login_count = 0, locked_until = NULL
              WHERE id = $1::uuid",
        )
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn admin_88<'e, 'q, E, P0, P1, P2, P3>(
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

pub async fn admin_89<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT first_name FROM staff_users WHERE id = $1::uuid")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn admin_90<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_access_requests
            SET status = 'approved', reviewed_by = $2::uuid, reviewed_at = now(), updated_at = now()
          WHERE id = $1::uuid",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn admin_91<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<sqlx::postgres::PgRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "SELECT r.status, r.email::text AS email, COALESCE(r.first_name, '') AS first_name, r.full_name,
                u.id::text AS staff_id, u.first_name AS staff_first_name, u.status AS account_status
           FROM staff_access_requests r
           LEFT JOIN staff_users u ON u.email = r.email
          WHERE r.id = $1::uuid",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn admin_92<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_access_requests
            SET status = 'rejected', reviewed_by = $2::uuid, reviewed_at = now(), updated_at = now()
          WHERE id = $1::uuid AND status = 'pending'",
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn admin_93<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM staff_access_requests WHERE id = $1::uuid)",
        )
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn json_rows_text(
    db: &sqlx::PgPool,
    sql: &str,
    binds: &[String],
) -> Result<String, sqlx::Error> {
    let mut query = sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(sql.to_owned()));
    for bind in binds {
        query = query.bind(bind);
    }
    query.fetch_one(db).await
}

// SQL text moved out of the upper layers.
pub(crate) const USER_JSON: &str = r#"jsonb_build_object(
    'id', u.id,
    'email', u.email,
    'first_name', u.first_name,
    'last_name', u.last_name,
    'name', trim(u.first_name || ' ' || u.last_name),
    'middle_name', COALESCE(u.middle_name, ''),
    'phone', COALESCE(u.phone, ''),
    'status', u.status,
    'locked_until', COALESCE(to_char(u.locked_until AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), ''),
    'mfa_enabled', u.mfa_enabled,
    'last_login_at', COALESCE(to_char(u.last_login_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), ''),
    'created_at', to_char(u.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD'),
    'assignments', COALESCE((
        SELECT jsonb_agg(jsonb_build_object(
            'id', a.id,
            'role_id', r.id, 'role', r.code, 'role_name', r.name,
            'department_id', d.id, 'department', d.code, 'department_name', d.name,
            'branch_id', b.id, 'branch', b.name, 'branch_code', b.code,
            'is_primary', a.is_primary
        ) ORDER BY a.is_primary DESC, d.name)
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        JOIN departments d ON d.id = a.department_id
        JOIN branches b ON b.id = a.branch_id
        WHERE a.staff_id = u.id
    ), '[]'::jsonb)
)"#;

pub(crate) const INSTITUTION_JSON: &str = r#"jsonb_build_object(
    'id', s.id, 'name', s.name, 'country_id', s.country_id, 'country', COALESCE(c.name, ''),
    'city', COALESCE(s.city, ''), 'website', COALESCE(s.website, ''), 'is_active', s.is_active,
    'commission_rate', s.commission_rate::float8, 'commission_note', COALESCE(s.commission_note, ''),
    'entry_requirements', COALESCE(s.entry_requirements, ''),
    'application_fee', s.application_fee_minor / 100.0, 'fee_currency', COALESCE(s.fee_currency, ''),
    'program_count', (SELECT COUNT(*) FROM programs p WHERE p.school_id = s.id)
)"#;

pub(crate) const ACCESS_REQUEST_JSON: &str = r#"jsonb_build_object(
    'id', r.id,
    'full_name', r.full_name,
    'email', r.email::text,
    'team', COALESCE(r.team, ''),
    'reason', COALESCE(r.reason, ''),
    'status', r.status,
    'created_at', to_char(r.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'),
    'reviewed_at', COALESCE(to_char(r.reviewed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), ''),
    'reviewed_by', COALESCE((SELECT trim(a.first_name || ' ' || a.last_name) FROM staff_users a WHERE a.id = r.reviewed_by), ''),
    'account_id', COALESCE(u.id::text, ''),
    'account_status', COALESCE(u.status, ''),
    'account_has_role', COALESCE((SELECT EXISTS (SELECT 1 FROM staff_assignments sa WHERE sa.staff_id = u.id)), FALSE),
    'first_name', COALESCE(r.first_name, ''),
    'middle_name', COALESCE(r.middle_name, ''),
    'last_name', COALESCE(r.last_name, ''),
    'phone', COALESCE(r.phone, ''),
    'role_id', COALESCE(r.role_id::text, ''),
    'department_id', COALESCE(r.department_id::text, ''),
    'branch_id', COALESCE(r.branch_id::text, ''),
    'account_created_at', COALESCE(to_char(r.account_created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), '')
)"#;

// SQL text moved out of the upper layers.
pub fn audit_sql(filter: &AuditQuery) -> (String, Vec<String>) {
    let limit = filter.limit.unwrap_or(300).clamp(1, 5000);
    let sql = format!(
        r#"SELECT COALESCE(jsonb_agg(row ORDER BY row->>'at' DESC), '[]'::jsonb)::text FROM (
            SELECT jsonb_build_object(
                'id', a.id,
                'at', to_char(a.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'),
                'actor', CASE WHEN a.actor_type = 'system' THEN 'System'
                              ELSE COALESCE(trim(u.first_name || ' ' || u.last_name), p.email::text, 'Unknown') END,
                'actor_type', a.actor_type,
                'action', a.action,
                'entity_type', a.entity_type,
                'entity_id', COALESCE(a.entity_id::text, ''),
                'branch', COALESCE(b.name, ''),
                'ip', COALESCE(host(a.ip_address), ''),
                'meta', a.meta
            ) AS row, a.created_at
            FROM audit_logs a
            LEFT JOIN staff_users u ON u.id = a.actor_id AND a.actor_type = 'staff'
            LEFT JOIN portal_users p ON p.id = a.actor_id AND a.actor_type = 'portal'
            LEFT JOIN branches b ON b.id = a.branch_id
            WHERE ($1 = '' OR a.action ILIKE '%' || $1 || '%')
              AND ($2 = '' OR a.entity_type = $2)
              AND ($3 = '' OR a.actor_id::text = $3)
              AND ($4 = '' OR a.branch_id::text = $4)
              AND ($5 = '' OR a.created_at >= ($5::date)::timestamp AT TIME ZONE 'Asia/Manila')
              AND ($6 = '' OR a.created_at < (($6::date + 1)::timestamp AT TIME ZONE 'Asia/Manila'))
              AND ($7 = '' OR a.action ILIKE '%' || $7 || '%' OR a.entity_type ILIKE '%' || $7 || '%'
                   OR COALESCE(u.first_name || ' ' || u.last_name, '') ILIKE '%' || $7 || '%'
                   OR a.meta::text ILIKE '%' || $7 || '%')
            ORDER BY a.created_at DESC, a.id DESC
            LIMIT {limit}
        ) s"#
    );
    let binds = vec![
        filter.action.trim().to_owned(),
        filter.entity_type.trim().to_owned(),
        filter.actor.trim().to_owned(),
        filter.branch_id.trim().to_owned(),
        filter.from.trim().to_owned(),
        filter.to.trim().to_owned(),
        filter.q.trim().to_owned(),
    ];
    (sql, binds)
}

/// One JSON object per record with branch and country names (A.16).
pub fn record_select(kind: &str) -> &'static str {
    match kind {
        "leads" => {
            r#"SELECT jsonb_build_object(
              'id', l.id, 'ref', l.lead_no, 'name', trim(l.first_name || ' ' || l.last_name),
              'email', COALESCE(l.email::text, ''), 'status', l.status,
              'branch_id', l.branch_id, 'branch', b.name,
              'country_id', l.destination_country_id, 'country', COALESCE(co.name, ''),
              'owner_id', l.assigned_to, 'owner', COALESCE(trim(o.first_name || ' ' || o.last_name), 'Unassigned'),
              'source', COALESCE(src.name, ''),
              'created', to_char(l.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, l.branch_id, l.created_at,
            trim(l.first_name || ' ' || l.last_name || ' ' || COALESCE(l.email::text, '') || ' ' || l.lead_no) AS search
            FROM leads l
            JOIN branches b ON b.id = l.branch_id
            LEFT JOIN countries co ON co.id = l.destination_country_id
            LEFT JOIN staff_users o ON o.id = l.assigned_to
            LEFT JOIN lead_sources src ON src.id = l.source_id"#
        }
        "clients" => {
            r#"SELECT jsonb_build_object(
              'id', c.id, 'ref', c.client_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'email', COALESCE(c.email::text, ''), 'status', c.status,
              'branch_id', c.branch_id, 'branch', b.name,
              'country_id', c.destination_country_id, 'country', COALESCE(co.name, ''),
              'owner_id', c.case_officer_id, 'owner', COALESCE(trim(o.first_name || ' ' || o.last_name), 'Unassigned'),
              'stage', COALESCE(s.name, ''),
              'created', to_char(c.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, c.branch_id, c.created_at,
            trim(c.first_name || ' ' || c.last_name || ' ' || COALESCE(c.email::text, '') || ' ' || c.client_no) AS search
            FROM clients c
            JOIN branches b ON b.id = c.branch_id
            LEFT JOIN countries co ON co.id = c.destination_country_id
            LEFT JOIN staff_users o ON o.id = c.case_officer_id
            LEFT JOIN stages s ON s.id = c.stage_id"#
        }
        "proposals" => {
            r#"SELECT jsonb_build_object(
              'id', p.id, 'ref', p.proposal_no,
              'name', COALESCE(trim(c.first_name || ' ' || c.last_name), trim(l.first_name || ' ' || l.last_name), ''),
              'status', p.status, 'amount', p.total_minor / 100.0, 'currency', p.currency,
              'branch_id', p.branch_id, 'branch', b.name,
              'country_id', p.country_id, 'country', COALESCE(co.name, ''),
              'owner_id', p.owner_id, 'owner', COALESCE(trim(o.first_name || ' ' || o.last_name), ''),
              'created', to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, p.branch_id, p.created_at,
            p.proposal_no || ' ' || COALESCE(trim(c.first_name || ' ' || c.last_name), trim(l.first_name || ' ' || l.last_name), '') AS search
            FROM proposals p
            JOIN branches b ON b.id = p.branch_id
            LEFT JOIN clients c ON c.id = p.client_id
            LEFT JOIN leads l ON l.id = p.lead_id
            LEFT JOIN countries co ON co.id = p.country_id
            LEFT JOIN staff_users o ON o.id = p.owner_id"#
        }
        "payments" => {
            r#"SELECT jsonb_build_object(
              'id', p.id, 'ref', p.payment_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'status', p.status, 'method', p.method, 'amount', p.amount_minor / 100.0, 'currency', p.currency,
              'branch_id', p.branch_id, 'branch', COALESCE(b.name, ''),
              'country_id', p.country_id, 'country', COALESCE(co.name, ''),
              'created', to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, p.branch_id, p.created_at,
            p.payment_no || ' ' || trim(c.first_name || ' ' || c.last_name) AS search
            FROM payments p
            JOIN clients c ON c.id = p.client_id
            LEFT JOIN branches b ON b.id = p.branch_id
            LEFT JOIN countries co ON co.id = p.country_id"#
        }
        "contracts" => {
            r#"SELECT jsonb_build_object(
              'id', t.id, 'ref', t.contract_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'status', t.status, 'kind', t.kind,
              'branch_id', t.branch_id, 'branch', COALESCE(b.name, ''),
              'country_id', t.country_id, 'country', COALESCE(co.name, ''),
              'created', to_char(t.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, t.branch_id, t.created_at,
            t.contract_no || ' ' || trim(c.first_name || ' ' || c.last_name) AS search
            FROM contracts t
            JOIN clients c ON c.id = t.client_id
            LEFT JOIN branches b ON b.id = t.branch_id
            LEFT JOIN countries co ON co.id = t.country_id"#
        }
        _ => {
            r#"SELECT jsonb_build_object(
              'id', i.id, 'ref', i.invoice_no, 'name', trim(c.first_name || ' ' || c.last_name),
              'status', i.status, 'amount', i.total_minor / 100.0, 'currency', i.currency,
              'branch_id', i.branch_id, 'branch', COALESCE(b.name, ''),
              'country_id', i.country_id, 'country', COALESCE(co.name, ''),
              'created', to_char(i.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD')
            ) AS row, i.branch_id, i.created_at,
            i.invoice_no || ' ' || trim(c.first_name || ' ' || c.last_name) AS search
            FROM invoices i
            JOIN clients c ON c.id = i.client_id
            LEFT JOIN branches b ON b.id = i.branch_id
            LEFT JOIN countries co ON co.id = i.country_id"#
        }
    }
}

pub fn master_select(list: &str) -> &'static str {
    match list {
        "document_types" => "SELECT jsonb_build_object('id', t.id, 'code', t.code, 'name', t.name, 'requires_expiry', t.requires_expiry, 'is_sensitive', t.is_sensitive, 'is_active', t.is_active) AS row, t.name AS sort FROM document_types t",
        "stages" => "SELECT jsonb_build_object('id', t.id, 'code', t.code, 'name', t.name, 'scope', t.scope, 'sort_order', t.sort_order, 'department', COALESCE(d.name, ''), 'department_id', t.department_id, 'is_active', t.is_active) AS row, t.scope || lpad(t.sort_order::text, 6, '0') AS sort FROM stages t LEFT JOIN departments d ON d.id = t.department_id",
        "programs" => "SELECT jsonb_build_object('id', t.id, 'name', t.name, 'school_id', t.school_id, 'school', s.name, 'level', COALESCE(t.level, ''), 'duration_months', t.duration_months, 'tuition', t.tuition_minor / 100.0, 'currency', COALESCE(t.currency, ''), 'is_active', t.is_active) AS row, t.name AS sort FROM programs t JOIN schools s ON s.id = t.school_id",
        "schools" => "SELECT jsonb_build_object('id', t.id, 'name', t.name, 'country_id', t.country_id, 'country', COALESCE(c.name, ''), 'city', COALESCE(t.city, ''), 'website', COALESCE(t.website, ''), 'is_active', t.is_active) AS row, t.name AS sort FROM schools t LEFT JOIN countries c ON c.id = t.country_id",
        "lead_sources" => "SELECT jsonb_build_object('id', t.id, 'code', t.code, 'name', t.name, 'is_active', t.is_active) AS row, t.name AS sort FROM lead_sources t",
        _ => "SELECT jsonb_build_object('id', t.id, 'code', t.iso2, 'name', t.name, 'dial_code', COALESCE(t.dial_code, ''), 'is_destination', t.is_destination, 'is_active', t.is_active) AS row, t.name AS sort FROM countries t",
    }
}

/// Sets or clears the middle name of one staff account.
pub async fn update_staff_middle_name<'e, E>(
    db: E,
    id: &str,
    middle_name: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query("UPDATE staff_users SET middle_name = NULLIF($2, '') WHERE id = $1::uuid")
        .bind(id)
        .bind(middle_name)
        .execute(db)
        .await
}

/// Clears a login lock and the failed login count of one staff account.
pub async fn unlock_staff_user<'e, E>(
    db: E,
    id: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE staff_users SET failed_login_count = 0, locked_until = NULL WHERE id = $1::uuid",
    )
    .bind(id)
    .execute(db)
    .await
}
