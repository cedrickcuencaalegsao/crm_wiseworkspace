CREATE TABLE proposal_payment_milestones (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal version the payment plan belongs to.
  -- Definition: UUID, required, references proposal_versions(id), deleted together with the parent row.
  version_id   UUID NOT NULL REFERENCES proposal_versions(id) ON DELETE CASCADE,

  -- Name of the installment, for example Deposit.
  -- Definition: TEXT, required.
  label        TEXT NOT NULL,

  -- Amount due for this installment in minor units.
  -- Definition: BIGINT, required, must satisfy amount_minor > 0.
  amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),

  -- Date this installment is due.
  -- Definition: DATE, optional.
  due_on       DATE,

  -- Position used to order rows when displayed. Lower numbers come first.
  -- Definition: INT, required, default 0.
  sort_order   INT NOT NULL DEFAULT 0
);
CREATE INDEX idx_proposal_milestones_version ON proposal_payment_milestones (version_id, sort_order);