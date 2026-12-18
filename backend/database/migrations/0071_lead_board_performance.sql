-- Indexes for the lead board, the per-stage totals, and the new-lead count.
CREATE INDEX IF NOT EXISTS idx_leads_board_stage
    ON leads (branch_id, stage_id, created_at DESC, id DESC);

-- Officers see leads assigned to them or created by them.
CREATE INDEX IF NOT EXISTS idx_leads_board_assigned
    ON leads (branch_id, assigned_to, stage_id, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_leads_board_creator
    ON leads (branch_id, created_by, stage_id, created_at DESC, id DESC);

-- Lets the per-stage totals be read from the index alone.
CREATE INDEX IF NOT EXISTS idx_leads_stage_totals
    ON leads (branch_id, stage_id)
    INCLUDE (status, rank_score, assigned_to, created_by);

-- Lets the new-lead badge count be read from the index alone.
CREATE INDEX IF NOT EXISTS idx_leads_new_count
    ON leads (branch_id, status)
    INCLUDE (assigned_to, created_by)
    WHERE status = 'new';

ANALYZE leads;