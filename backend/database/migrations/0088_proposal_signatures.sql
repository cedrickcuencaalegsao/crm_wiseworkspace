-- E-signature for proposals (features.md client flow: "Proposal or contract" -> "accept or sign").
-- Contract signatures already live in contract_signatures (0046, 0079).
-- A proposal signature records the client's typed electronic signature when they
-- approve a proposal in the client portal, with the same evidence as contracts.

CREATE TABLE IF NOT EXISTS proposal_signatures (
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  proposal_id   UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,
  -- Whether staff or the client signed.
  signer_type   TEXT NOT NULL CHECK (signer_type IN ('staff','portal')),
  -- ID of the signer in staff_users or portal_users.
  signer_id     UUID NOT NULL,
  signed_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  ip_address    INET,
  user_agent    TEXT,
  -- SHA-256 of the proposal, its current version content, the signer and the time.
  evidence_hash TEXT NOT NULL,
  signer_name   TEXT,
  signature_data TEXT,
  consent_accepted BOOLEAN NOT NULL DEFAULT TRUE,
  UNIQUE (proposal_id, signer_type, signer_id)
);
CREATE INDEX IF NOT EXISTS idx_proposal_signatures_proposal ON proposal_signatures (proposal_id, signed_at);
