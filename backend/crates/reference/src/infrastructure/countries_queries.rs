//! SQLx queries moved out of the application layer.

pub async fn countries_1<'e, 'q, E, P0, O>(
    __exec: E, p0: P0,
) -> Result<Vec<O>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    P0: 'q + sqlx::Encode<'q, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    O: Send + Unpin + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    sqlx::query_as(
        r#"
        SELECT c.id::text AS id,
               c.iso2::text AS iso2,
               c.name,
               COALESCE(c.dial_code, '') AS dial_code,
               c.is_destination,
               (c.is_destination AND EXISTS (
                  SELECT 1 FROM schools s WHERE s.country_id = c.id AND s.is_active
               )) AS student_available
        FROM countries c
        WHERE c.is_active
          AND (NOT $1 OR (c.is_destination AND EXISTS (
                SELECT 1 FROM schools s WHERE s.country_id = c.id AND s.is_active)))
        ORDER BY c.name
        "#,
    )
    .bind(p0)
    .fetch_all(__exec)
    .await
}
