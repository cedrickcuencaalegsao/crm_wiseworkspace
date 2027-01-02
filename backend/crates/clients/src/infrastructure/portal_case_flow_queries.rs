//! SQLx queries moved out of the application layer.

pub async fn case_flow_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.client_no,
               TRIM(CONCAT_WS(' ', c.first_name, c.last_name)) AS full_name,
               c.status,
               st.code::text AS stage_code,
               st.name AS stage_name,
               st.sort_order AS stage_sort_order,
               dest.name AS destination_country,
               TRIM(CONCAT_WS(' ', co.first_name, co.last_name)) AS case_officer
        FROM clients c
        LEFT JOIN stages st ON st.id = c.stage_id
        LEFT JOIN countries dest ON dest.id = c.destination_country_id
        LEFT JOIN staff_users co ON co.id = c.case_officer_id
        WHERE c.id::text = $1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn case_flow_2<'e, 'q, E, O>(
    __exec: E,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT code::text AS code, name, sort_order
        FROM stages
        WHERE scope = 'client' AND is_active = TRUE
        ORDER BY sort_order ASC, name ASC
        "#,
    )
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_3<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE recipient_type = 'portal' AND recipient_id::text = $1 AND read_at IS NULL",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn case_flow_4<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT d.id::text AS id, dt.name AS doc_type, d.rejection_reason
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1 AND d.review_status = 'rejected'
        ORDER BY d.updated_at DESC
        LIMIT 5
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_5<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_documents WHERE client_id::text = $1 AND review_status = 'pending'",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn case_flow_6<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_documents WHERE client_id::text = $1 AND review_status = 'rejected'",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn case_flow_7<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT id::text AS id, proposal_no, status
        FROM proposals
        WHERE client_id::text = $1 AND status IN ('sent', 'viewed', 'negotiation')
        ORDER BY created_at DESC
        LIMIT 5
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_8<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT id::text AS id, contract_no, kind
        FROM contracts
        WHERE client_id::text = $1 AND status = 'sent' AND signed_at IS NULL
        ORDER BY created_at DESC
        LIMIT 5
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_9<'e, 'q, E, P0, O>(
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
               i.currency::text AS currency,
               GREATEST(i.total_minor - COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0), 0)::bigint AS balance_minor,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on
        FROM invoices i
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.client_id::text = $1 AND i.status IN ('issued', 'partially_paid')
        GROUP BY i.id
        HAVING i.total_minor > COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)
        ORDER BY i.due_on ASC NULLS LAST, i.created_at DESC
        LIMIT 5
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_10<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_applications WHERE client_id::text = $1 AND status NOT IN ('declined')",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn case_flow_11<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM client_visa_files WHERE client_id::text = $1 AND status NOT IN ('refused')",
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn case_flow_12<'e, 'q, E, P0, O>(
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
               title,
               to_char(starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS starts_at
        FROM calendar_events
        WHERE related_type = 'client' AND related_id::text = $1 AND starts_at >= now()
        ORDER BY starts_at ASC
        LIMIT 5
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_13<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT id, kind, title, detail, occurred_at
        FROM (
            SELECT e.id::text AS id,
                   e.kind,
                   INITCAP(e.kind) AS title,
                   e.summary AS detail,
                   to_char(e.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at,
                   e.occurred_at AS sort_at
            FROM client_engagements e
            WHERE e.client_id::text = $1
            UNION ALL
            SELECT h.id::text AS id,
                   'stage' AS kind,
                   'Stage moved to ' || s.name AS title,
                   COALESCE(h.notes, 'Your case progressed to ' || s.name || '.') AS detail,
                   to_char(h.changed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at,
                   h.changed_at AS sort_at
            FROM client_stage_history h
            JOIN stages s ON s.id = h.stage_id
            WHERE h.client_id::text = $1
        ) combined
        ORDER BY sort_at DESC
        LIMIT 8
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_14<'e, 'q, E, P0, O>(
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
               kind,
               title,
               body,
               link,
               to_char(read_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS read_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM notifications
        WHERE recipient_type = 'portal' AND recipient_id::text = $1
        ORDER BY created_at DESC, id DESC
        LIMIT 60
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_15<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT h.id::text AS id,
               s.name AS stage_name,
               h.notes,
               to_char(h.changed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS changed_at
        FROM client_stage_history h
        JOIN stages s ON s.id = h.stage_id
        WHERE h.client_id::text = $1
        ORDER BY h.changed_at DESC
        LIMIT 30
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_16<'e, 'q, E, P0, O>(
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
               e.kind,
               e.summary,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS staff_name,
               to_char(e.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at
        FROM client_engagements e
        JOIN staff_users su ON su.id = e.staff_id
        WHERE e.client_id::text = $1
        ORDER BY e.occurred_at DESC
        LIMIT 30
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_17<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = COALESCE(read_at, now())
        WHERE id::text = $1 AND recipient_type = 'portal' AND recipient_id::text = $2
        "#,
    )
    .bind(p0)
    .bind(p1)
    .execute(__exec)
    .await
}

pub async fn case_flow_18<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = now()
        WHERE recipient_type = 'portal' AND recipient_id::text = $1 AND read_at IS NULL
        "#,
    )
    .bind(p0)
    .execute(__exec)
    .await
}

pub async fn case_flow_19<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT d.id::text AS id,
               d.file_name,
               dt.name AS document_type,
               to_char(d.expires_on, 'YYYY-MM-DD') AS expires_on,
               d.review_status
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1 AND d.expires_on IS NOT NULL
        ORDER BY d.expires_on ASC
        LIMIT 30
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_20<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT ce.id::text AS id,
               ce.kind,
               ce.title,
               to_char(ce.starts_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS starts_at,
               to_char(ce.ends_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS ends_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS officer_name
        FROM calendar_events ce
        JOIN staff_users su ON su.id = ce.owner_id
        WHERE ce.related_type = 'client' AND ce.related_id::text = $1
        ORDER BY ce.starts_at ASC
        LIMIT 30
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_21<'e, 'q, E, P0, O>(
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
               i.currency::text AS currency,
               GREATEST(i.total_minor - COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0), 0)::bigint AS balance_minor,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on
        FROM invoices i
        LEFT JOIN payments p ON p.invoice_id = i.id
        WHERE i.client_id::text = $1 AND i.due_on IS NOT NULL AND i.status IN ('issued', 'partially_paid')
        GROUP BY i.id
        HAVING i.total_minor > COALESCE(SUM(p.amount_minor) FILTER (WHERE p.status = 'succeeded'), 0)
        ORDER BY i.due_on ASC
        LIMIT 20
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_22<'e, 'q, E, O>(
    __exec: E,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT id::text AS id, code::text AS code, name, requires_expiry
        FROM document_types
        WHERE is_active = TRUE
        ORDER BY name ASC
        "#,
    )
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_23<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT d.id::text AS id,
               d.document_type_id::text AS document_type_id,
               dt.name AS document_type_name,
               d.file_name,
               d.mime_type,
               d.size_bytes,
               d.status AS storage_status,
               d.review_status,
               d.rejection_reason,
               to_char(d.expires_on, 'YYYY-MM-DD') AS expires_on,
               d.replaces_document_id::text AS replaces_document_id,
               to_char(d.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1
        ORDER BY
            CASE d.review_status WHEN 'rejected' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END,
            d.created_at DESC,
            d.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_24<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        "SELECT name FROM document_types WHERE id::text = $1 AND is_active = TRUE",
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn case_flow_25<'e, 'q, E, P0, P1, O>(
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
            "SELECT id::text FROM client_documents WHERE id::text = $1 AND client_id::text = $2",
        )
        .bind(p0)
        .bind(p1)
        .fetch_optional(__exec)
        .await
}

pub async fn case_flow_26<'e, 'q, E, P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, O>(
    __exec: E, p0: P0, p1: P1, p2: P2, p3: P3, p4: P4, p5: P5, p6: P6, p7: P7, p8: P8, p9: P9, p10: P10,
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
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        INSERT INTO client_documents (
            client_id, document_type_id, file_name, storage_key, mime_type,
            size_bytes, checksum_sha256, status, review_status, rejection_reason,
            expires_on, uploader_type, uploader_id, replaces_document_id
        )
        VALUES (
            $1::uuid, $2::uuid, $3, $4, $5,
            $6, $7, 'stored', 'pending', NULL,
            NULLIF($8, '')::date, 'portal', $9::uuid, NULLIF($10, '')::uuid
        )
        RETURNING
            id::text AS id,
            document_type_id::text AS document_type_id,
            $11::text AS document_type_name,
            file_name,
            mime_type,
            size_bytes,
            status AS storage_status,
            review_status,
            rejection_reason,
            to_char(expires_on, 'YYYY-MM-DD') AS expires_on,
            replaces_document_id::text AS replaces_document_id,
            to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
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
    .fetch_one(__exec)
    .await
}

pub async fn case_flow_27<'e, 'q, E, P0, P1, O>(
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
        SELECT file_name, storage_key, mime_type
        FROM client_documents
        WHERE id::text = $1 AND client_id::text = $2
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_optional(__exec)
    .await
}

pub async fn case_flow_28<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT a.id::text AS id,
               a.application_no,
               a.school_name,
               a.program_name,
               a.destination_country,
               a.intake_term,
               a.status,
               to_char(a.submitted_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS submitted_at,
               to_char(a.offer_received_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS offer_received_at,
               to_char(a.enrolled_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS enrolled_at,
               a.notes,
               a.milestones,
               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '') AS officer_name,
               to_char(a.updated_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS updated_at
        FROM client_applications a
        LEFT JOIN staff_users su ON su.id = a.assigned_officer_id
        WHERE a.client_id::text = $1
        ORDER BY a.updated_at DESC, a.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn case_flow_29<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT v.id::text AS id,
               v.visa_no,
               v.visa_type,
               v.destination_country,
               v.embassy_or_center,
               v.status,
               to_char(v.lodged_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS lodged_at,
               to_char(v.biometrics_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS biometrics_at,
               to_char(v.decision_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS decision_at,
               to_char(v.visa_expires_on, 'YYYY-MM-DD') AS visa_expires_on,
               v.notes,
               v.milestones,
               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '') AS officer_name,
               to_char(v.updated_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS updated_at
        FROM client_visa_files v
        LEFT JOIN staff_users su ON su.id = v.assigned_officer_id
        WHERE v.client_id::text = $1
        ORDER BY v.updated_at DESC, v.id DESC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}
