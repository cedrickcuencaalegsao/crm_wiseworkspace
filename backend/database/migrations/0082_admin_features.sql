-- Admin features (features.md A.5, A.8, A.9, A.16).
-- Adds agency settings, country checklists, fee schedule, institution details,
-- program intakes, and branch/country columns on contracts, invoices and payments.
-- No lead or staff rows are inserted.

-- A.5 and A.9: agency-wide settings (MFA policy, branding).
CREATE TABLE IF NOT EXISTS app_settings (
  key        TEXT PRIMARY KEY,
  value      JSONB NOT NULL DEFAULT '{}'::jsonb,
  updated_by UUID REFERENCES staff_users(id),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO app_settings (key, value) VALUES
  ('mfa_policy', '{"mode": "optional"}'::jsonb),
  ('branding', '{"company_name": "Wise Workspace", "primary_color": "#264dcd", "logo_url": "", "support_email": ""}'::jsonb)
ON CONFLICT (key) DO NOTHING;

-- A.9: document and visa checklists per destination country.
CREATE TABLE IF NOT EXISTS country_checklists (
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  country_id       UUID NOT NULL REFERENCES countries(id) ON DELETE CASCADE,
  kind             TEXT NOT NULL CHECK (kind IN ('document', 'visa')),
  document_type_id UUID REFERENCES document_types(id) ON DELETE SET NULL,
  label            TEXT NOT NULL,
  is_required      BOOLEAN NOT NULL DEFAULT TRUE,
  sort_order       INT NOT NULL DEFAULT 0,
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_country_checklists_country ON country_checklists (country_id, kind, sort_order);

-- A.9: agency fees.
CREATE TABLE IF NOT EXISTS fee_schedule (
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  code         CITEXT NOT NULL UNIQUE,
  name         TEXT NOT NULL,
  amount_minor BIGINT NOT NULL DEFAULT 0 CHECK (amount_minor >= 0),
  currency     CHAR(3) NOT NULL DEFAULT 'PHP' CHECK (currency ~ '^[A-Z]{3}$'),
  country_id   UUID REFERENCES countries(id) ON DELETE SET NULL,
  branch_id    UUID REFERENCES branches(id) ON DELETE SET NULL,
  is_active    BOOLEAN NOT NULL DEFAULT TRUE,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A.8: institution details.
ALTER TABLE schools
  ADD COLUMN IF NOT EXISTS commission_rate NUMERIC(6,3) CHECK (commission_rate IS NULL OR (commission_rate >= 0 AND commission_rate <= 100)),
  ADD COLUMN IF NOT EXISTS commission_note TEXT,
  ADD COLUMN IF NOT EXISTS entry_requirements TEXT,
  ADD COLUMN IF NOT EXISTS application_fee_minor BIGINT CHECK (application_fee_minor IS NULL OR application_fee_minor >= 0),
  ADD COLUMN IF NOT EXISTS fee_currency CHAR(3) CHECK (fee_currency IS NULL OR fee_currency ~ '^[A-Z]{3}$');

-- A.8: program intakes.
CREATE TABLE IF NOT EXISTS program_intakes (
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  program_id UUID NOT NULL REFERENCES programs(id) ON DELETE CASCADE,
  name       TEXT NOT NULL,
  starts_on  DATE,
  closes_on  DATE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_program_intakes_program ON program_intakes (program_id, starts_on);

-- A.16: branch and country on contracts, invoices and payments, copied from the client.
ALTER TABLE proposals ADD COLUMN IF NOT EXISTS country_id UUID REFERENCES countries(id);
ALTER TABLE contracts
  ADD COLUMN IF NOT EXISTS branch_id UUID REFERENCES branches(id),
  ADD COLUMN IF NOT EXISTS country_id UUID REFERENCES countries(id);
ALTER TABLE invoices
  ADD COLUMN IF NOT EXISTS branch_id UUID REFERENCES branches(id),
  ADD COLUMN IF NOT EXISTS country_id UUID REFERENCES countries(id);
ALTER TABLE payments
  ADD COLUMN IF NOT EXISTS branch_id UUID REFERENCES branches(id),
  ADD COLUMN IF NOT EXISTS country_id UUID REFERENCES countries(id);

UPDATE proposals p SET country_id = c.destination_country_id
  FROM clients c WHERE c.id = p.client_id AND p.country_id IS NULL;
UPDATE proposals p SET country_id = l.destination_country_id
  FROM leads l WHERE l.id = p.lead_id AND p.country_id IS NULL;

UPDATE contracts t SET branch_id = c.branch_id, country_id = COALESCE(t.country_id, c.destination_country_id)
  FROM clients c WHERE c.id = t.client_id AND t.branch_id IS NULL;
UPDATE invoices i SET branch_id = c.branch_id, country_id = COALESCE(i.country_id, c.destination_country_id)
  FROM clients c WHERE c.id = i.client_id AND i.branch_id IS NULL;
UPDATE payments p SET branch_id = c.branch_id, country_id = COALESCE(p.country_id, c.destination_country_id)
  FROM clients c WHERE c.id = p.client_id AND p.branch_id IS NULL;

CREATE INDEX IF NOT EXISTS idx_contracts_branch ON contracts (branch_id);
CREATE INDEX IF NOT EXISTS idx_invoices_branch ON invoices (branch_id);
CREATE INDEX IF NOT EXISTS idx_payments_branch ON payments (branch_id);

-- New contracts, invoices and payments take the branch and country of their client.
CREATE OR REPLACE FUNCTION fill_client_branch_country() RETURNS trigger AS $$
DECLARE
  c_branch UUID;
  c_country UUID;
BEGIN
  IF NEW.branch_id IS NULL OR NEW.country_id IS NULL THEN
    SELECT c.branch_id, c.destination_country_id INTO c_branch, c_country
    FROM clients c WHERE c.id = NEW.client_id;
    NEW.branch_id := COALESCE(NEW.branch_id, c_branch);
    NEW.country_id := COALESCE(NEW.country_id, c_country);
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_contracts_branch_country ON contracts;
CREATE TRIGGER trg_contracts_branch_country BEFORE INSERT ON contracts
  FOR EACH ROW EXECUTE FUNCTION fill_client_branch_country();
DROP TRIGGER IF EXISTS trg_invoices_branch_country ON invoices;
CREATE TRIGGER trg_invoices_branch_country BEFORE INSERT ON invoices
  FOR EACH ROW EXECUTE FUNCTION fill_client_branch_country();
DROP TRIGGER IF EXISTS trg_payments_branch_country ON payments;
CREATE TRIGGER trg_payments_branch_country BEFORE INSERT ON payments
  FOR EACH ROW EXECUTE FUNCTION fill_client_branch_country();

-- New proposals take the destination country of their client or lead.
CREATE OR REPLACE FUNCTION fill_proposal_country() RETURNS trigger AS $$
BEGIN
  IF NEW.country_id IS NULL THEN
    IF NEW.client_id IS NOT NULL THEN
      SELECT c.destination_country_id INTO NEW.country_id FROM clients c WHERE c.id = NEW.client_id;
    END IF;
    IF NEW.country_id IS NULL AND NEW.lead_id IS NOT NULL THEN
      SELECT l.destination_country_id INTO NEW.country_id FROM leads l WHERE l.id = NEW.lead_id;
    END IF;
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_proposals_country ON proposals;
CREATE TRIGGER trg_proposals_country BEFORE INSERT ON proposals
  FOR EACH ROW EXECUTE FUNCTION fill_proposal_country();

-- Keep updated_at current on the new tables.
DROP TRIGGER IF EXISTS trg_country_checklists_updated ON country_checklists;
CREATE TRIGGER trg_country_checklists_updated BEFORE UPDATE ON country_checklists
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();
DROP TRIGGER IF EXISTS trg_fee_schedule_updated ON fee_schedule;
CREATE TRIGGER trg_fee_schedule_updated BEFORE UPDATE ON fee_schedule
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();
DROP TRIGGER IF EXISTS trg_program_intakes_updated ON program_intakes;
CREATE TRIGGER trg_program_intakes_updated BEFORE UPDATE ON program_intakes
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();
