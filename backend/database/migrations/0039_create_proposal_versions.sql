CREATE TABLE proposal_versions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal this version belongs to.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id    UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version number, starting at 1 and unique per proposal.
  -- Definition: INT, required.
  version_no     INT NOT NULL,

  -- Full proposal body as structured JSON, exactly as sent.
  -- Definition: JSONB, required, default '{}'::jsonb.
  content        JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Sum of line items before discounts and tax, in minor units.
  -- Definition: BIGINT, required, default 0.
  subtotal_minor BIGINT NOT NULL DEFAULT 0,

  -- Total discount in minor units.
  -- Definition: BIGINT, required, default 0.
  discount_minor BIGINT NOT NULL DEFAULT 0,

  -- Total tax in minor units.
  -- Definition: BIGINT, required, default 0.
  tax_minor      BIGINT NOT NULL DEFAULT 0,

  -- Final price in minor units.
  -- Definition: BIGINT, required, default 0.
  total_minor    BIGINT NOT NULL DEFAULT 0,

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency       CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Set when the version is sent. Locked versions can never be edited, only replaced by a new version.
  -- Definition: BOOLEAN, required, default FALSE.
  is_locked      BOOLEAN NOT NULL DEFAULT FALSE,   -- set when sent

  -- Staff member who created this version.
  -- Definition: UUID, required, references staff_users(id).
  created_by     UUID NOT NULL REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (proposal_id, version_no)
);
CREATE INDEX idx_proposal_versions_proposal ON proposal_versions (proposal_id, version_no DESC);

ALTER TABLE proposals
  ADD CONSTRAINT fk_proposals_current_version
  FOREIGN KEY (current_version_id) REFERENCES proposal_versions(id);

CREATE OR REPLACE FUNCTION proposal_versions_block_locked_edit() RETURNS trigger AS $$
BEGIN
  IF OLD.is_locked THEN
    RAISE EXCEPTION 'locked proposal versions are immutable; create a new version';
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_proposal_versions_locked
  BEFORE UPDATE ON proposal_versions
  FOR EACH ROW EXECUTE FUNCTION proposal_versions_block_locked_edit();