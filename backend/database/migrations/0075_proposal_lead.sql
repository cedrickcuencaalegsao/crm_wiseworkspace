-- Proposals written on the lead profile, before the lead becomes a client.
-- A lead proposal has lead_id set and client_id empty until the lead converts;
-- conversion then fills client_id with the new client folio.

-- The client is empty while the proposal belongs to a lead only.
-- Definition: UUID, optional, references clients(id).
ALTER TABLE proposals
  ALTER COLUMN client_id DROP NOT NULL;

-- Lead the proposal was written for.
-- Definition: UUID, optional, references leads(id). Deleting the lead deletes its proposal.
ALTER TABLE proposals
  ADD COLUMN lead_id UUID REFERENCES leads(id) ON DELETE CASCADE;

-- Every proposal belongs to a client, a lead, or both.
ALTER TABLE proposals
  ADD CONSTRAINT proposals_party_check CHECK (client_id IS NOT NULL OR lead_id IS NOT NULL);

-- One proposal per lead.
CREATE UNIQUE INDEX idx_proposals_lead ON proposals (lead_id) WHERE lead_id IS NOT NULL;