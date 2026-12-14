CREATE TABLE document_types (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable key (passport, permit, ielts).
  -- Definition: CITEXT, required, unique.
  code             CITEXT NOT NULL UNIQUE,

  -- Display name of the document type.
  -- Definition: TEXT, required.
  name             TEXT NOT NULL,

  -- If true, uploads of this type must have an expiry date, which drives reminders.
  -- Definition: BOOLEAN, required, default FALSE.
  requires_expiry  BOOLEAN NOT NULL DEFAULT FALSE,   -- passport, permit, test results

  -- If true, the document gets strict access control and extra logging.
  -- Definition: BOOLEAN, required, default FALSE.
  is_sensitive     BOOLEAN NOT NULL DEFAULT FALSE,   -- strict access and logging

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active        BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);