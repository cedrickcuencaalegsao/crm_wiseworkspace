CREATE TABLE contracts (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique contract number.
  -- Definition: TEXT, required, unique.
  contract_no        TEXT NOT NULL UNIQUE,

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id).
  client_id          UUID NOT NULL REFERENCES clients(id),

  -- Proposal this contract came from. Optional.
  -- Definition: UUID, optional, references proposals(id).
  proposal_id        UUID REFERENCES proposals(id),

  -- Earlier version or the contract being renewed. Empty for the first one.
  -- Definition: UUID, optional, references contracts(id).
  parent_contract_id UUID REFERENCES contracts(id),     -- previous version or renewal

  -- Contract type: initial_consultation, moa_education, moa_generic or retainer.
  -- Definition: TEXT, required, allowed values: initial_consultation, moa_education, moa_generic, retainer.
  kind               TEXT NOT NULL CHECK (kind IN
                     ('initial_consultation','moa_education','moa_generic','retainer')),

  -- Contract state: draft, sent, signed, active, expired or cancelled.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, sent, signed, active, expired, cancelled.
  status             TEXT NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','sent','signed','active','expired','cancelled')),

  -- Version number. Signed contracts are never edited, a new version is created instead.
  -- Definition: INT, required, default 1.
  version_no         INT NOT NULL DEFAULT 1,

  -- Contract body as structured JSON.
  -- Definition: JSONB, required, default '{}'::jsonb.
  content            JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Generated PDF of the contract stored as a client document.
  -- Definition: UUID, optional, references client_documents(id).
  document_id        UUID REFERENCES client_documents(id),

  -- Date the contract takes effect.
  -- Definition: DATE, optional.
  starts_on          DATE,

  -- Date the contract ends. Drives renewal alerts.
  -- Definition: DATE, optional.
  expires_on         DATE,

  -- When the contract was fully signed. Once set, the content is locked.
  -- Definition: TIMESTAMPTZ, optional.
  signed_at          TIMESTAMPTZ,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by         UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_contracts_client ON contracts (client_id, created_at DESC);
CREATE INDEX idx_contracts_proposal ON contracts (proposal_id);
CREATE INDEX idx_contracts_status_expiry ON contracts (status, expires_on);
CREATE INDEX idx_contracts_kind ON contracts (kind, created_at DESC, id DESC);

CREATE OR REPLACE FUNCTION contracts_block_signed_edit() RETURNS trigger AS $$
BEGIN
  IF OLD.signed_at IS NOT NULL
     AND (NEW.content IS DISTINCT FROM OLD.content
          OR NEW.client_id IS DISTINCT FROM OLD.client_id
          OR NEW.kind IS DISTINCT FROM OLD.kind) THEN
    RAISE EXCEPTION 'signed contracts are immutable; create a new version';
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_contracts_signed
  BEFORE UPDATE ON contracts
  FOR EACH ROW EXECUTE FUNCTION contracts_block_signed_edit();