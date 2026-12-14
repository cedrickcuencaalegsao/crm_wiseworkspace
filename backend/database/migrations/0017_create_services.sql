CREATE TABLE services (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable service key.
  -- Definition: CITEXT, required, unique.
  code                CITEXT NOT NULL UNIQUE,

  -- Service name shown in proposals.
  -- Definition: TEXT, required.
  name                TEXT NOT NULL,

  -- Free-text explanation shown to staff.
  -- Definition: TEXT, optional.
  description         TEXT,

  -- Suggested price in minor units. Can be changed per proposal.
  -- Definition: BIGINT, optional, must satisfy default_price_minor >= 0.
  default_price_minor BIGINT CHECK (default_price_minor >= 0),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), optional, must be a 3-letter uppercase code.
  currency            CHAR(3) CHECK (currency ~ '^[A-Z]{3}$'),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active           BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);