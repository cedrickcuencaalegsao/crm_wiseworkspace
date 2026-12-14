CREATE TABLE lead_sources (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable source key.
  -- Definition: CITEXT, required, unique.
  code       CITEXT NOT NULL UNIQUE,

  -- Display name, for example Facebook, Walk-in or Education Fair.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);