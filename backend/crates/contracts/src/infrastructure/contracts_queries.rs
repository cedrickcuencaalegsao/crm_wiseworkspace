//! SQLx queries moved out of the application layer.

pub async fn contracts_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT a.branch_id::text, r.code::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
          AND r.code IN (
            'admin', 'accountant', 'accounting_manager', 'sales_manager', 'case_officer',
            'documentation_officer', 'documentation_manager'
          )
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'accounting_manager' THEN 1
                   WHEN 'sales_manager' THEN 2
                   WHEN 'documentation_manager' THEN 3
                   WHEN 'accountant' THEN 4
                   WHEN 'case_officer' THEN 5
                   ELSE 6
                 END,
                 a.is_primary DESC
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn contracts_2<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
    sqlx::query_as(sqlx::AssertSqlSafe(c0))
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .bind(p4)
        .bind(p5)
        .fetch_all(__exec)
        .await
}

pub async fn contracts_3<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT id::text AS id,
               signer_type,
               signer_name,
               signature_data,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               evidence_hash,
               host(ip_address) AS ip_address
        FROM contract_signatures
        WHERE contract_id::text = $1
        ORDER BY signed_at ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn contracts_4<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT content FROM contracts WHERE id::text = $1")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn contracts_5<'e, 'q, E, P0, P1, O>(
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
        SELECT c.id::text AS id,
               trim(c.first_name || ' ' || c.last_name) AS name,
               c.email::text AS email
        FROM clients c
        WHERE ($1 OR c.branch_id::text = $2)
        ORDER BY name ASC, c.id ASC
        LIMIT 1000
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn contracts_6<'e, 'q, E, P0, P1, P2, O>(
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
        "SELECT 1 FROM clients WHERE id = $1::uuid AND ($2 OR branch_id::text = $3)",
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_optional(__exec)
    .await
}

pub async fn contracts_7<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT 1 FROM proposals WHERE id = $1::uuid AND client_id = $2::uuid")
                .bind(p0)
                .bind(p1)
                .fetch_optional(__exec)
                .await
}

pub async fn contracts_8<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7,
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
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(contract_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM contracts
          WHERE contract_no ~ ('^CT-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-[0-9]+$')
        )
        INSERT INTO contracts (contract_no, client_id, proposal_id, kind, status, content, starts_on, expires_on, created_by)
        SELECT 'CT-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid, $2::uuid, $3, $4, $5, $6::date, $7::date, $8::uuid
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
    .fetch_one(__exec)
    .await
}

pub async fn contracts_9<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE contracts SET status = 'sent' WHERE id::text = $1 AND status = 'draft'")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn contracts_10<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar(
        r#"
        INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
        SELECT 'portal', pu.id, 'contract_sent',
               'Contract ' || k.contract_no || ' is ready for your signature',
               'Please review and sign your contract in the client portal.',
               '/portal/contracts/' || k.id::text
        FROM contracts k
        JOIN portal_users pu ON pu.client_id = k.client_id
        WHERE k.id::text = $1
        RETURNING id::text
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn contracts_11<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contract_signatures WHERE contract_id::text = $1 AND signer_type = 'staff')",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn contracts_12<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT content FROM contracts WHERE id::text = $1")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn contracts_13<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6>(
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
        r#"
        INSERT INTO contract_signatures (
            contract_id, signer_type, signer_id, ip_address, user_agent,
            evidence_hash, signer_name, signature_data
        )
        VALUES ($1::uuid, 'staff', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7)
        ON CONFLICT (contract_id, signer_type, signer_id) DO NOTHING
        "#,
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

// SQL text moved out of the upper layers.
pub(crate) const CONTRACT_SELECT: &str = r#"
    SELECT k.id::text AS id,
           k.contract_no,
           k.client_id::text AS client_id,
           trim(c.first_name || ' ' || c.last_name) AS client_name,
           k.proposal_id::text AS proposal_id,
           p.proposal_no,
           k.kind,
           k.status,
           k.version_no,
           to_char(k.starts_on, 'YYYY-MM-DD') AS starts_on,
           to_char(k.expires_on, 'YYYY-MM-DD') AS expires_on,
           to_char(k.signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
           to_char(k.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
           COALESCE(b.name, '') AS branch,
           (SELECT COUNT(*) FROM contract_signatures s WHERE s.contract_id = k.id) AS signature_count,
           (SELECT s.signer_name FROM contract_signatures s WHERE s.contract_id = k.id
             ORDER BY s.signed_at ASC LIMIT 1) AS signer_name
    FROM contracts k
    JOIN clients c ON c.id = k.client_id
    LEFT JOIN proposals p ON p.id = k.proposal_id
    LEFT JOIN branches b ON b.id = COALESCE(k.branch_id, c.branch_id)
"#;
