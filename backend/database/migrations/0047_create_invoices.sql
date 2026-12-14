CREATE TABLE invoices (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique invoice number.
  -- Definition: TEXT, required, unique.
  invoice_no   TEXT NOT NULL UNIQUE,

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id).
  client_id    UUID NOT NULL REFERENCES clients(id),

  -- Accepted proposal this invoice was generated from.
  -- Definition: UUID, optional, references proposals(id).
  proposal_id  UUID REFERENCES proposals(id),

  -- Contract this invoice relates to.
  -- Definition: UUID, optional, references contracts(id).
  contract_id  UUID REFERENCES contracts(id),

  -- Invoice state: draft, issued, partially_paid, paid or void.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, issued, partially_paid, paid, void.
  status       TEXT NOT NULL DEFAULT 'draft'
               CHECK (status IN ('draft','issued','partially_paid','paid','void')),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency     CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Invoice total in minor units.
  -- Definition: BIGINT, required, must satisfy total_minor >= 0.
  total_minor  BIGINT NOT NULL CHECK (total_minor >= 0),

  -- Date the invoice was issued.
  -- Definition: DATE, optional.
  issued_on    DATE,

  -- Date payment is due. Drives reminders.
  -- Definition: DATE, optional.
  due_on       DATE,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by   UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_invoices_client ON invoices (client_id, created_at DESC);
CREATE INDEX idx_invoices_status_due ON invoices (status, due_on);
CREATE INDEX idx_invoices_proposal ON invoices (proposal_id);
CREATE INDEX idx_invoices_page ON invoices (created_at DESC, id DESC);