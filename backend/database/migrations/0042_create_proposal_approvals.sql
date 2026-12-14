CREATE TABLE proposal_approvals (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal being approved.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version the approver is reviewing.
  -- Definition: UUID, required, references proposal_versions(id).
  version_id  UUID NOT NULL REFERENCES proposal_versions(id),

  -- Approval level in the chain (1 first). One decision per level per version.
  -- Definition: INT, required, must satisfy level_no > 0.
  level_no    INT NOT NULL CHECK (level_no > 0),

  -- Staff member who must decide.
  -- Definition: UUID, required, references staff_users(id).
  approver_id UUID NOT NULL REFERENCES staff_users(id),

  -- Decision: pending, approved, rejected or revision_requested.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, approved, rejected, revision_requested.
  status      TEXT NOT NULL DEFAULT 'pending'
              CHECK (status IN ('pending','approved','rejected','revision_requested')),

  -- Reason or feedback from the approver.
  -- Definition: TEXT, optional.
  comment     TEXT,

  -- When a decision is due.
  -- Definition: TIMESTAMPTZ, optional.
  deadline_at TIMESTAMPTZ,

  -- When the approver decided.
  -- Definition: TIMESTAMPTZ, optional.
  decided_at  TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (version_id, level_no)
);
CREATE INDEX idx_proposal_approvals_inbox ON proposal_approvals (approver_id, status, deadline_at);
CREATE INDEX idx_proposal_approvals_proposal ON proposal_approvals (proposal_id);