CREATE TABLE payments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                       UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Human-friendly unique payment number.
  -- Definition: TEXT, required, unique.
  payment_no               TEXT NOT NULL UNIQUE,

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id).
  client_id                UUID NOT NULL REFERENCES clients(id),

  -- Invoice this payment settles. Optional.
  -- Definition: UUID, optional, references invoices(id).
  invoice_id               UUID REFERENCES invoices(id),

  -- Proposal this payment is for. Optional.
  -- Definition: UUID, optional, references proposals(id).
  proposal_id              UUID REFERENCES proposals(id),

  -- How it was paid: stripe, bank_transfer, cash, e_wallet or other.
  -- Definition: TEXT, required, allowed values: stripe, bank_transfer, cash, e_wallet, other.
  method                   TEXT NOT NULL
                           CHECK (method IN ('stripe','bank_transfer','cash','e_wallet','other')),

  -- Payment state: pending, succeeded, failed, refunded or partially_refunded.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, succeeded, failed, refunded, partially_refunded.
  status                   TEXT NOT NULL DEFAULT 'pending'
                           CHECK (status IN ('pending','succeeded','failed','refunded','partially_refunded')),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), required, must be a 3-letter uppercase code.
  currency                 CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),

  -- Amount paid in minor units. Must be above zero.
  -- Definition: BIGINT, required, must satisfy amount_minor > 0.
  amount_minor             BIGINT NOT NULL CHECK (amount_minor > 0),

  -- Rate used if the amount was converted. Empty when no conversion happened.
  -- Definition: NUMERIC(18,8), optional.
  exchange_rate            NUMERIC(18,8),            -- recorded only when a conversion was used

  -- Stripe payment ID for card payments. Used to match Stripe webhooks.
  -- Definition: TEXT, optional, unique.
  stripe_payment_intent_id TEXT UNIQUE,

  -- Bank or receipt reference typed in by staff.
  -- Definition: TEXT, optional.
  reference_no             TEXT,

  -- When the money was received.
  -- Definition: TIMESTAMPTZ, optional.
  received_at              TIMESTAMPTZ,

  -- Staff member who recorded a manual payment.
  -- Definition: UUID, optional, references staff_users(id).
  recorded_by              UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_payments_client ON payments (client_id, received_at DESC);
CREATE INDEX idx_payments_invoice ON payments (invoice_id);
CREATE INDEX idx_payments_proposal ON payments (proposal_id);
CREATE INDEX idx_payments_status ON payments (status, created_at DESC);
CREATE INDEX idx_payments_page ON payments (created_at DESC, id DESC);