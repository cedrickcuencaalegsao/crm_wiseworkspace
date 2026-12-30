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
    let row: Option<(String, String)> = crate::infrastructure::lead_scope_queries::lead_scope_1(db, staff_id).await?;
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
