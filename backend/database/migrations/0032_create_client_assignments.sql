CREATE TABLE client_assignments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id       UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Officer the client is assigned to.
  -- Definition: UUID, required, references staff_users(id).
  staff_id        UUID NOT NULL REFERENCES staff_users(id),

  -- Department of that officer.
  -- Definition: UUID, required, references departments(id).
  department_id   UUID NOT NULL REFERENCES departments(id),

  -- Type of assignment: case_officer, admission or processing. One active assignment per type per client.
  -- Definition: TEXT, required, allowed values: case_officer, admission, processing.
  assignment_role TEXT NOT NULL CHECK (assignment_role IN ('case_officer','admission','processing')),

  -- Staff member who made the assignment.
  -- Definition: UUID, required, references staff_users(id).
  assigned_by     UUID NOT NULL REFERENCES staff_users(id),

  -- When the assignment started.
  -- Definition: TIMESTAMPTZ, required, default now().
  assigned_at     TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the assignment ended. Empty means still active.
  -- Definition: TIMESTAMPTZ, optional.
  unassigned_at   TIMESTAMPTZ
);
CREATE UNIQUE INDEX uq_client_assignments_active
  ON client_assignments (client_id, assignment_role) WHERE unassigned_at IS NULL;
CREATE INDEX idx_client_assignments_staff ON client_assignments (staff_id) WHERE unassigned_at IS NULL;