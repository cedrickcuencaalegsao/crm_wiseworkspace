//! PostgreSQL reads and writes for the Client management submenu.

use sqlx::{PgPool, Row};

use crate::domain::client_management_directory::{
    AssignmentEntry, AssignmentWrite, AssignmentWriteOutcome, ClientListScope,
    ClientManagementAssignmentStore, ClientManagementDirectory, ClientManagementEntry,
    OfficerEntry, ReassignmentEntry,
};
use crate::domain::client_management_repository::ClientManagementStoreError;

/// Reads and writes Client management submenu data in PostgreSQL.
#[derive(Clone)]
pub struct PgClientManagementDirectory {
    db: PgPool,
}

impl PgClientManagementDirectory {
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

fn optional(row: &sqlx::postgres::PgRow, column: &str) -> Result<Option<String>, sqlx::Error> {
    row.try_get::<Option<String>, _>(column)
}

const CLIENT_COLUMNS: &str = r#"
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
           to_char(c.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD') AS created,
           COALESCE(cp.proposal_no, '') AS confirmed_proposal,
           COALESCE(to_char(cp.confirmed_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD'), '') AS confirmed_at,
           ao.staff_id::text AS admission_officer_id,
           COALESCE(trim(aos.first_name || ' ' || aos.last_name), '') AS admission_officer,
           po.staff_id::text AS processing_officer_id,
           COALESCE(trim(pos.first_name || ' ' || pos.last_name), '') AS processing_officer
    FROM clients c
    JOIN branches b ON b.id = c.branch_id
    LEFT JOIN countries co ON co.id = c.destination_country_id
    LEFT JOIN staff_users o ON o.id = c.case_officer_id
    LEFT JOIN stages s ON s.id = c.stage_id
    LEFT JOIN LATERAL (
        SELECT p.proposal_no::text AS proposal_no,
               COALESCE(p.accepted_at, p.updated_at) AS confirmed_at
        FROM proposals p
        WHERE p.status = 'accepted'
          AND (p.client_id = c.id
               OR (p.client_id IS NULL AND c.lead_id IS NOT NULL AND p.lead_id = c.lead_id))
        ORDER BY COALESCE(p.accepted_at, p.updated_at) DESC
        LIMIT 1
    ) cp ON TRUE
    LEFT JOIN client_assignments ao
           ON ao.client_id = c.id AND ao.assignment_role = 'admission' AND ao.unassigned_at IS NULL
    LEFT JOIN staff_users aos ON aos.id = ao.staff_id
    LEFT JOIN client_assignments po
           ON po.client_id = c.id AND po.assignment_role = 'processing' AND po.unassigned_at IS NULL
    LEFT JOIN staff_users pos ON pos.id = po.staff_id
"#;

fn client_entry(row: &sqlx::postgres::PgRow) -> Result<ClientManagementEntry, sqlx::Error> {
    Ok(ClientManagementEntry {
        id: text(row, "id")?,
        client_no: text(row, "client_no")?,
        name: text(row, "name")?,
        email: text(row, "email")?,
        status: text(row, "status")?,
        branch_id: text(row, "branch_id")?,
        branch: text(row, "branch")?,
        country_id: optional(row, "country_id")?,
        country: text(row, "country")?,
        owner_id: optional(row, "owner_id")?,
        owner: text(row, "owner")?,
        stage: text(row, "stage")?,
        created: text(row, "created")?,
        confirmed_proposal: text(row, "confirmed_proposal")?,
        confirmed_at: text(row, "confirmed_at")?,
        admission_officer_id: optional(row, "admission_officer_id")?,
        admission_officer: text(row, "admission_officer")?,
        processing_officer_id: optional(row, "processing_officer_id")?,
        processing_officer: text(row, "processing_officer")?,
    })
}

impl ClientManagementDirectory for PgClientManagementDirectory {
    async fn list_clients_in_scope(
        &self,
        scope: ClientListScope,
    ) -> Result<Vec<ClientManagementEntry>, ClientManagementStoreError> {
        // The scope only picks one of four fixed WHERE clauses; no request
        // value is placed in the SQL, and AssertSqlSafe is the pattern the
        // leads and contracts queries already use for composed SQL.
        let filter = match scope {
            ClientListScope::All => "",
            // "Confirmed" in this CRM is a proposal the client accepted (status accepted).
            ClientListScope::Confirmed => " WHERE cp.proposal_no IS NOT NULL",
            ClientListScope::Processing => " WHERE po.id IS NOT NULL",
            ClientListScope::Admission => " WHERE ao.id IS NOT NULL",
        };
        let sql = format!("{CLIENT_COLUMNS}{filter} ORDER BY c.created_at DESC");
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .fetch_all(&self.db)
            .await
            .map_err(|error| store_error("client management scoped list", error))?;
        rows.iter()
            .map(client_entry)
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(|error| store_error("client management scoped row", error))
    }

    async fn list_active_assignments(
        &self,
    ) -> Result<Vec<AssignmentEntry>, ClientManagementStoreError> {
        let rows = sqlx::query(
            r#"
            SELECT * FROM (
                SELECT ca.id::text AS id,
                       c.id::text AS client_id,
                       c.client_no::text AS client_no,
                       trim(c.first_name || ' ' || c.last_name) AS client_name,
                       b.name::text AS branch,
                       ca.assignment_role::text AS assignment_role,
                       ca.staff_id::text AS officer_id,
                       trim(st.first_name || ' ' || st.last_name) AS officer,
                       COALESCE(d.name::text, '') AS department,
                       COALESCE(trim(ab.first_name || ' ' || ab.last_name), '') AS assigned_by,
                       to_char(ca.assigned_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS assigned_at,
                       ca.assigned_at AS sort_at
                FROM client_assignments ca
                JOIN clients c ON c.id = ca.client_id
                JOIN branches b ON b.id = c.branch_id
                JOIN staff_users st ON st.id = ca.staff_id
                LEFT JOIN departments d ON d.id = ca.department_id
                LEFT JOIN staff_users ab ON ab.id = ca.assigned_by
                WHERE ca.unassigned_at IS NULL

                UNION ALL

                -- Case officers recorded only on the client row.
                SELECT 'client-' || c.id::text AS id,
                       c.id::text AS client_id,
                       c.client_no::text AS client_no,
                       trim(c.first_name || ' ' || c.last_name) AS client_name,
                       b.name::text AS branch,
                       'case_officer' AS assignment_role,
                       c.case_officer_id::text AS officer_id,
                       trim(st.first_name || ' ' || st.last_name) AS officer,
                       '' AS department,
                       '' AS assigned_by,
                       '' AS assigned_at,
                       c.created_at AS sort_at
                FROM clients c
                JOIN branches b ON b.id = c.branch_id
                JOIN staff_users st ON st.id = c.case_officer_id
                WHERE c.case_officer_id IS NOT NULL
                  AND NOT EXISTS (
                      SELECT 1 FROM client_assignments ca
                      WHERE ca.client_id = c.id
                        AND ca.assignment_role = 'case_officer'
                        AND ca.unassigned_at IS NULL
                  )
            ) assignments
            ORDER BY sort_at DESC, client_no
            "#,
        )
        .fetch_all(&self.db)
        .await
        .map_err(|error| store_error("client management assignments", error))?;

        rows.iter()
            .map(|row| {
                Ok(AssignmentEntry {
                    id: text(row, "id")?,
                    client_id: text(row, "client_id")?,
                    client_no: text(row, "client_no")?,
                    client_name: text(row, "client_name")?,
                    branch: text(row, "branch")?,
                    assignment_role: text(row, "assignment_role")?,
                    officer_id: text(row, "officer_id")?,
                    officer: text(row, "officer")?,
                    department: text(row, "department")?,
                    assigned_by: text(row, "assigned_by")?,
                    assigned_at: text(row, "assigned_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(|error| store_error("client management assignment row", error))
    }

    async fn list_reassignments(
        &self,
    ) -> Result<Vec<ReassignmentEntry>, ClientManagementStoreError> {
        let rows = sqlx::query(
            r#"
            SELECT prev.id::text AS id,
                   c.id::text AS client_id,
                   c.client_no::text AS client_no,
                   trim(c.first_name || ' ' || c.last_name) AS client_name,
                   prev.assignment_role::text AS assignment_role,
                   COALESCE(trim(fs.first_name || ' ' || fs.last_name), '') AS from_officer,
                   COALESCE(trim(ts.first_name || ' ' || ts.last_name), '') AS to_officer,
                   COALESCE(trim(ab.first_name || ' ' || ab.last_name), '') AS assigned_by,
                   COALESCE(reason.reason, '') AS reason,
                   to_char(prev.unassigned_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS reassigned_at
            FROM client_assignments prev
            JOIN clients c ON c.id = prev.client_id
            LEFT JOIN staff_users fs ON fs.id = prev.staff_id
            LEFT JOIN LATERAL (
                SELECT nxt.staff_id, nxt.assigned_by
                FROM client_assignments nxt
                WHERE nxt.client_id = prev.client_id
                  AND nxt.assignment_role = prev.assignment_role
                  AND nxt.assigned_at >= prev.unassigned_at
                ORDER BY nxt.assigned_at
                LIMIT 1
            ) nxt ON TRUE
            LEFT JOIN staff_users ts ON ts.id = nxt.staff_id
            LEFT JOIN staff_users ab ON ab.id = nxt.assigned_by
            LEFT JOIN LATERAL (
                SELECT al.meta->>'reason' AS reason
                FROM audit_logs al
                WHERE al.entity_type = 'client'
                  AND al.entity_id = prev.client_id
                  AND al.action = 'client_reassigned'
                  AND al.meta->>'previous_assignment_id' = prev.id::text
                ORDER BY al.created_at DESC
                LIMIT 1
            ) reason ON TRUE
            WHERE prev.unassigned_at IS NOT NULL
              AND nxt.staff_id IS NOT NULL
            ORDER BY prev.unassigned_at DESC
            "#,
        )
        .fetch_all(&self.db)
        .await
        .map_err(|error| store_error("client management reassignments", error))?;

        rows.iter()
            .map(|row| {
                Ok(ReassignmentEntry {
                    id: text(row, "id")?,
                    client_id: text(row, "client_id")?,
                    client_no: text(row, "client_no")?,
                    client_name: text(row, "client_name")?,
                    assignment_role: text(row, "assignment_role")?,
                    from_officer: text(row, "from_officer")?,
                    to_officer: text(row, "to_officer")?,
                    assigned_by: text(row, "assigned_by")?,
                    reason: text(row, "reason")?,
                    reassigned_at: text(row, "reassigned_at")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(|error| store_error("client management reassignment row", error))
    }

    async fn list_officers(
        &self,
        role_code: &str,
    ) -> Result<Vec<OfficerEntry>, ClientManagementStoreError> {
        let rows = sqlx::query(
            r#"
            SELECT DISTINCT u.id::text AS id,
                   trim(u.first_name || ' ' || u.last_name) AS name,
                   COALESCE(u.email::text, '') AS email,
                   COALESCE(b.name::text, '') AS branch
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id
            JOIN roles r ON r.id = a.role_id
            LEFT JOIN branches b ON b.id = a.branch_id
            WHERE r.code = $1
              AND u.status::text = 'active'
            ORDER BY name
            "#,
        )
        .bind(role_code)
        .fetch_all(&self.db)
        .await
        .map_err(|error| store_error("client management officers", error))?;

        rows.iter()
            .map(|row| {
                Ok(OfficerEntry {
                    id: text(row, "id")?,
                    name: text(row, "name")?,
                    email: text(row, "email")?,
                    branch: text(row, "branch")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(|error| store_error("client management officer row", error))
    }
}

struct CurrentAssignment {
    id: Option<String>,
    officer_id: String,
}

async fn current_assignment(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    client_id: &str,
    assignment_role: &str,
) -> Result<Option<CurrentAssignment>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT id::text AS id, staff_id::text AS staff_id
        FROM client_assignments
        WHERE client_id = $1::uuid
          AND assignment_role = $2
          AND unassigned_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(client_id)
    .bind(assignment_role)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(row) = row {
        return Ok(Some(CurrentAssignment {
            id: optional(&row, "id")?,
            officer_id: text(&row, "staff_id")?,
        }));
    }
    if assignment_role == "case_officer" {
        let owner: Option<Option<String>> =
            sqlx::query_scalar("SELECT case_officer_id::text FROM clients WHERE id = $1::uuid")
                .bind(client_id)
                .fetch_optional(&mut **tx)
                .await?;
        if let Some(Some(owner)) = owner {
            return Ok(Some(CurrentAssignment {
                id: None,
                officer_id: owner,
            }));
        }
    }
    Ok(None)
}

async fn officer_department(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    officer_id: &str,
    assignment_role: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar::<_, String>(
        r#"
        SELECT d.id::text
        FROM departments d
        ORDER BY CASE
                   WHEN d.code = CASE WHEN $2 = 'case_officer' THEN 'sales' ELSE 'documentation' END THEN 0
                   WHEN EXISTS (
                       SELECT 1 FROM staff_assignments a
                       WHERE a.staff_id = $1::uuid AND a.department_id = d.id
                   ) THEN 1
                   ELSE 2
                 END,
                 d.name
        LIMIT 1
        "#,
    )
    .bind(officer_id)
    .bind(assignment_role)
    .fetch_optional(&mut **tx)
    .await
}

async fn write_assignment(
    db: &PgPool,
    write: &AssignmentWrite,
    reassign: bool,
) -> Result<AssignmentWriteOutcome, ClientManagementStoreError> {
    let context = if reassign {
        "client management reassign"
    } else {
        "client management assign"
    };
    let mut tx = db
        .begin()
        .await
        .map_err(|error| store_error(context, error))?;

    let client = sqlx::query(
        "SELECT branch_id::text AS branch_id FROM clients WHERE id = $1::uuid FOR UPDATE",
    )
    .bind(&write.client_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| store_error(context, error))?;
    let Some(client) = client else {
        return Ok(AssignmentWriteOutcome::ClientNotFound);
    };
    let branch_id = text(&client, "branch_id").map_err(|error| store_error(context, error))?;

    let eligible: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM staff_users u
            JOIN staff_assignments a ON a.staff_id = u.id
            JOIN roles r ON r.id = a.role_id
            WHERE u.id = $1::uuid
              AND u.status::text = 'active'
              AND r.code = $2
        )
        "#,
    )
    .bind(&write.officer_id)
    .bind(&write.officer_role)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| store_error(context, error))?;
    if !eligible {
        return Ok(AssignmentWriteOutcome::OfficerNotEligible);
    }

    let current = current_assignment(&mut tx, &write.client_id, &write.assignment_role)
        .await
        .map_err(|error| store_error(context, error))?;

    if reassign {
        let Some(current) = current else {
            return Ok(AssignmentWriteOutcome::NotAssigned);
        };
        if current.officer_id.eq_ignore_ascii_case(&write.officer_id) {
            return Ok(AssignmentWriteOutcome::SameOfficer);
        }
        let previous_id = if let Some(id) = current.id {
            sqlx::query("UPDATE client_assignments SET unassigned_at = now() WHERE id = $1::uuid")
                .bind(&id)
                .execute(&mut *tx)
                .await
                .map_err(|error| store_error(context, error))?;
            id
        } else {
            // The case officer was only recorded on the client row: keep that
            // history as a finished assignment before moving the client.
            sqlx::query_scalar::<_, String>(
                r#"
                INSERT INTO client_assignments
                    (client_id, staff_id, department_id, assignment_role, assigned_by, assigned_at, unassigned_at)
                SELECT $1::uuid, $2::uuid, d.id, 'case_officer', $3::uuid, c.created_at, now()
                FROM clients c,
                     LATERAL (
                        SELECT id FROM departments
                        ORDER BY CASE WHEN code = 'sales' THEN 0 ELSE 1 END, name
                        LIMIT 1
                     ) d
                WHERE c.id = $1::uuid
                RETURNING id::text
                "#,
            )
            .bind(&write.client_id)
            .bind(&current.officer_id)
            .bind(&write.assigned_by)
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| store_error(context, error))?
        };

        let department = officer_department(&mut tx, &write.officer_id, &write.assignment_role)
            .await
            .map_err(|error| store_error(context, error))?;
        let Some(department) = department else {
            return Err(store_error(context, sqlx::Error::RowNotFound));
        };
        sqlx::query(
            r#"
            INSERT INTO client_assignments (client_id, staff_id, department_id, assignment_role, assigned_by)
            VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5::uuid)
            "#,
        )
        .bind(&write.client_id)
        .bind(&write.officer_id)
        .bind(&department)
        .bind(&write.assignment_role)
        .bind(&write.assigned_by)
        .execute(&mut *tx)
        .await
        .map_err(|error| store_error(context, error))?;

        if write.assignment_role == "case_officer" {
            sqlx::query("UPDATE clients SET case_officer_id = $2::uuid WHERE id = $1::uuid")
                .bind(&write.client_id)
                .bind(&write.officer_id)
                .execute(&mut *tx)
                .await
                .map_err(|error| store_error(context, error))?;
        }

        sqlx::query(
            r#"
            INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
            VALUES ('staff', $1::uuid, 'client_reassigned', 'client', $2::uuid, $3::uuid,
                    jsonb_build_object(
                        'assignment_role', $4::text,
                        'from_officer_id', $5::text,
                        'to_officer_id', $6::text,
                        'previous_assignment_id', $7::text,
                        'reason', $8::text
                    ))
            "#,
        )
        .bind(&write.assigned_by)
        .bind(&write.client_id)
        .bind(&branch_id)
        .bind(&write.assignment_role)
        .bind(&current.officer_id)
        .bind(&write.officer_id)
        .bind(&previous_id)
        .bind(write.reason.clone().unwrap_or_default())
        .execute(&mut *tx)
        .await
        .map_err(|error| store_error(context, error))?;
    } else {
        if current.is_some() {
            return Ok(AssignmentWriteOutcome::AlreadyAssigned);
        }
        let department = officer_department(&mut tx, &write.officer_id, &write.assignment_role)
            .await
            .map_err(|error| store_error(context, error))?;
        let Some(department) = department else {
            return Err(store_error(context, sqlx::Error::RowNotFound));
        };
        sqlx::query(
            r#"
            INSERT INTO client_assignments (client_id, staff_id, department_id, assignment_role, assigned_by)
            VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5::uuid)
            "#,
        )
        .bind(&write.client_id)
        .bind(&write.officer_id)
        .bind(&department)
        .bind(&write.assignment_role)
        .bind(&write.assigned_by)
        .execute(&mut *tx)
        .await
        .map_err(|error| store_error(context, error))?;

        sqlx::query(
            r#"
            INSERT INTO audit_logs (actor_type, actor_id, action, entity_type, entity_id, branch_id, meta)
            VALUES ('staff', $1::uuid, 'client_assigned', 'client', $2::uuid, $3::uuid,
                    jsonb_build_object('assignment_role', $4::text, 'officer_id', $5::text))
            "#,
        )
        .bind(&write.assigned_by)
        .bind(&write.client_id)
        .bind(&branch_id)
        .bind(&write.assignment_role)
        .bind(&write.officer_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| store_error(context, error))?;
    }

    tx.commit()
        .await
        .map_err(|error| store_error(context, error))?;
    Ok(AssignmentWriteOutcome::Saved)
}

impl ClientManagementAssignmentStore for PgClientManagementDirectory {
    async fn assign(
        &self,
        write: &AssignmentWrite,
    ) -> Result<AssignmentWriteOutcome, ClientManagementStoreError> {
        write_assignment(&self.db, write, false).await
    }

    async fn reassign(
        &self,
        write: &AssignmentWrite,
    ) -> Result<AssignmentWriteOutcome, ClientManagementStoreError> {
        write_assignment(&self.db, write, true).await
    }
}
