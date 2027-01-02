//! SQLx queries moved out of the application layer.

pub async fn billing_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT preferred_currency::text FROM portal_users WHERE id::text = $1")
            .bind(p0)
            .fetch_optional(__exec)
            .await
}

pub async fn billing_2<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT i.id::text AS id,
               i.invoice_no,
               i.status,
               i.currency::text AS currency,
               i.total_minor,
               COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)::bigint AS paid_minor,
               to_char(i.issued_on, 'YYYY-MM-DD') AS issued_on,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on,
               to_char(i.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM invoices i
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.client_id::text = $1 AND i.status <> 'draft'
        GROUP BY i.id
        ORDER BY i.created_at DESC, i.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_3<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT ii.id::text AS id,
               ii.invoice_id::text AS invoice_id,
               ii.description,
               ii.quantity,
               ii.unit_price_minor
        FROM invoice_items ii
        JOIN invoices i ON i.id = ii.invoice_id
        WHERE i.client_id::text = $1
        ORDER BY ii.sort_order ASC, ii.id ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_4<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.payment_no,
               p.invoice_id::text AS invoice_id,
               i.invoice_no,
               p.method,
               p.status,
               p.currency::text AS currency,
               p.amount_minor,
               p.reference_no,
               to_char(p.received_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS received_at,
               to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM payments p
        LEFT JOIN invoices i ON i.id = p.invoice_id
        WHERE p.client_id::text = $1
        ORDER BY COALESCE(p.received_at, p.created_at) DESC, p.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_5<'e, 'q, E, O>(
    __exec: E,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT DISTINCT ON (base_currency, quote_currency)
               base_currency::text AS base_currency,
               quote_currency::text AS quote_currency,
               rate::double precision AS rate,
               to_char(as_of AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS as_of
        FROM exchange_rates
        ORDER BY base_currency, quote_currency, as_of DESC
        "#,
    )
    .fetch_all(__exec)
    .await
}

pub async fn billing_6<'e, 'q, E, O>(
    __exec: E,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT id::text FROM document_types WHERE code IN ('payment_proof', 'bank_statement') AND is_active = TRUE ORDER BY (code = 'payment_proof') DESC LIMIT 1",
    )
    .fetch_optional(__exec)
    .await
}

pub async fn billing_7<'e, 'q, E, P0, P1, O>(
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
        SELECT p.id::text AS payment_id,
               p.payment_no,
               c.client_no,
               TRIM(CONCAT_WS(' ', c.first_name, c.last_name)) AS client_name,
               COALESCE(c.email::text, pu.email::text, '') AS client_email,
               i.invoice_no,
               p.method,
               p.status,
               p.currency::text AS currency,
               p.amount_minor,
               p.reference_no,
               to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS received_at,
               b.name AS branch_name
        FROM payments p
        JOIN clients c ON c.id = p.client_id
        LEFT JOIN portal_users pu ON pu.client_id = c.id
        LEFT JOIN branches b ON b.id = c.branch_id
        LEFT JOIN invoices i ON i.id = p.invoice_id
        WHERE p.id::text = $1 AND p.client_id::text = $2
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_8<'e, 'q, E, P0, P1, O>(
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
        SELECT i.id::text AS id,
               i.invoice_no,
               i.currency::text AS currency,
               i.total_minor,
               COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)::bigint AS paid_minor,
               COALESCE(c.email::text, pu.email::text, '') AS client_email
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        LEFT JOIN portal_users pu ON pu.client_id = c.id
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.id::text = $1 AND i.client_id::text = $2 AND i.status IN ('issued', 'partially_paid')
        GROUP BY i.id, c.email, pu.email
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_9<'e, 'q, E, P0, P1, P2>(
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
        INSERT INTO stripe_webhook_events (id, event_type, payload)
        VALUES ($1, $2, $3)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn billing_10<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6>(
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
                    INSERT INTO payments (
                        payment_no, client_id, invoice_id, method, status,
                        currency, amount_minor, stripe_payment_intent_id, reference_no, received_at
                    )
                    VALUES ($1, $2::uuid, $3::uuid, 'stripe', 'succeeded', $4, $5, $6, $7, now())
                    ON CONFLICT (stripe_payment_intent_id) DO NOTHING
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

pub async fn billing_11<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                    r#"
                    UPDATE invoices i
                    SET status = CASE
                        WHEN COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id = i.id AND p.status = 'succeeded'), 0) >= i.total_minor
                            THEN 'paid'
                        WHEN COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id = i.id AND p.status = 'succeeded'), 0) > 0
                            THEN 'partially_paid'
                        ELSE i.status
                    END
                    WHERE i.id::text = $1
                    "#,
                )
                .bind(p0)
                .execute(__exec)
                .await
}

pub async fn billing_12<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE stripe_webhook_events SET processed_at = now() WHERE id = $1")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn billing_13<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.proposal_no,
               p.status,
               p.currency::text AS currency,
               p.total_minor,
               to_char(p.valid_until, 'YYYY-MM-DD') AS valid_until,
               to_char(p.sent_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS sent_at,
               to_char(p.accepted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS accepted_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS owner_name,
               to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
               NULLIF(TRIM(v.content->>'title'), '') AS title
        FROM proposals p
        JOIN staff_users su ON su.id = p.owner_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        WHERE (
            p.client_id::text = $1
            OR (
              p.client_id IS NULL
              AND p.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $1
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $1)
              )
            )
          )
          AND p.status NOT IN ('draft', 'pending_approval')
        ORDER BY p.created_at DESC, p.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_14<'e, 'q, E, P0, P1, O>(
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
               p.proposal_no,
               p.status,
               p.currency::text AS currency,
               p.total_minor,
               to_char(p.valid_until, 'YYYY-MM-DD') AS valid_until,
               to_char(p.sent_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS sent_at,
               to_char(p.accepted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS accepted_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS owner_name,
               to_char(p.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
               NULLIF(TRIM(v.content->>'title'), '') AS title
        FROM proposals p
        JOIN staff_users su ON su.id = p.owner_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        WHERE p.id::text = $1 AND (
            p.client_id::text = $2
            OR (
              p.client_id IS NULL
              AND p.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          )
          AND p.status NOT IN ('draft', 'pending_approval')
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_15<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE proposals SET status = 'viewed' WHERE id::text = $1 AND status = 'sent'",
        )
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn billing_16<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT pv.id::text AS id,
               pv.version_no,
               pv.content,
               pv.subtotal_minor,
               pv.discount_minor,
               pv.tax_minor
        FROM proposal_versions pv
        JOIN proposals p ON p.id = pv.proposal_id
        WHERE p.id::text = $1
        ORDER BY (pv.id = p.current_version_id) DESC, pv.version_no DESC
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_17<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
                r#"
                SELECT id::text AS id, kind, description, quantity, unit_price_minor, discount_minor
                FROM proposal_items
                WHERE version_id::text = $1
                ORDER BY sort_order ASC, id ASC
                "#,
            )
            .bind(p0)
            .fetch_all(__exec)
            .await
}

pub async fn billing_18<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
                r#"
                SELECT id::text AS id, label, amount_minor, to_char(due_on, 'YYYY-MM-DD') AS due_on
                FROM proposal_payment_milestones
                WHERE version_id::text = $1
                ORDER BY sort_order ASC, id ASC
                "#,
            )
            .bind(p0)
            .fetch_all(__exec)
            .await
}

pub async fn billing_19<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT pe.id::text AS id,
               pe.event_type,
               pe.actor_type,
               pv.version_no,
               to_char(pe.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at
        FROM proposal_events pe
        LEFT JOIN proposal_versions pv ON pv.id = pe.version_id
        WHERE pe.proposal_id::text = $1
        ORDER BY pe.occurred_at ASC, pe.id ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_20<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<Option<String>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar::<_, String>(
            "SELECT t.name FROM proposals p JOIN proposal_templates t ON t.id = p.template_id WHERE p.id::text = $1",
        )
        .bind(p0)
        .fetch_optional(__exec)
        .await
}

pub async fn billing_21<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT pc.id::text AS id,
               pc.author_type,
               CASE pc.author_type
                   WHEN 'staff' THEN COALESCE(
                       (SELECT TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) FROM staff_users su WHERE su.id = pc.author_id),
                       'Consultant'
                   )
                   ELSE COALESCE(
                       (SELECT TRIM(CONCAT_WS(' ', c.first_name, c.last_name))
                        FROM portal_users pu JOIN clients c ON c.id = pu.client_id
                        WHERE pu.id = pc.author_id),
                       'You'
                   )
               END AS author_name,
               pc.body,
               pc.is_revision_request,
               to_char(pc.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
               pc.section
        FROM proposal_comments pc
        WHERE pc.proposal_id::text = $1
        ORDER BY pc.created_at ASC, pc.id ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_22<'e, 'q, E, P0, P1, O>(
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
        "SELECT id::text FROM proposals WHERE id::text = $1 AND (
            proposals.client_id::text = $2
            OR (
              proposals.client_id IS NULL
              AND proposals.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          ) AND status NOT IN ('draft', 'pending_approval')",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_23<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT current_version_id::text, status, owner_id::text, proposal_no FROM proposals WHERE id::text = $1 AND (
            proposals.client_id::text = $2
            OR (
              proposals.client_id IS NULL
              AND proposals.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          ) AND status NOT IN ('draft', 'pending_approval')",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_24<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
        r#"
        INSERT INTO proposal_comments (proposal_id, version_id, author_type, author_id, body, is_revision_request, section)
        VALUES ($1::uuid, NULLIF($2, '')::uuid, 'portal', $3::uuid, $4, $5, $6)
        RETURNING id::text
        "#,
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

pub async fn billing_25<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET status = 'negotiation' WHERE id::text = $1 AND status IN ('approved', 'sent', 'viewed', 'negotiation', 'accepted')")
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn billing_26<'e, 'q, E, P0, P1, P2, P3, P4>(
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
        INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id, meta)
        VALUES ($1::uuid, NULLIF($2, '')::uuid, $3, 'portal', $4::uuid, $5)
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

pub async fn billing_27<'e, 'q, E, P0, P1, P2, P3, P4, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4,
) -> Result<O, sqlx::Error>
where
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P4: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar(
        r#"
        INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
        VALUES ('staff', $1::uuid, $2, $3, $4, $5)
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

pub async fn billing_28<'e, 'q, E, P0, O>(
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
               evidence_hash
        FROM proposal_signatures
        WHERE proposal_id::text = $1
        ORDER BY signed_at ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_29<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT status, proposal_no, current_version_id::text FROM proposals WHERE id::text = $1 AND (
            proposals.client_id::text = $2
            OR (
              proposals.client_id IS NULL
              AND proposals.lead_id IN (
                SELECT l.id FROM leads l
                WHERE l.converted_client_id::text = $2
                   OR l.id = (SELECT c.lead_id FROM clients c WHERE c.id::text = $2)
              )
            )
          )",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_30<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM proposal_events WHERE proposal_id::text = $1 AND actor_type = 'portal' AND event_type IN ('client_accepted', 'accepted'))",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn billing_31<'e, 'q, E, P0, P1, O>(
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
        "SELECT EXISTS (SELECT 1 FROM proposal_signatures WHERE proposal_id::text = $1 AND signer_type = 'portal' AND signer_id = $2::uuid)",
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn billing_32<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT content FROM proposal_versions WHERE id::text = $1")
                .bind(p0)
                .fetch_optional(__exec)
                .await
}

pub async fn billing_33<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        UPDATE proposals
        SET status = 'accepted',
            accepted_at = COALESCE(accepted_at, now())
        WHERE id::text = $1
          AND status IN ('approved', 'sent', 'viewed', 'negotiation', 'accepted')
        RETURNING status, to_char(accepted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), owner_id::text
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_34<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6>(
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
        INSERT INTO proposal_signatures (
            proposal_id, signer_type, signer_id, ip_address, user_agent,
            evidence_hash, signer_name, signature_data, consent_accepted
        )
        VALUES ($1::uuid, 'portal', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7, TRUE)
        ON CONFLICT (proposal_id, signer_type, signer_id) DO NOTHING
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

pub async fn billing_35<'e, 'q, E, P0, P1, P2>(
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
            INSERT INTO proposal_events (proposal_id, event_type, actor_type, actor_id, meta)
            VALUES ($1::uuid, 'client_accepted', 'portal', $2::uuid, jsonb_build_object('signed', true, 'signer_name', $3::text))
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn billing_36<'e, 'q, E, P0, P1, P2, O>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<O, sqlx::Error>
where
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar(
            r#"
            INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
            VALUES ('staff', $1::uuid, 'proposal_accepted', $2, 'The client signed and confirmed this proposal in the client portal.', $3)
        RETURNING id::text
        "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .fetch_one(__exec)
        .await
}

pub async fn billing_37<'e, 'q, E, P0, O>(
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
               contract_no,
               kind,
               status,
               version_no,
               to_char(starts_on, 'YYYY-MM-DD') AS starts_on,
               to_char(expires_on, 'YYYY-MM-DD') AS expires_on,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM contracts
        WHERE client_id::text = $1 AND status <> 'draft'
        ORDER BY created_at DESC, id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_38<'e, 'q, E, P0, P1, O>(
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
        SELECT id::text AS id,
               contract_no,
               kind,
               status,
               version_no,
               content,
               to_char(starts_on, 'YYYY-MM-DD') AS starts_on,
               to_char(expires_on, 'YYYY-MM-DD') AS expires_on,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM contracts
        WHERE id::text = $1 AND client_id::text = $2
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_39<'e, 'q, E, P0, O>(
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
               evidence_hash
        FROM contract_signatures
        WHERE contract_id::text = $1
        ORDER BY signed_at ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn billing_40<'e, 'q, E, P0, P1, O>(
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
        SELECT contract_no, status, content, signed_at::text
        FROM contracts
        WHERE id::text = $1 AND client_id::text = $2
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn billing_41<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6>(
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
        VALUES ($1::uuid, 'portal', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7)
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

pub async fn billing_42<'e, 'q, E, P0, P1, O>(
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
        UPDATE contracts
        SET status = 'signed', signed_at = now()
        WHERE id::text = $1 AND client_id::text = $2
        RETURNING to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI')
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}
