//! SQLx queries moved out of the application layer.

pub async fn invoices_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM payments WHERE invoice_id = $1::uuid)")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn invoices_2<'e, 'q, E, P0>(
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

pub async fn invoices_3<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM invoices WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn invoices_4<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8>(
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
        r#"
        UPDATE invoices
        SET client_id = $2::uuid,
            proposal_id = $3::uuid,
            contract_id = $4::uuid,
            status = $5,
            currency = $6,
            total_minor = $7,
            issued_on = CASE
              WHEN $5 = 'issued' THEN COALESCE($8::date, CURRENT_DATE)
              ELSE $8::date
            END,
            due_on = $9::date
        WHERE id = $1::uuid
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
    .execute(__exec)
    .await
}

pub async fn invoices_5<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE invoices SET status = $2, due_on = $3::date WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn invoices_6<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, O>(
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
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(invoice_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM invoices
          WHERE invoice_no ~ ('^INV-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-[0-9]+$')
        )
        INSERT INTO invoices (
          invoice_no, client_id, proposal_id, contract_id, status, currency, total_minor,
          issued_on, due_on, created_by
        )
        SELECT 'INV-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               $3::uuid,
               $4,
               $5,
               $6,
               CASE
                 WHEN $4 = 'issued' THEN COALESCE($7::date, CURRENT_DATE)
                 ELSE $7::date
               END,
               $8::date,
               $9::uuid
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
    .fetch_one(__exec)
    .await
}

pub async fn invoices_7<'e, 'q, E, P0, P1, P2, P3, P4>(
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
            INSERT INTO invoice_items (
              invoice_id, description, quantity, unit_price_minor, sort_order
            )
            VALUES ($1::uuid, $2, $3, $4, $5)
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

pub async fn invoices_8<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM invoice_items WHERE invoice_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn invoices_9<'e, 'q, E, P0, P1, P2, P3, P4>(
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
            INSERT INTO invoice_items (
              invoice_id, description, quantity, unit_price_minor, sort_order
            )
            VALUES ($1::uuid, $2, $3, $4, $5)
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

pub async fn invoices_10<'e, 'q, E, P0, P1, O>(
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
        SELECT i.id::text AS id,
               i.invoice_no,
               i.client_id::text AS client_id,
               trim(c.first_name || ' ' || c.last_name) AS client_name,
               i.proposal_id::text AS proposal_id,
               i.contract_id::text AS contract_id,
               i.status,
               trim(i.currency) AS currency,
               i.total_minor,
               paid.amount AS paid_minor,
               GREATEST(i.total_minor - paid.amount, 0) AS outstanding_minor,
               to_char(i.issued_on, 'YYYY-MM-DD') AS issued_on,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on,
               COALESCE(stripe.stripe, 'none') AS stripe
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        LEFT JOIN LATERAL (
          SELECT COALESCE((
            SELECT SUM(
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
            )
            FROM payments p
            WHERE p.invoice_id = i.id
          ), 0)::bigint AS amount
        ) paid ON TRUE
        LEFT JOIN LATERAL (
          SELECT CASE p.status
                   WHEN 'succeeded' THEN 'paid'
                   WHEN 'failed' THEN 'failed'
                   ELSE 'none'
                 END AS stripe
          FROM payments p
          WHERE p.invoice_id = i.id AND p.method = 'stripe'
          ORDER BY p.created_at DESC, p.id DESC
          LIMIT 1
        ) stripe ON TRUE
        WHERE c.branch_id = $1::uuid
          AND ($2::text IS NULL OR i.id::text = $2)
        ORDER BY i.created_at DESC, i.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn invoices_11<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT invoice_id::text AS invoice_id,
               description,
               quantity,
               unit_price_minor
        FROM invoice_items
        WHERE invoice_id::text = ANY($1::text[])
        ORDER BY sort_order, id
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn invoices_12<'e, 'q, E, P0, P1, O>(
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
        SELECT i.status,
               i.total_minor,
               i.client_id::text,
               i.proposal_id::text,
               trim(i.currency),
               to_char(i.issued_on, 'YYYY-MM-DD'),
               to_char(i.due_on, 'YYYY-MM-DD')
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

pub async fn invoices_13<'e, 'q, E, P0, O>(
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
        SELECT COALESCE(SUM(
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
        ), 0)::bigint
        FROM payments p
        WHERE p.invoice_id = $1::uuid
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn invoices_14<'e, 'q, E, P0, P1, O>(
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
        SELECT COALESCE(SUM(amount_minor), 0)::bigint
        FROM payments
        WHERE invoice_id = $1::uuid
          AND status = 'pending'
          AND ($2::text IS NULL OR id::text <> $2)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn invoices_15<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT status, total_minor FROM invoices WHERE id = $1::uuid")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn invoices_16<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE invoices SET status = $2 WHERE id = $1::uuid")
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn invoices_17<'e, 'q, E, P0, O>(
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
          AND r.code IN ('admin', 'accountant', 'accounting_manager')
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'accounting_manager' THEN 1
                   ELSE 2
                 END,
                 a.is_primary DESC
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn invoices_18<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT 1 FROM clients WHERE id = $1::uuid AND branch_id = $2::uuid")
            .bind(p0)
            .bind(p1)
            .fetch_optional(__exec)
            .await
}

pub async fn invoices_19<'e, 'q, E, P0, P1, P2, O>(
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
        SELECT 1 FROM proposals
        WHERE id = $1::uuid AND client_id = $2::uuid AND branch_id = $3::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_optional(__exec)
    .await
}

pub async fn invoices_20<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT 1 FROM contracts WHERE id = $1::uuid AND client_id = $2::uuid")
            .bind(p0)
            .bind(p1)
            .fetch_optional(__exec)
            .await
}

pub async fn invoices_21<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT contract_id::text FROM invoices WHERE id = $1::uuid")
        .bind(p0)
        .fetch_one(__exec)
        .await
}
