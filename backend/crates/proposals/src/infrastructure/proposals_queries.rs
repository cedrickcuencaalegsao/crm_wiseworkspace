//! SQLx queries moved out of the application layer.

pub async fn proposals_1<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT 1 FROM proposals WHERE id = $1::uuid AND branch_id = $2::uuid FOR UPDATE",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_2<'e, 'q, E, P0, O>(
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
        SELECT EXISTS(SELECT 1 FROM contracts WHERE proposal_id = $1::uuid)
            OR EXISTS(SELECT 1 FROM invoices WHERE proposal_id = $1::uuid)
            OR EXISTS(SELECT 1 FROM payments WHERE proposal_id = $1::uuid)
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn proposals_3<'e, 'q, E, P0>(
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

pub async fn proposals_4<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET current_version_id = NULL WHERE id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn proposals_5<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM proposal_approvals WHERE proposal_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn proposals_6<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM proposal_events WHERE proposal_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn proposals_7<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM proposal_comments WHERE proposal_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn proposals_8<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM proposal_versions WHERE proposal_id = $1::uuid")
        .bind(p0)
        .execute(__exec)
        .await
}

pub async fn proposals_9<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM proposals WHERE id = $1::uuid AND branch_id = $2::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_10<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(proposal_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM proposals
          WHERE proposal_no LIKE 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-%'
        )
        INSERT INTO proposals (
          proposal_no, client_id, branch_id, template_id, owner_id, status, currency, total_minor
        )
        SELECT 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               (SELECT id FROM proposal_templates WHERE name = $3 AND is_active LIMIT 1),
               $4::uuid,
               'draft',
               $5,
               $6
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
    .fetch_one(__exec)
    .await
}

pub async fn proposals_11<'e, 'q, E, P0, P1, P2, P3, P4, O>(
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
        INSERT INTO proposal_versions (
          proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
          total_minor, currency, is_locked, created_by
        )
        VALUES ($1::uuid, 1, $2, $3, 0, 0, $3, $4, FALSE, $5::uuid)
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

pub async fn proposals_12<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO proposal_items (
          version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
        )
        VALUES ($1::uuid, 'fee', 'Professional fees', 1, $2, 0, 0)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn proposals_13<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET current_version_id = $2::uuid WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_14<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
            "SELECT COALESCE(MAX(version_no), 0) + 1 FROM proposal_versions WHERE proposal_id = $1::uuid",
        )
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn proposals_15<'e, 'q, E, P0, P1, P2, P3, P4, P5, O>(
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
            INSERT INTO proposal_versions (
              proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
              total_minor, currency, is_locked, created_by
            )
            SELECT $1::uuid, $2,
                   $3 || COALESCE(
                     (SELECT jsonb_build_object('summary', old.content->'summary')
                      FROM proposal_versions old
                      WHERE old.id = $6::uuid AND old.content ? 'summary'),
                     '{}'::jsonb
                   ),
                   $4, 0, 0, $4, $5, FALSE, owner_id
            FROM proposals WHERE id = $1::uuid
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

pub async fn proposals_16<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                r#"
                INSERT INTO proposal_items (
                  version_id, kind, program_id, service_id, package_id, description,
                  quantity, unit_price_minor, discount_minor, sort_order
                )
                SELECT $1::uuid, kind, program_id, service_id, package_id, description,
                       quantity, unit_price_minor, discount_minor, sort_order
                FROM proposal_items WHERE version_id = $2::uuid
                "#,
            )
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn proposals_17<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET current_version_id = $2::uuid WHERE id = $1::uuid")
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn proposals_18<'e, 'q, E, P0, P1, P2, P3>(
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
            UPDATE proposal_versions
            SET content = content || $2,
                subtotal_minor = $3,
                total_minor = $3,
                currency = $4
            WHERE id = $1::uuid AND is_locked = FALSE
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .execute(__exec)
        .await
}

pub async fn proposals_19<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("DELETE FROM proposal_items WHERE version_id = $1::uuid")
                .bind(p0)
                .execute(__exec)
                .await
}

pub async fn proposals_20<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET currency = $2, total_minor = $3 WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn proposals_21<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            r#"
            UPDATE proposals
            SET template_id = (
              SELECT id FROM proposal_templates WHERE name = $2 AND is_active LIMIT 1
            )
            WHERE id = $1::uuid
            "#,
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_22<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                r#"
                UPDATE proposals
                SET status = 'sent', sent_at = COALESCE(sent_at, now())
                WHERE id = $1::uuid
                "#,
            )
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn proposals_23<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                r#"
                UPDATE proposals
                SET status = 'accepted', accepted_at = COALESCE(accepted_at, now())
                WHERE id = $1::uuid
                "#,
            )
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn proposals_24<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                r#"
                UPDATE proposal_approvals
                SET status = 'approved', decided_at = now(), approver_id = $2::uuid
                WHERE id = (
                  SELECT id FROM proposal_approvals
                  WHERE proposal_id = $1::uuid AND status = 'pending'
                  ORDER BY level_no
                  LIMIT 1
                )
                "#,
            )
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn proposals_25<'e, 'q, E, P0>(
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
        FROM proposals p
        JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid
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

pub async fn proposals_26<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT COALESCE(p.client_id::text, ''), COALESCE(trim(c.email::text), '')
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_27<'e, 'q, E, P0, O>(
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
              AND payload->>'event' = 'proposal_sent'
              AND payload->>'proposal_id' = $1
              AND status IN ('queued', 'running')
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn proposals_28<'e, 'q, E, P0, P1>(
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
                jsonb_build_object(
                    'event', 'proposal_sent',
                    'proposal_id', $1::text,
                    'client_id', $2::text
                )
            )
            "#,
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_29<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT COALESCE(p.client_id::text, ''), COALESCE(trim(c.email::text), '')
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_30<'e, 'q, E, P0, O>(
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
              AND payload->>'event' = 'proposal_approved'
              AND payload->>'proposal_id' = $1
              AND status IN ('queued', 'running', 'succeeded')
        )
        "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn proposals_31<'e, 'q, E, P0, P1>(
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
                jsonb_build_object(
                    'event', 'proposal_approved',
                    'proposal_id', $1::text,
                    'client_id', $2::text
                )
            )
            "#,
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_32<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar("SELECT COUNT(*) FROM proposal_approvals WHERE version_id = $1::uuid")
            .bind(p0)
            .fetch_one(__exec)
            .await
}

pub async fn proposals_33<'e, 'q, E, P0, P1, P2, P3>(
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
            INSERT INTO proposal_approvals (proposal_id, version_id, level_no, approver_id, status)
            VALUES ($1::uuid, $2::uuid, $3, $4::uuid, 'pending')
            ON CONFLICT (version_id, level_no) DO NOTHING
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .execute(__exec)
        .await
}

pub async fn proposals_34<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        SELECT s.id::text
        FROM staff_assignments a
        JOIN staff_users s ON s.id = a.staff_id
        JOIN roles r ON r.id = a.role_id AND r.code = 'sales_manager'
        WHERE a.branch_id = $1::uuid
        ORDER BY a.is_primary DESC, s.email
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_35<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM proposal_approvals WHERE proposal_id = $1::uuid AND status = 'approved'",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn proposals_36<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET status = $2 WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_37<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE proposal_versions SET is_locked = TRUE WHERE id = $1::uuid AND is_locked = FALSE",
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn proposals_38<'e, 'q, E, P0, P1, P2, P3>(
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
        INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id)
        VALUES ($1::uuid, $2::uuid, $3, 'staff', $4::uuid)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .execute(__exec)
    .await
}

pub async fn proposals_39<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        UPDATE proposal_approvals
        SET status = 'rejected', decided_at = COALESCE(decided_at, now())
        WHERE proposal_id = $1::uuid AND status = 'pending'
        "#,
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn proposals_40<'e, 'q, E, P0, P1, P2, P3>(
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
            INSERT INTO proposal_items (
              version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
            )
            VALUES ($1::uuid, 'fee', $2, 1, $3, 0, $4)
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .execute(__exec)
        .await
}

pub async fn proposals_41<'e, 'q, E, P0, P1, O>(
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
        SELECT p.status,
               trim(p.currency),
               p.total_minor,
               COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0),
               COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no),
               COALESCE(NULLIF(v.content->>'template', ''), t.name, ''),
               COALESCE(v.content->>'signature', ''),
               v.id::text,
               COALESCE(v.is_locked, FALSE)
        FROM proposals p
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        LEFT JOIN proposal_templates t ON t.id = p.template_id
        WHERE p.id = $1::uuid AND p.branch_id = $2::uuid
        FOR UPDATE OF p
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_42<'e, 'q, E, P0, P1, P2, O>(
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
        SELECT p.id::text AS id,
               p.proposal_no,
               COALESCE(p.client_id::text, '') AS client_id,
               COALESCE(NULLIF(trim(c.first_name || ' ' || c.last_name), ''),
                        trim(ld.first_name || ' ' || ld.last_name), '') AS client_name,
               COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) AS title,
               COALESCE(NULLIF(v.content->>'template', ''), t.name, '') AS template,
               p.status,
               trim(p.currency) AS currency,
               p.total_minor AS price,
               COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0) AS discount_pct,
               COALESCE(v.content->>'signature', '') AS signature,
               v.id::text AS version_id,
               (
                 SELECT COUNT(*)
                 FROM proposal_approvals a
                 WHERE a.proposal_id = p.id AND a.status = 'approved'
               ) AS approvals_done
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        LEFT JOIN leads ld ON ld.id = p.lead_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        LEFT JOIN proposal_templates t ON t.id = p.template_id
        WHERE p.branch_id = $1::uuid
          AND ($2::text IS NULL OR p.id::text = $2)
          AND (
            $3::text IS NULL
            OR p.proposal_no ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(trim(c.first_name || ' ' || c.last_name), ''),
                        trim(ld.first_name || ' ' || ld.last_name), '') ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(v.content->>'template', ''), t.name, '') ILIKE $3 ESCAPE '\'
            OR (CASE p.status
                  WHEN 'pending_approval' THEN 'pending'
                  WHEN 'accepted' THEN 'confirmed'
                  WHEN 'negotiation' THEN 'revision'
                  ELSE p.status
                END) ILIKE $3 ESCAPE '\'
          )
        ORDER BY p.created_at DESC, p.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_43<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT version_id::text AS version_id,
               description AS name,
               (unit_price_minor * quantity - discount_minor) AS amount
        FROM proposal_items
        WHERE version_id::text = ANY($1::text[])
        ORDER BY sort_order, id
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_44<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT proposal_id::text AS proposal_id,
               version_no AS version,
               COALESCE(NULLIF(content->>'note', ''), NULLIF(content->>'title', ''), '') AS note,
               to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at
        FROM proposal_versions
        WHERE proposal_id::text = ANY($1::text[])
        ORDER BY version_no
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_45<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.proposal_id::text AS proposal_id,
               c.id::text AS id,
               CASE
                 WHEN c.author_type = 'staff' THEN COALESCE(trim(u.first_name || ' ' || u.last_name), 'Staff')
                 ELSE 'Portal'
               END AS author,
               c.body,
               to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at,
               c.is_revision_request,
               c.section
        FROM proposal_comments c
        LEFT JOIN staff_users u ON c.author_type = 'staff' AND u.id = c.author_id
        WHERE c.proposal_id::text = ANY($1::text[])
        ORDER BY c.created_at, c.id
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_46<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT proposal_id::text AS proposal_id,
               id::text AS id,
               signer_type,
               signer_name,
               signature_data,
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               evidence_hash
        FROM proposal_signatures
        WHERE proposal_id::text = ANY($1::text[])
        ORDER BY signed_at ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_47<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT p.id::text AS proposal_id,
               l.id::text AS id,
               l.lead_no,
               l.first_name,
               COALESCE(l.middle_name, '') AS middle_name,
               l.last_name,
               COALESCE(l.email::text, '') AS email,
               COALESCE(l.phone, '') AS phone,
               COALESCE(to_char(l.date_of_birth, 'YYYY-MM-DD'), '') AS date_of_birth,
               COALESCE(nat.name, '') AS nationality,
               COALESCE(res.name, '') AS residence,
               COALESCE(l.home_address, '') AS home_address,
               COALESCE(l.preferred_language, '') AS preferred_language,
               COALESCE(l.timezone, '') AS timezone,
               COALESCE(l.social_media->>'facebook', '') AS facebook,
               COALESCE(l.social_media->>'instagram', '') AS instagram,
               COALESCE(l.social_media->>'tiktok', '') AS tiktok,
               COALESCE(l.social_media->>'linkedin', '') AS linkedin,
               COALESCE(src.name, '') AS source,
               COALESCE(l.interest, '') AS interest,
               COALESCE(l.inquiry_type, '') AS inquiry_type,
               COALESCE(l.inquiry_other, '') AS inquiry_other,
               COALESCE(dst.name, '') AS destination,
               COALESCE(st.name, CASE WHEN l.status = 'qualified' THEN 'Under Internal Review' ELSE initcap(l.status) END) AS stage,
               l.status,
               l.is_fsw,
               l.rank_score AS score,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS assignee_name,
               COALESCE(trim(creator.first_name || ' ' || creator.last_name), '') AS created_by_name,
               COALESCE(c.client_no, '') AS client_no,
               COALESCE(partner.name, '') AS partner_name,
               COALESCE(partner.kind, '') AS partner_kind,
               to_char(l.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS created_at,
               to_char(l.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS updated_at
        FROM proposals p
        JOIN leads l ON l.branch_id = p.branch_id
          AND l.id = COALESCE(
                p.lead_id,
                (SELECT cl.lead_id FROM clients cl WHERE cl.id = p.client_id),
                (SELECT l2.id FROM leads l2
                  WHERE l2.converted_client_id = p.client_id
                  ORDER BY l2.created_at DESC LIMIT 1)
              )
        LEFT JOIN lead_sources src ON src.id = l.source_id
        LEFT JOIN partner_institutions partner ON partner.id = l.partner_institution_id
        LEFT JOIN stages st ON st.id = l.stage_id
        LEFT JOIN staff_users u ON u.id = l.assigned_to
        LEFT JOIN staff_users creator ON creator.id = l.created_by
        LEFT JOIN countries nat ON nat.id = l.nationality_country_id
        LEFT JOIN countries res ON res.id = l.residence_country_id
        LEFT JOIN countries dst ON dst.id = l.destination_country_id
        LEFT JOIN clients c ON c.id = l.converted_client_id
        WHERE p.id::text = ANY($1::text[])
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_48<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.lead_id::text AS lead_id,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS author,
               '' AS kind,
               c.body,
               to_char(c.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at
        FROM lead_comments c
        LEFT JOIN staff_users u ON u.id = c.author_id
        WHERE c.lead_id::text = ANY($1::text[])
        ORDER BY c.created_at DESC, c.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_49<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT e.lead_id::text AS lead_id,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS author,
               e.kind,
               e.summary AS body,
               to_char(e.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS at
        FROM lead_engagements e
        LEFT JOIN staff_users u ON u.id = e.staff_id
        WHERE e.lead_id::text = ANY($1::text[])
        ORDER BY e.occurred_at DESC, e.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn proposals_50<'e, 'q, E, P0, P1, O>(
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
        "SELECT id::text FROM clients WHERE id = $1::uuid AND branch_id = $2::uuid",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_51<'e, 'q, E, P0, O>(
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
            'admin', 'sales_manager', 'case_officer', 'accountant', 'accounting_manager',
            'marketing_manager', 'marketing_officer'
          )
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'sales_manager' THEN 1
                   WHEN 'accounting_manager' THEN 2
                   WHEN 'marketing_manager' THEN 3
                   WHEN 'case_officer' THEN 4
                   WHEN 'marketing_officer' THEN 5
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

pub async fn proposals_52<'e, 'q, E, P0, P1, O>(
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

pub async fn proposals_53<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as("SELECT 1 FROM leads WHERE id = $1::uuid AND branch_id = $2::uuid")
            .bind(p0)
            .bind(p1)
            .fetch_optional(__exec)
            .await
}

pub async fn proposals_54<'e, 'q, E, P0, P1, O>(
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
            "SELECT COALESCE(st.name, initcap(l.status))
             FROM leads l
             LEFT JOIN stages st ON st.id = l.stage_id
             WHERE l.id = $1::uuid
               AND l.branch_id = $2::uuid
               AND l.status IN ('new', 'contacted')
             FOR UPDATE OF l",
        )
        .bind(p0)
        .bind(p1)
        .fetch_optional(__exec)
        .await
}

pub async fn proposals_55<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
                "UPDATE leads
                 SET status = 'qualified',
                     stage_id = (SELECT id FROM stages WHERE scope = 'lead' AND code = 'qualified')
                 WHERE id = $1::uuid
                   AND branch_id = $2::uuid",
            )
            .bind(p0)
            .bind(p1)
            .execute(__exec)
            .await
}

pub async fn proposals_56<'e, 'q, E, P0, P1, P2, P3>(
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
                "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
                 VALUES ('staff', $1::uuid, 'updated', 'lead', $2::uuid, $3::uuid, $4::jsonb)",
            )
            .bind(p0)
            .bind(p1)
            .bind(p2)
            .bind(p3)
            .execute(__exec)
            .await
}

pub async fn proposals_57<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT id::text FROM clients WHERE lead_id = $1::uuid
         UNION
         SELECT converted_client_id::text FROM leads
         WHERE id = $1::uuid AND converted_client_id IS NOT NULL
         LIMIT 1",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_58<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6,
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
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(proposal_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM proposals
          WHERE proposal_no LIKE 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-%'
        )
        INSERT INTO proposals (
          proposal_no, client_id, lead_id, branch_id, template_id, owner_id, status, currency, total_minor
        )
        SELECT 'PR-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               $3::uuid,
               (SELECT id FROM proposal_templates WHERE name = $4 AND is_active LIMIT 1),
               $5::uuid,
               'draft',
               $6,
               $7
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
    .fetch_one(__exec)
    .await
}

pub async fn proposals_59<'e, 'q, E, P0, P1, P2, P3, P4, O>(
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
        INSERT INTO proposal_versions (
          proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
          total_minor, currency, is_locked, created_by
        )
        VALUES ($1::uuid, 1, $2, $3, 0, 0, $3, $4, FALSE, $5::uuid)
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

pub async fn proposals_60<'e, 'q, E, P0, P1, P2>(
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
        INSERT INTO proposal_items (
          version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
        )
        VALUES ($1::uuid, 'fee', $2, 1, $3, 0, 0)
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

pub async fn proposals_61<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET current_version_id = $2::uuid WHERE id = $1::uuid")
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_62<'e, 'q, E, P0, P1, O>(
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
        "SELECT COALESCE(content->>'summary', '') FROM proposal_versions
         WHERE id = $1::uuid AND proposal_id = $2::uuid
         FOR UPDATE",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_63<'e, 'q, E, P0, P1, P2>(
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
            UPDATE proposal_versions
            SET content = content || jsonb_build_object('summary', $3::text)
            WHERE id = $1::uuid AND proposal_id = $2::uuid AND is_locked = FALSE
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn proposals_64<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query("UPDATE proposals SET updated_at = now() WHERE id = $1::uuid")
            .bind(p0)
            .execute(__exec)
            .await
}

pub async fn proposals_65<'e, 'q, E, P0, P1, P2, P3>(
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
            "INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
             VALUES ('staff', $1::uuid, 'updated', 'proposal', $2::uuid, $3::uuid, $4)",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .execute(__exec)
        .await
}

pub async fn proposals_66<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
            "SELECT COALESCE(MAX(version_no), 0) + 1 FROM proposal_versions WHERE proposal_id = $1::uuid",
        )
        .bind(p0)
        .fetch_one(__exec)
        .await
}

pub async fn proposals_67<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6,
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
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
            r#"
            INSERT INTO proposal_versions (
              proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
              total_minor, currency, is_locked, created_by
            )
            SELECT $1::uuid, $2, v.content || $3, $4, 0, 0, $4, $5, FALSE, $6::uuid
            FROM proposal_versions v WHERE v.id = $7::uuid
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
        .fetch_one(__exec)
        .await
}

pub async fn proposals_68<'e, 'q, E, P0, P1, P2>(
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
            INSERT INTO proposal_items (
              version_id, kind, description, quantity, unit_price_minor, discount_minor, sort_order
            )
            VALUES ($1::uuid, 'fee', $2, 1, $3, 0, 0)
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn proposals_69<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE proposals SET current_version_id = $2::uuid, status = 'draft' WHERE id = $1::uuid",
        )
        .bind(p0)
        .bind(p1)
        .execute(__exec)
        .await
}

pub async fn proposals_70<'e, 'q, E, P0, P1, P2, P3>(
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
            UPDATE proposal_versions
            SET content = content || $2,
                subtotal_minor = $3,
                total_minor = $3,
                currency = $4
            WHERE id = $1::uuid AND is_locked = FALSE
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .bind(p3)
        .execute(__exec)
        .await
}

pub async fn proposals_71<'e, 'q, E, P0, P1, P2>(
    __exec: E, p0: P0, p1: P1, p2: P2,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
            "UPDATE proposal_items SET unit_price_minor = $2, description = $3 WHERE version_id = $1::uuid",
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .execute(__exec)
        .await
}

pub async fn proposals_72<'e, 'q, E, P0, P1, P2, P3>(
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
        UPDATE proposals
        SET currency = $2,
            total_minor = $3,
            template_id = (SELECT id FROM proposal_templates WHERE name = $4 AND is_active LIMIT 1)
        WHERE id = $1::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .execute(__exec)
    .await
}

pub async fn proposals_73<'e, 'q, E, P0, P1, O>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        "SELECT status, proposal_no, current_version_id::text FROM proposals WHERE id::text = $1 AND branch_id = $2::uuid",
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_74<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM proposal_signatures WHERE proposal_id::text = $1 AND signer_type = 'staff')",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn proposals_75<'e, 'q, E, P0, O>(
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

pub async fn proposals_76<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6>(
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
        VALUES ($1::uuid, 'staff', $2::uuid, NULLIF($3, '')::inet, $4, $5, $6, $7, TRUE)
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

pub async fn proposals_77<'e, 'q, E, P0, P1, P2>(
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
        VALUES ($1::uuid, 'admin_signed', 'staff', $2::uuid, jsonb_build_object('signer_name', $3::text))
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .execute(__exec)
    .await
}

// SQL text moved out of the upper layers.
pub(crate) const LEAD_PROPOSAL_SQL: &str = r#"
SELECT p.id::text AS id,
       p.proposal_no,
       COALESCE(p.lead_id::text, '') AS lead_id,
       COALESCE(p.client_id::text, '') AS client_id,
       COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) AS title,
       COALESCE(NULLIF(v.content->>'template', ''), t.name, '') AS template,
       p.status,
       trim(p.currency) AS currency,
       p.total_minor AS price,
       COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0) AS discount_pct,
       COALESCE(v.content->>'summary', '') AS summary,
       (
         SELECT COUNT(*)
         FROM proposal_approvals a
         WHERE a.proposal_id = p.id AND a.status = 'approved'
       ) AS approvals_done,
       to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
FROM proposals p
LEFT JOIN proposal_versions v ON v.id = p.current_version_id
LEFT JOIN proposal_templates t ON t.id = p.template_id
WHERE p.branch_id = $1::uuid
  AND (
    p.lead_id = $2::uuid
    OR p.client_id IN (
      SELECT c.id FROM clients c WHERE c.lead_id = $2::uuid
      UNION
      SELECT l.converted_client_id FROM leads l
      WHERE l.id = $2::uuid AND l.converted_client_id IS NOT NULL
    )
  )
ORDER BY (p.lead_id = $2::uuid) DESC NULLS LAST, p.created_at DESC, p.id DESC
LIMIT 1
"#;

pub async fn proposal_review_scope<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<(String, bool)>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_as(
        r#"
        SELECT p.branch_id::text,
               EXISTS (
                 SELECT 1 FROM proposal_approvals pa
                 WHERE pa.proposal_id = p.id AND pa.approver_id = $2::uuid
               ) AS assigned
        FROM proposals p
        WHERE p.id = $1::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn lead_review_scope<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<(String, bool)>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_as(
        r#"
        SELECT l.branch_id::text,
               EXISTS (
                 SELECT 1
                 FROM proposal_approvals pa
                 JOIN proposals p ON p.id = pa.proposal_id
                 WHERE pa.approver_id = $2::uuid
                   AND (
                     p.lead_id = l.id
                     OR p.client_id IN (
                       SELECT c.id FROM clients c WHERE c.lead_id = l.id
                       UNION
                       SELECT l2.converted_client_id FROM leads l2
                       WHERE l2.id = l.id AND l2.converted_client_id IS NOT NULL
                     )
                   )
               ) AS assigned
        FROM leads l
        WHERE l.id = $1::uuid
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn manager_for_role<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<Option<String>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_scalar(
        r#"
        SELECT s.id::text
        FROM staff_assignments a
        JOIN staff_users s ON s.id = a.staff_id
        JOIN roles r ON r.id = a.role_id
        WHERE r.code = $2
          AND s.status = 'active'
        ORDER BY CASE WHEN a.branch_id = $1::uuid THEN 0 ELSE 1 END,
                 a.is_primary DESC,
                 s.email
        LIMIT 1
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn notify_proposal_reviewer<'e, 'q, E, P0, P1, O>(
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
        INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
        SELECT 'staff', $1::uuid, 'proposal_approval',
               'Proposal waiting for internal approval',
               'A proposal was submitted for internal approval. You can review, edit, update, or reject it.',
               $2
        WHERE NOT EXISTS (
          SELECT 1 FROM notifications n
          WHERE n.recipient_type = 'staff'
            AND n.recipient_id = $1::uuid
            AND n.kind = 'proposal_approval'
            AND n.link = $2
            AND n.read_at IS NULL
        )
        RETURNING id::text
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn proposals_for_reviewer<'e, 'q, E, P0, P1, P2, P3, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P2: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P3: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.proposal_no,
               COALESCE(p.client_id::text, '') AS client_id,
               COALESCE(NULLIF(trim(c.first_name || ' ' || c.last_name), ''),
                        trim(ld.first_name || ' ' || ld.last_name), '') AS client_name,
               COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) AS title,
               COALESCE(NULLIF(v.content->>'template', ''), t.name, '') AS template,
               p.status,
               trim(p.currency) AS currency,
               p.total_minor AS price,
               COALESCE(NULLIF(v.content->>'discount_pct', '')::int, 0) AS discount_pct,
               COALESCE(v.content->>'signature', '') AS signature,
               v.id::text AS version_id,
               (
                 SELECT COUNT(*)
                 FROM proposal_approvals a
                 WHERE a.proposal_id = p.id AND a.status = 'approved'
               ) AS approvals_done
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        LEFT JOIN leads ld ON ld.id = p.lead_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        LEFT JOIN proposal_templates t ON t.id = p.template_id
        WHERE (
            p.branch_id = $1::uuid
            OR EXISTS (
              SELECT 1 FROM proposal_approvals pa
              WHERE pa.proposal_id = p.id AND pa.approver_id = $4::uuid
            )
          )
          AND ($2::text IS NULL OR p.id::text = $2)
          AND (
            $3::text IS NULL
            OR p.proposal_no ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(v.content->>'title', ''), p.proposal_no) ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(trim(c.first_name || ' ' || c.last_name), ''),
                        trim(ld.first_name || ' ' || ld.last_name), '') ILIKE $3 ESCAPE '\'
            OR COALESCE(NULLIF(v.content->>'template', ''), t.name, '') ILIKE $3 ESCAPE '\'
            OR (CASE p.status
                  WHEN 'pending_approval' THEN 'pending'
                  WHEN 'accepted' THEN 'confirmed'
                  WHEN 'negotiation' THEN 'revision'
                  ELSE p.status
                END) ILIKE $3 ESCAPE '\'
          )
        ORDER BY p.created_at DESC, p.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .fetch_all(__exec)
    .await
}
