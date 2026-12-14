CREATE TABLE client_endorsements (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id          UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Department handing the client over (for example Sales).
  -- Definition: UUID, required, references departments(id).
  from_department_id UUID NOT NULL REFERENCES departments(id),

  -- Department receiving the client (for example Accounting or Documentation).
  -- Definition: UUID, required, references departments(id).
  to_department_id   UUID NOT NULL REFERENCES departments(id),

  -- Staff member who sent the endorsement.
  -- Definition: UUID, required, references staff_users(id).
  endorsed_by        UUID NOT NULL REFERENCES staff_users(id),

  -- Handoff state: pending, accepted or returned.
  -- Definition: TEXT, required, default 'pending', allowed values: pending, accepted, returned.
  status             TEXT NOT NULL DEFAULT 'pending'
                     CHECK (status IN ('pending','accepted','returned')),

  -- Message passed along with the handoff.
  -- Definition: TEXT, optional.
  note               TEXT,

  -- When the client was endorsed.
  -- Definition: TIMESTAMPTZ, required, default now().
  endorsed_at        TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- Staff member who accepted or returned the endorsement.
  -- Definition: UUID, optional, references staff_users(id).
  resolved_by        UUID REFERENCES staff_users(id),

  -- When the endorsement was accepted or returned.
  -- Definition: TIMESTAMPTZ, optional.
  resolved_at        TIMESTAMPTZ
);
CREATE INDEX idx_endorsements_inbox ON client_endorsements (to_department_id, status, endorsed_at DESC);
CREATE INDEX idx_endorsements_client ON client_endorsements (client_id);