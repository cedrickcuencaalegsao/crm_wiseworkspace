CREATE TABLE message_templates (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Template name shown to staff.
  -- Definition: TEXT, required.
  name                 TEXT NOT NULL,

  -- Channel the template is for.
  -- Definition: TEXT, required.
  channel              TEXT NOT NULL,

  -- Message text. Supports {{variables}} filled in per recipient.
  -- Definition: TEXT, required.
  body                 TEXT NOT NULL,              -- supports {{variables}}

  -- ID of the template approved by the provider (needed for WhatsApp outside the 24-hour window).
  -- Definition: TEXT, optional.
  provider_template_id TEXT,                       -- approved WhatsApp template

  -- Provider approval state: draft, pending, approved or rejected.
  -- Definition: TEXT, required, default 'draft', allowed values: draft, pending, approved, rejected.
  approval_status      TEXT NOT NULL DEFAULT 'draft'
                       CHECK (approval_status IN ('draft','pending','approved','rejected')),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active            BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (channel, name)
);