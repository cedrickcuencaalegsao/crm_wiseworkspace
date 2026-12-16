-- What the lead is asking about (Student Visa, Work Permit, and so on).
-- Definition: TEXT, required, default ''.
ALTER TABLE leads
  ADD COLUMN interest TEXT NOT NULL DEFAULT '';

CREATE TABLE lead_engagements (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead this interaction is about.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id     UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Staff member who had the interaction.
  -- Definition: UUID, required, references staff_users(id).
  staff_id    UUID NOT NULL REFERENCES staff_users(id),

  -- Type of interaction: call, meeting, email, chat, visit or other.
  -- Definition: TEXT, required, allowed values: call, meeting, email, chat, visit, other.
  kind        TEXT NOT NULL CHECK (kind IN ('call','meeting','email','chat','visit','other')),

  -- What was discussed or agreed.
  -- Definition: TEXT, required.
  summary     TEXT NOT NULL,

  -- When the interaction took place.
  -- Definition: TIMESTAMPTZ, required, default now().
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_lead_engagements_lead ON lead_engagements (lead_id, occurred_at DESC, id DESC);
CREATE INDEX idx_lead_engagements_staff ON lead_engagements (staff_id, occurred_at DESC);
