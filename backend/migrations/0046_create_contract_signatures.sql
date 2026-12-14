CREATE TABLE contract_signatures (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Contract that was signed.
  -- Definition: UUID, required, references contracts(id), deleted together with the parent row.
  contract_id   UUID NOT NULL REFERENCES contracts(id) ON DELETE CASCADE,

  -- Whether staff or the client signed.
  -- Definition: TEXT, required, allowed values: staff, portal.
  signer_type   TEXT NOT NULL CHECK (signer_type IN ('staff','portal')),

  -- ID of the signer in staff_users or portal_users.
  -- Definition: UUID, required.
  signer_id     UUID NOT NULL,

  -- When the signature was made.
  -- Definition: TIMESTAMPTZ, required, default now().
  signed_at     TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address    INET,

  -- Browser or device identifier sent with the request.
  -- Definition: TEXT, optional.
  user_agent    TEXT,

  -- Hash of the exact content that was signed. Proves what the signer saw.
  -- Definition: TEXT, required.
  evidence_hash TEXT NOT NULL,        -- hash of the exact signed content
  UNIQUE (contract_id, signer_type, signer_id)
);
CREATE INDEX idx_contract_signatures_contract ON contract_signatures (contract_id);