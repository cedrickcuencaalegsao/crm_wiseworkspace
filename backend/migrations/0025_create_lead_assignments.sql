CREATE TABLE lead_assignments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead that was assigned or reassigned.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id       UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Previous owner. Empty for the first assignment.
  -- Definition: UUID, optional, references staff_users(id).
  from_staff_id UUID REFERENCES staff_users(id),

  -- New owner.
  -- Definition: UUID, required, references staff_users(id).
  to_staff_id   UUID NOT NULL REFERENCES staff_users(id),

  -- Why the lead was reassigned.
  -- Definition: TEXT, optional.
  reason        TEXT,

  -- Staff member who made the assignment.
  -- Definition: UUID, required, references staff_users(id).
  assigned_by   UUID NOT NULL REFERENCES staff_users(id),

  -- When the assignment happened. Together the rows form the reassignment history.
  -- Definition: TIMESTAMPTZ, required, default now().
  assigned_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_lead_assignments_lead ON lead_assignments (lead_id, assigned_at DESC);
CREATE INDEX idx_lead_assignments_to ON lead_assignments (to_staff_id, assigned_at DESC);