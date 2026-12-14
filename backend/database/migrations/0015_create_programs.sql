CREATE TABLE programs (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- School that offers the program.
  -- Definition: UUID, required, references schools(id).
  school_id       UUID NOT NULL REFERENCES schools(id),

  -- Program name.
  -- Definition: TEXT, required.
  name            TEXT NOT NULL,

  -- Study level, for example diploma, bachelor or master.
  -- Definition: TEXT, optional.
  level           TEXT,                      -- diploma, bachelor, master, ...

  -- Length of the program in months.
  -- Definition: INT, optional.
  duration_months INT,

  -- Tuition fee in minor units (for example cents) to avoid rounding errors.
  -- Definition: BIGINT, optional, must satisfy tuition_minor >= 0.
  tuition_minor   BIGINT CHECK (tuition_minor >= 0),

  -- ISO 4217 currency code that the amount columns of this row are expressed in.
  -- Definition: CHAR(3), optional, must be a 3-letter uppercase code.
  currency        CHAR(3) CHECK (currency ~ '^[A-Z]{3}$'),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active       BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_programs_school ON programs (school_id);
CREATE INDEX idx_programs_name_trgm ON programs USING gin (name gin_trgm_ops);