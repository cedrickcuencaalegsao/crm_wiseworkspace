CREATE TABLE refunds (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Payment being refunded.
  -- Definition: UUID, required, references payments(id).
  payment_id       UUID NOT NULL REFERENCES payments(id),

  -- Amount refunded in minor units.
  -- Definition: BIGINT, required, must satisfy amount_minor > 0.
  amount_minor     BIGINT NOT NULL CHECK (amount_minor > 0),

  -- Why the refund was made.
  -- Definition: TEXT, optional.
  reason           TEXT,

  -- Refund state: pending, succeeded or failed.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, succeeded, failed.
  status           TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','succeeded','failed')),

  -- Stripe refund ID for card refunds.
  -- Definition: TEXT, optional, unique.
  stripe_refund_id TEXT UNIQUE,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by       UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_refunds_payment ON refunds (payment_id);