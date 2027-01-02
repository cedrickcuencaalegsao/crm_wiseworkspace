//! SQLx queries moved out of the application layer.

pub async fn profile_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.client_no,
               c.first_name,
               c.middle_name,
               c.last_name,
               COALESCE(c.email::text, pu.email::text, '') AS email,
               c.phone,
               COALESCE(to_char(c.date_of_birth, 'YYYY-MM-DD'), to_char(l.date_of_birth, 'YYYY-MM-DD')) AS date_of_birth,
               COALESCE(nat.name, lnat.name) AS nationality,
               COALESCE(res.name, lres.name) AS residence_country,
               COALESCE(dest.name, ldest.name) AS destination_country,
               COALESCE(pu.preferred_language, NULLIF(TRIM(c.preferred_language), ''), NULLIF(TRIM(l.preferred_language), '')) AS preferred_language,
               pu.preferred_currency::text AS preferred_currency,
               COALESCE(pu.date_format, 'locale') AS date_format,
               COALESCE(pu.phone_region, 'PH') AS phone_region,
               COALESCE(NULLIF(TRIM(c.timezone), ''), NULLIF(TRIM(l.timezone), '')) AS timezone,
               c.status,
               st.name AS stage,
               b.name AS branch_name,
               NULLIF(TRIM(CONCAT_WS(' ', co.first_name, co.last_name)), '') AS case_officer,
               (
                   SELECT NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '')
                   FROM client_assignments ca
                   JOIN staff_users su ON su.id = ca.staff_id
                   WHERE ca.client_id = c.id AND ca.assignment_role = 'admission' AND ca.unassigned_at IS NULL
                   ORDER BY ca.assigned_at DESC
                   LIMIT 1
               ) AS admission_officer,
               (
                   SELECT NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '')
                   FROM client_assignments ca
                   JOIN staff_users su ON su.id = ca.staff_id
                   WHERE ca.client_id = c.id AND ca.assignment_role = 'processing' AND ca.unassigned_at IS NULL
                   ORDER BY ca.assigned_at DESC
                   LIMIT 1
               ) AS processing_officer,
               to_char(c.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS created_at,
               NULLIF(TRIM(lsrc.name), '') AS source,
               NULLIF(TRIM(l.interest), '') AS interest,
               NULLIF(TRIM(lpartner.name), '') AS partner_name,
               NULLIF(TRIM(lpartner.kind), '') AS partner_kind,
               COALESCE(NULLIF(TRIM(c.preferred_language), ''), NULLIF(TRIM(l.preferred_language), '')) AS language,
               NULLIF(TRIM(l.home_address), '') AS home_address,
               l.lead_no,
               l.id::text AS lead_id
        FROM clients c
        LEFT JOIN portal_users pu ON pu.client_id = c.id
        LEFT JOIN countries nat ON nat.id = c.nationality_country_id
        LEFT JOIN countries res ON res.id = c.residence_country_id
        LEFT JOIN countries dest ON dest.id = c.destination_country_id
        LEFT JOIN LATERAL (
            SELECT ld.*
            FROM leads ld
            WHERE ld.id = c.lead_id OR ld.converted_client_id = c.id
            ORDER BY (ld.id = c.lead_id) DESC NULLS LAST, ld.created_at ASC
            LIMIT 1
        ) l ON TRUE
        LEFT JOIN countries lnat ON lnat.id = l.nationality_country_id
        LEFT JOIN countries lres ON lres.id = l.residence_country_id
        LEFT JOIN countries ldest ON ldest.id = l.destination_country_id
        LEFT JOIN lead_sources lsrc ON lsrc.id = l.source_id
        LEFT JOIN partner_institutions lpartner ON lpartner.id = l.partner_institution_id
        LEFT JOIN stages st ON st.id = c.stage_id
        LEFT JOIN branches b ON b.id = c.branch_id
        LEFT JOIN staff_users co ON co.id = c.case_officer_id
        WHERE c.id::text = $1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn profile_2<'e, 'q, E, P0, O>(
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
               a.relationship,
               TRIM(CONCAT_WS(' ', a.first_name, a.last_name)) AS full_name,
               to_char(a.date_of_birth, 'YYYY-MM-DD') AS date_of_birth,
               nat.name AS nationality
        FROM client_applicants a
        LEFT JOIN countries nat ON nat.id = a.nationality_country_id
        WHERE a.client_id::text = $1
        ORDER BY a.created_at ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_3<'e, 'q, E, P0, O>(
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
               to_char(e.occurred_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS occurred_at,
               TRIM(CONCAT_WS(' ', su.first_name, su.last_name)) AS staff_name
        FROM client_engagements e
        JOIN staff_users su ON su.id = e.staff_id
        WHERE e.client_id::text = $1
        ORDER BY e.occurred_at DESC, e.id DESC
        LIMIT 25
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_4<'e, 'q, E, P0, O>(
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
               i.invoice_no,
               p.method,
               p.status,
               p.currency::text AS currency,
               p.amount_minor,
               to_char(COALESCE(p.received_at, p.created_at) AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS received_at
        FROM payments p
        LEFT JOIN invoices i ON i.id = p.invoice_id
        WHERE p.client_id::text = $1
        ORDER BY COALESCE(p.received_at, p.created_at) DESC
        LIMIT 25
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_5<'e, 'q, E, P0, O>(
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
               dt.name AS document_type_name,
               d.file_name,
               d.review_status,
               d.rejection_reason,
               to_char(d.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM client_documents d
        JOIN document_types dt ON dt.id = d.document_type_id
        WHERE d.client_id::text = $1
        ORDER BY d.created_at DESC
        LIMIT 25
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_6<'e, 'q, E, P0, O>(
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
               proposal_no,
               status,
               currency::text AS currency,
               total_minor,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM proposals
        WHERE client_id::text = $1 AND status NOT IN ('draft', 'pending_approval')
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_7<'e, 'q, E, P0, O>(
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
               to_char(signed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS signed_at,
               to_char(created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
        FROM contracts
        WHERE client_id::text = $1 AND status <> 'draft'
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_8<'e, 'q, E, P0, P1, O>(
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
                   COALESCE(a.meta->'changes'->'stage'->>'from', '') AS from_stage,
                   COALESCE(a.meta->'changes'->'stage'->>'to', '') AS to_stage,
                   COALESCE(a.meta->>'reason', '') AS reason,
                   COALESCE(NULLIF(trim(u.first_name || ' ' || u.last_name), ''), 'System') AS changed_by,
                   to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS changed_at
            FROM audit_logs a
            JOIN leads l ON l.id = a.entity_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            LEFT JOIN staff_users u ON u.id = a.actor_id
            WHERE a.entity_type = 'lead'
              AND a.entity_id = $2::uuid
              AND a.meta->'changes' ? 'stage'
            ORDER BY a.created_at DESC, a.id DESC
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn profile_9<'e, 'q, E, P0, P1, O>(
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
                   COALESCE(trim(f.first_name || ' ' || f.last_name), '') AS from_name,
                   COALESCE(trim(t.first_name || ' ' || t.last_name), '') AS to_name,
                   COALESCE(a.reason, '') AS reason,
                   COALESCE(trim(b.first_name || ' ' || b.last_name), '') AS assigned_by,
                   to_char(a.assigned_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS assigned_at
            FROM lead_assignments a
            JOIN leads l ON l.id = a.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            JOIN staff_users t ON t.id = a.to_staff_id
            JOIN staff_users b ON b.id = a.assigned_by
            LEFT JOIN staff_users f ON f.id = a.from_staff_id
            WHERE a.lead_id = $2::uuid
            ORDER BY a.assigned_at DESC, a.id DESC
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn profile_10<'e, 'q, E, P0, P1, O>(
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
            SELECT s.id::text AS id,
                   COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS officer,
                   to_char(s.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS starts_at,
                   to_char(s.ends_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS ends_at,
                   COALESCE(s.location, '') AS location,
                   s.status,
                   COALESCE(s.notes, '') AS notes
            FROM lead_schedules s
            JOIN leads l ON l.id = s.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            JOIN staff_users u ON u.id = s.staff_id
            WHERE s.lead_id = $2::uuid
            ORDER BY s.starts_at DESC, s.id DESC
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn profile_11<'e, 'q, E, P0, P1, O>(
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
            SELECT r.id::text AS id,
                   e.name,
                   to_char(r.registered_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS registered_at,
                   r.attended
            FROM lead_event_registrations r
            JOIN leads l ON l.id = r.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            JOIN events e ON e.id = r.event_id
            WHERE r.lead_id = $2::uuid
            ORDER BY r.registered_at DESC, r.id DESC
            "#,
        )
        .bind(p0)
        .bind(p1)
        .fetch_all(__exec)
        .await
}

pub async fn profile_12<'e, 'q, E, P0, P1, O>(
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
        WITH lead_rows AS (
            SELECT e.id, e.staff_id, e.kind, e.summary, e.occurred_at
            FROM lead_engagements e
            JOIN leads l ON l.id = e.lead_id
            JOIN clients c ON c.id::text = $1 AND (l.id = c.lead_id OR l.converted_client_id = c.id)
            WHERE $2 <> '' AND e.lead_id = NULLIF($2, '')::uuid
        ),
        client_rows AS (
            SELECT e.id, e.staff_id, e.kind, e.summary, e.occurred_at
            FROM client_engagements e
            WHERE e.client_id::text = $1
              AND NOT EXISTS (
                  SELECT 1 FROM lead_rows lr
                  WHERE lr.staff_id = e.staff_id
                    AND lr.kind = e.kind
                    AND lr.summary = e.summary
                    AND lr.occurred_at = e.occurred_at
              )
        )
        SELECT x.id::text AS id,
               x.kind,
               x.summary,
               COALESCE(trim(u.first_name || ' ' || u.last_name), '') AS staff,
               to_char(x.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS occurred_at
        FROM (SELECT * FROM lead_rows UNION ALL SELECT * FROM client_rows) x
        JOIN staff_users u ON u.id = x.staff_id
        ORDER BY x.occurred_at DESC, x.id DESC
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}

pub async fn profile_13<'e, 'q, E, P0, O>(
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
               COALESCE(LAG(st.name) OVER (ORDER BY h.changed_at, h.id), '') AS from_stage,
               st.name AS to_stage,
               COALESCE(h.notes, '') AS reason,
               COALESCE(NULLIF(trim(u.first_name || ' ' || u.last_name), ''), 'System') AS changed_by,
               to_char(h.changed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') AS changed_at
        FROM client_stage_history h
        JOIN stages st ON st.id = h.stage_id
        LEFT JOIN staff_users u ON u.id = h.changed_by
        WHERE h.client_id::text = $1
        ORDER BY h.changed_at ASC, h.id ASC
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}

pub async fn profile_14<'e, 'q, E, P0, P1, P2, P3, P4>(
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
        UPDATE portal_users
        SET preferred_language = COALESCE($2, preferred_language),
            preferred_currency = COALESCE($3, preferred_currency),
            date_format = COALESCE($4, date_format),
            phone_region = COALESCE($5, phone_region)
        WHERE id::text = $1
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

pub async fn profile_15<'e, 'q, E, P0, P1, P2, P3>(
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
        UPDATE clients
        SET preferred_language = COALESCE($2, preferred_language),
            timezone = COALESCE($3, timezone),
            phone = COALESCE($4, phone)
        WHERE id::text = $1
        "#,
    )
    .bind(p0)
    .bind(p1)
    .bind(p2)
    .bind(p3)
    .execute(__exec)
    .await
}

pub async fn profile_16<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
            SELECT COALESCE(pu.preferred_language, c.preferred_language),
                   pu.preferred_currency::text,
                   COALESCE(pu.date_format, 'locale'),
                   COALESCE(pu.phone_region, 'PH'),
                   c.timezone,
                   c.phone
            FROM portal_users pu
            JOIN clients c ON c.id = pu.client_id
            WHERE pu.id::text = $1
            "#,
    )
    .bind(p0)
    .fetch_one(__exec)
    .await
}

pub async fn profile_17<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Option<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.branch_id::text AS branch_id,
               c.case_officer_id::text AS case_officer_id,
               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), '') AS consultant_name
        FROM clients c
        LEFT JOIN staff_users su ON su.id = c.case_officer_id
        WHERE c.id::text = $1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn profile_18<'e, 'q, E, P0, O>(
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
        SELECT id::text
        FROM conversations
        WHERE subject_type = 'client' AND subject_id::text = $1 AND channel = 'portal'
        ORDER BY created_at ASC
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn profile_19<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
            r#"
            SELECT m.id::text AS id,
                   m.direction,
                   CASE m.direction
                       WHEN 'outbound' THEN COALESCE(
                           NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''),
                           'Consultant'
                       )
                       ELSE 'You'
                   END AS sender_name,
                   COALESCE(m.body, '') AS body,
                   m.status,
                   to_char(m.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
            FROM messages m
            LEFT JOIN staff_users su ON su.id = m.sent_by
            WHERE m.conversation_id::text = $1
            ORDER BY m.created_at ASC, m.id ASC
            LIMIT 200
            "#,
        )
        .bind(p0)
        .fetch_all(__exec)
        .await
}

pub async fn profile_20<'e, 'q, E, P0, O>(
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
        SELECT id::text
        FROM conversations
        WHERE subject_type = 'client' AND subject_id::text = $1 AND channel = 'portal'
        ORDER BY created_at ASC
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}

pub async fn profile_21<'e, 'q, E, P0, P1, P2, O>(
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
            INSERT INTO conversations (branch_id, subject_type, subject_id, channel, external_id, assigned_to, status, last_message_at)
            VALUES ($1::uuid, 'client', $2::uuid, 'portal', $2, NULLIF($3, '')::uuid, 'open', now())
            ON CONFLICT (channel, external_id) DO UPDATE SET last_message_at = now(), status = 'open'
            RETURNING id::text
            "#,
        )
        .bind(p0)
        .bind(p1)
        .bind(p2)
        .fetch_one(__exec)
        .await
}

#[derive(sqlx::FromRow)]
pub struct PortalMessageInsert {
    pub id: String,
    pub direction: String,
    pub sender_name: String,
    pub body: String,
    pub status: String,
    pub created_at: String,
    pub created: bool,
}

pub async fn profile_22<'e, 'q, E, P0, P1>(
    __exec: E, p0: P0, p1: P1,
) -> Result<PortalMessageInsert, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    P1: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query_as(
        r#"
        WITH locked AS (
            SELECT pg_advisory_xact_lock(hashtext($1::text))
        ),
        recent AS (
            SELECT m.id, m.direction, m.body, m.status, m.created_at
            FROM messages m, locked
            WHERE m.conversation_id = $1::uuid
              AND m.direction = 'inbound'
              AND COALESCE(m.body, '') = $2
              AND m.created_at > now() - interval '2 seconds'
            ORDER BY m.created_at DESC, m.id DESC
            LIMIT 1
        ),
        inserted AS (
            INSERT INTO messages (conversation_id, direction, body, status)
            SELECT $1::uuid, 'inbound', $2, 'received'
            WHERE NOT EXISTS (SELECT 1 FROM recent)
            RETURNING id, direction, body, status, created_at
        )
        SELECT
            chosen.id::text AS id,
            chosen.direction,
            'You'::text AS sender_name,
            COALESCE(chosen.body, '') AS body,
            chosen.status,
            to_char(chosen.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
            (chosen.source = 'inserted') AS created
        FROM (
            SELECT id, direction, body, status, created_at, 'inserted'::text AS source FROM inserted
            UNION ALL
            SELECT id, direction, body, status, created_at, 'recent'::text AS source FROM recent
        ) chosen
        LIMIT 1
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_one(__exec)
    .await
}

pub async fn profile_23<'e, 'q, E, P0>(
    __exec: E, p0: P0,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    sqlx::query(
        "UPDATE conversations SET last_message_at = now(), status = 'open' WHERE id::text = $1",
    )
    .bind(p0)
    .execute(__exec)
    .await
}
