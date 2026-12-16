//! Branch and role used both when a lead is created and when the kanban is read.
//! The two must agree, or a captured lead is stored in one branch and the board looks in another.

use sqlx::PgPool;

pub struct LeadAccess {
    pub staff_id: String,
    pub branch_id: String,
    pub role: String,
    pub sees_all: bool,
}

/// Primary assignment in order: admin, marketing manager, sales manager, then officer.
pub async fn lead_access(db: &PgPool, staff_id: &str) -> Result<Option<LeadAccess>, sqlx::Error> {
    let row: Option<(String, String)> = sqlx::query_as(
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
    .bind(staff_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(branch_id, role)| {
        // Officers see leads they captured or are assigned. Managers and
        // admins see the whole branch, matching the department boards.
        let sees_all = matches!(
            role.as_str(),
            "admin" | "marketing_manager" | "sales_manager"
        );
        LeadAccess {
            staff_id: staff_id.to_owned(),
            branch_id,
            role,
            sees_all,
        }
    }))
}
