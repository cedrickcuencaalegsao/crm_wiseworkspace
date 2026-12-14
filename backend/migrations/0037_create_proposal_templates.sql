CREATE TABLE proposal_templates (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Template name shown in the template library.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Group used to organize templates.
  -- Definition: TEXT, optional.
  category   TEXT,

  -- Template body as structured JSON (sections, blocks, tables).
  -- Definition: JSONB, required, default '{}'::jsonb.
  content    JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Template version number.
  -- Definition: INT, required, default 1.
  version_no INT NOT NULL DEFAULT 1,

  -- Hide the template from the library without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposal_templates_category ON proposal_templates (category) WHERE is_active;