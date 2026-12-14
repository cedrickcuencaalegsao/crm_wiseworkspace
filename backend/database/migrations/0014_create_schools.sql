CREATE TABLE schools (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- School name.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Country where the school is.
  -- Definition: UUID, optional, references countries(id).
  country_id UUID REFERENCES countries(id),

  -- City where the school is.
  -- Definition: TEXT, optional.
  city       TEXT,

  -- School website address.
  -- Definition: TEXT, optional.
  website    TEXT,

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
CREATE INDEX idx_schools_country ON schools (country_id);
CREATE INDEX idx_schools_name_trgm ON schools USING gin (name gin_trgm_ops);