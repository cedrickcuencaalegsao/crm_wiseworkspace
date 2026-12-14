CREATE TABLE branches (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Short unique branch code used in references and filters.
  -- Definition: CITEXT, required, unique.
  code        CITEXT NOT NULL UNIQUE,

  -- Display name of the branch.
  -- Definition: TEXT, required.
  name        TEXT NOT NULL,

  -- ISO 2-letter code of the country the branch operates in.
  -- Definition: CHAR(2), required, default 'PH'.
  country_code CHAR(2) NOT NULL DEFAULT 'PH',

  -- IANA time zone used to show times for this branch.
  -- Definition: TEXT, required, default 'Asia/Manila'.
  timezone    TEXT NOT NULL DEFAULT 'Asia/Manila',

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active   BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);