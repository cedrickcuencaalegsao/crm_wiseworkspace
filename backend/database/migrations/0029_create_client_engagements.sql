CREATE TABLE client_engagements (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id   UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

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
CREATE INDEX idx_client_engagements_client ON client_engagements (client_id, occurred_at DESC, id DESC);
CREATE INDEX idx_client_engagements_staff ON client_engagements (staff_id, occurred_at DESC);