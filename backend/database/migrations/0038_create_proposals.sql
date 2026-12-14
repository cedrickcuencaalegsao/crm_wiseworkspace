CREATE TABLE proposals (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique proposal number.
  -- Definition: TEXT, required, unique.
  proposal_no        TEXT NOT NULL UNIQUE,

  -- Client the proposal is for.
  -- Definition: UUID, required, references clients(id).
  client_id          UUID NOT NULL REFERENCES clients(id),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id          UUID NOT NULL REFERENCES branches(id),

  -- Template the proposal started from. Optional.
  -- Definition: UUID, optional, references proposal_templates(id).
  template_id        UUID REFERENCES proposal_templates(id),

  -- Staff member responsible for the proposal.
  -- Definition: UUID, required, references staff_users(id).
  owner_id           UUID NOT NULL REFERENCES staff_users(id),

  -- Proposal state: draft, pending_approval, approved, sent, viewed, negotiation, accepted, rejected or expired.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, pending_approval, approved, sent, viewed, negotiation, accepted, rejected, expired.
  status             TEXT NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','pending_approval','approved','sent','viewed',
                                       'negotiation','accepted','rejected','expired')),

  -- Latest version of the proposal. Older versions are kept untouched.
  -- Definition: UUID, optional.
  current_version_id UUID,

  -- Currency of the proposal total.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency           CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Total price of the current version in minor units.
  -- Definition: BIGINT, required, default 0, must satisfy total_minor >= 0.
  total_minor        BIGINT NOT NULL DEFAULT 0 CHECK (total_minor >= 0),

  -- Last day the client can accept the proposal.
  -- Definition: DATE, optional.
  valid_until        DATE,

  -- When the proposal was sent to the client.
  -- Definition: TIMESTAMPTZ, optional.
  sent_at            TIMESTAMPTZ,

  -- When the client accepted the proposal.
  -- Definition: TIMESTAMPTZ, optional.
  accepted_at        TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposals_branch_page ON proposals (branch_id, created_at DESC, id DESC);
CREATE INDEX idx_proposals_client ON proposals (client_id, created_at DESC);
CREATE INDEX idx_proposals_owner_status ON proposals (owner_id, status);
CREATE INDEX idx_proposals_expiry ON proposals (valid_until) WHERE status IN ('sent','viewed','negotiation');