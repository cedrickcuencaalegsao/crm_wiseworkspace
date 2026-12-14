CREATE TABLE lead_event_registrations (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead that registered.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id       UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Event the lead registered for.
  -- Definition: UUID, required, references events(id), deleted together with the parent row.
  event_id      UUID NOT NULL REFERENCES events(id) ON DELETE CASCADE,

  -- When the lead registered.
  -- Definition: TIMESTAMPTZ, required, default now().
  registered_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- Whether the lead actually showed up.
  -- Definition: BOOLEAN, required, default FALSE.
  attended      BOOLEAN NOT NULL DEFAULT FALSE,
  UNIQUE (lead_id, event_id)
);
CREATE INDEX idx_lead_event_reg_event ON lead_event_registrations (event_id);