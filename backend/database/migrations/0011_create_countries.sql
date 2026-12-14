CREATE TABLE countries (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Official 2-letter country code (ISO 3166-1 alpha-2).
  -- Definition: CHAR(2), required, unique.
  iso2       CHAR(2) NOT NULL UNIQUE,

  -- Country name shown in forms.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- International phone prefix, for example +63.
  -- Definition: TEXT, optional.
  dial_code  TEXT,

  -- Marks countries that clients can be moved to.
  -- Definition: BOOLEAN, required, default FALSE.
  is_destination BOOLEAN NOT NULL DEFAULT FALSE,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE
);
CREATE INDEX idx_countries_name_trgm ON countries USING gin (name gin_trgm_ops);