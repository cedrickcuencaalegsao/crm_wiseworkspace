//! SQLx queries moved out of the application layer.

pub async fn payments_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT id, payment_id, invoice_id, client_id, client_name, currency,
               amount_minor, kind, method, status, note, at
        FROM (
          SELECT p.id::text AS id,
                 p.id::text AS payment_id,
                 p.invoice_id::text AS invoice_id,
                 p.client_id::text AS client_id,
                 trim(c.first_name || ' ' || c.last_name) AS client_name,
                 trim(p.currency) AS currency,
                 p.amount_minor,
                 'payment' AS kind,
                 p.method,
                 p.status,
                 COALESCE(NULLIF(p.reference_no, ''), p.method) AS note,
                 to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS at,
                 COALESCE(p.received_at, p.created_at) AS sort_at
          FROM payments p
          JOIN clients c ON c.id = p.client_id
          WHERE c.branch_id = $1::uuid
          UNION ALL
          SELECT r.id::text,
                 p.id::text,
                 p.invoice_id::text,
                 p.client_id::text,
                 trim(c.first_name || ' ' || c.last_name),
                 trim(p.currency),
                 r.amount_minor,
                 'refund',
                 p.method,
                 r.status,
                 COALESCE(NULLIF(r.reason, ''), 'Refund'),
                 to_char(r.created_at, 'YYYY-MM-DD'),
                 r.created_at
          FROM refunds r
          JOIN payments p ON p.id = r.payment_id
          JOIN clients c ON c.id = p.client_id
          WHERE c.branch_id = $1::uuid AND r.status = 'succeeded'
        ) ledger
        ORDER BY sort_at DESC, id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn payments_2<'e, 'q, E, P0, P1, P2, P3, P4, P5>(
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
        r#"
        UPDATE payments
        SET method = $2,
            status = $3,
            amount_minor = $4,
            reference_no = $5,
            received_at = CASE
              WHEN $3 = 'succeeded' THEN COALESCE($6::timestamptz, received_at, now())
              ELSE $6::timestamptz
            END
        WHERE id = $1::uuid
        "#,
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

pub async fn payments_3<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM refunds WHERE payment_id = $1::uuid)")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn payments_4<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("SELECT set_config('app.current_user_id', $1, true)")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn payments_5<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM payments WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn payments_6<'e, 'q, E, P0, O>(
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
        SELECT COALESCE(SUM(amount_minor), 0)::bigint
        FROM refunds
        WHERE payment_id = $1::uuid AND status = 'succeeded'
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn payments_7<'e, 'q, E, P0, P1, P2, P3>(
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
        INSERT INTO refunds (payment_id, amount_minor, reason, status, created_by)
        VALUES ($1::uuid, $2, $3, 'succeeded', $4::uuid)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .execute(__exec)
    .await
}

pub async fn payments_8<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE payments SET status = $2 WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn payments_9<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8, p9: P9,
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
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(payment_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM payments
          WHERE payment_no ~ ('^PAY-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-[0-9]+$')
        )
        INSERT INTO payments (
          payment_no, client_id, invoice_id, proposal_id, method, status, currency,
          amount_minor, reference_no, received_at, recorded_by
        )
        SELECT 'PAY-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               $3::uuid,
               $4,
               $5,
               $6,
               $7,
               $8,
               CASE
                 WHEN $5 = 'succeeded' THEN COALESCE($9::timestamptz, now())
                 ELSE $9::timestamptz
               END,
               $10::uuid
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
    .fetch_one(__exec)
    .await
}

pub async fn payments_10<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT total_minor FROM invoices WHERE id = $1::uuid")
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn payments_11<'e, 'q, E, P0, P1, P2, O>(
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
        r#"
        SELECT EXISTS(
          SELECT 1 FROM payments
          WHERE invoice_id = $1::uuid
            AND reference_no = $2
            AND ($3::text IS NULL OR id::text <> $3)
        )
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_one(__exec)
    .await
}

pub async fn payments_12<'e, 'q, E, P0, P1, O>(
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
        SELECT i.status, i.client_id::text, i.proposal_id::text, trim(i.currency)
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        WHERE i.id = $1::uuid AND c.branch_id = $2::uuid
        FOR UPDATE OF i
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn payments_13<'e, 'q, E, P0, P1, O>(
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
        SELECT p.invoice_id::text,
               p.amount_minor,
               p.method,
               p.status,
               NULLIF(p.reference_no, ''),
               to_char(p.received_at, 'YYYY-MM-DD"T"HH24:MI:SSOF')
        FROM payments p
        JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid AND c.branch_id = $2::uuid
        FOR UPDATE OF p
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn payments_14<'e, 'q, E, P0, P1, O>(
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
        SELECT p.id::text AS id,
               p.payment_no,
               p.invoice_id::text AS invoice_id,
               p.client_id::text AS client_id,
               trim(c.first_name || ' ' || c.last_name) AS client_name,
               trim(p.currency) AS currency,
               p.amount_minor,
               p.method,
               p.status,
               COALESCE(p.reference_no, '') AS reference_no,
               to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS received_at,
               COALESCE((
                 SELECT SUM(r.amount_minor)
                 FROM refunds r
                 WHERE r.payment_id = p.id AND r.status = 'succeeded'
               ), 0)::bigint AS refunded_minor
        FROM payments p
        JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid AND c.branch_id = $2::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}
