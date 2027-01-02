//! PostgreSQL read model for client management.

use sqlx::{PgPool, Row};

use crate::domain::client_management_repository::{
    ClientListEntry, ClientManagementReadModel, ClientManagementStoreError,
};

/// Reads client management data from PostgreSQL.
#[derive(Clone)]
pub struct PgClientManagementReadModel {
    db: PgPool,
}

impl PgClientManagementReadModel {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

fn store_error(context: &str, error: sqlx::Error) -> ClientManagementStoreError {
    tracing::error!(%error, context, "client management query failed");
    ClientManagementStoreError
}

fn text(row: &sqlx::postgres::PgRow, column: &str) -> Result<String, sqlx::Error> {
    Ok(row
        .try_get::<Option<String>, _>(column)?
        .unwrap_or_default())
}

impl ClientManagementReadModel for PgClientManagementReadModel {
    async fn active_staff_roles(
        &self,
        staff_id: &str,
    ) -> Result<Vec<String>, ClientManagementStoreError> {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT r.code::text
            FROM staff_assignments a
            JOIN roles r ON r.id = a.role_id
            JOIN staff_users u ON u.id = a.staff_id
            WHERE a.staff_id = $1::uuid
              AND u.status::text = 'active'
            "#,
        )
        .bind(staff_id)
        .fetch_all(&self.db)
        .await
        .map_err(|error| store_error("client management role lookup", error))
    }

    async fn list_clients(&self) -> Result<Vec<ClientListEntry>, ClientManagementStoreError> {
        let rows = sqlx::query(
            r#"
            SELECT c.id::text AS id,
                   c.client_no::text AS client_no,
                   trim(c.first_name || ' ' || c.last_name) AS name,
                   COALESCE(c.email::text, '') AS email,
                   c.status::text AS status,
                   c.branch_id::text AS branch_id,
                   b.name::text AS branch,
                   c.destination_country_id::text AS country_id,
                   COALESCE(co.name::text, '') AS country,
                   c.case_officer_id::text AS owner_id,
                   COALESCE(trim(o.first_name || ' ' || o.last_name), 'Unassigned') AS owner,
                   COALESCE(s.name::text, '') AS stage,
                   to_char(c.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS created
            FROM clients c
            JOIN branches b ON b.id = c.branch_id
            LEFT JOIN countries co ON co.id = c.destination_country_id
            LEFT JOIN staff_users o ON o.id = c.case_officer_id
            LEFT JOIN stages s ON s.id = c.stage_id
            ORDER BY c.created_at DESC
            "#,
        )
        .fetch_all(&self.db)
        .await
        .map_err(|error| store_error("client management list", error))?;

        rows.iter()
            .map(|row| {
                Ok(ClientListEntry {
                    id: text(row, "id")?,
                    client_no: text(row, "client_no")?,
                    name: text(row, "name")?,
                    email: text(row, "email")?,
                    status: text(row, "status")?,
                    branch_id: text(row, "branch_id")?,
                    branch: text(row, "branch")?,
                    country_id: row.try_get::<Option<String>, _>("country_id")?,
                    country: text(row, "country")?,
                    owner_id: row.try_get::<Option<String>, _>("owner_id")?,
                    owner: text(row, "owner")?,
                    stage: text(row, "stage")?,
                    created: text(row, "created")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(|error| store_error("client management row", error))
    }
}
