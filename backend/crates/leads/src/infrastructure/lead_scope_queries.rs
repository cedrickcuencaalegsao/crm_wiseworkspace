//! SQLx queries moved out of the application layer.

pub async fn lead_scope_1<'e, 'q, E, P0, O>(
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
            'admin', 'marketing_manager', 'sales_manager', 'marketing_officer', 'case_officer'
          )
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'marketing_manager' THEN 1
                   WHEN 'sales_manager' THEN 2
                   ELSE 3
                 END,
                 a.is_primary DESC
        LIMIT 1
        "#,
    )
    .bind(p0)
    .fetch_optional(__exec)
    .await
}
