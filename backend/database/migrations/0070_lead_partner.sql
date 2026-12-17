-- Optional partner school or company chosen when the lead was captured.
-- Definition: UUID, optional, references partner_institutions(id).
ALTER TABLE leads
  ADD COLUMN partner_institution_id UUID REFERENCES partner_institutions(id);

CREATE INDEX idx_leads_partner ON leads (partner_institution_id);
