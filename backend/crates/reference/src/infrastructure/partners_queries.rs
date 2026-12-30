//! SQLx queries moved out of the application layer.

pub async fn partners_1<'e, 'q, E, P0, P1, O>(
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
        SELECT id::text AS id,
               kind,
               name,
               COALESCE(city, '') AS city,
               COALESCE(country_id::text, '') AS country_id
        FROM partner_institutions
        WHERE is_active
          AND kind = $1
          AND ($2 = '' OR name ILIKE '%' || $2 || '%' ESCAPE '\')
        ORDER BY name
        LIMIT 100
        "#,
    )
    .bind(p0)
    .bind(p1)
    .fetch_all(__exec)
    .await
}
