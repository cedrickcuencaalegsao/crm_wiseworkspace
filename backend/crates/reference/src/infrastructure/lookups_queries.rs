//! SQLx queries moved out of the application layer.

pub async fn lookups_1<'e, 'q, E, O>(
    __exec: E,
) -> Result<O, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    O: Send + Unpin,
    (O,): Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_scalar(
        r#"SELECT jsonb_build_object(
            'roles', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM roles),
            'departments', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM departments WHERE is_active),
            'branches', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM branches WHERE is_active),
            'countries', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'iso2', iso2, 'name', name, 'dial_code', COALESCE(dial_code, '')) ORDER BY name), '[]'::jsonb) FROM countries WHERE is_active),
            'lead_sources', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM lead_sources WHERE is_active),
            'lead_stages', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY sort_order, name), '[]'::jsonb) FROM stages WHERE scope = 'lead' AND is_active),
            'client_stages', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY sort_order, name), '[]'::jsonb) FROM stages WHERE scope = 'client' AND is_active),
            'proposal_templates', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'name', name) ORDER BY name), '[]'::jsonb) FROM proposal_templates WHERE is_active),
            'services', (SELECT COALESCE(jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM services WHERE is_active),
            'document_types', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY name), '[]'::jsonb) FROM document_types WHERE is_active),
            'options', (SELECT COALESCE(jsonb_object_agg(kind, items), '{}'::jsonb) FROM (
                SELECT kind::text AS kind,
                       jsonb_agg(jsonb_build_object('code', code, 'name', name) ORDER BY sort_order, name) AS items
                FROM lookup_options WHERE is_active GROUP BY kind
            ) grouped)
        )::text"#,
    )
    .fetch_one(__exec)
    .await
}
