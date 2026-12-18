-- Targeted indexes for Lead management REST table views (GET /api/leads).
-- Recently encoded (ORDER BY created_at DESC, id DESC) already uses
-- idx_leads_branch_page from migration 0022.

-- Streams latest assignment history rows in assigned_at DESC order.
CREATE INDEX IF NOT EXISTS idx_lead_assignments_recent
    ON lead_assignments (assigned_at DESC, id DESC);

-- Streams assigned leads without assignment history in updated_at DESC order.
CREATE INDEX IF NOT EXISTS idx_leads_branch_assigned_updated
    ON leads (branch_id, updated_at DESC, id DESC)
    WHERE assigned_to IS NOT NULL;

ANALYZE leads;
ANALYZE lead_assignments;