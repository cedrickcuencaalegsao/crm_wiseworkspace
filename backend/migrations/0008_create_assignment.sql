CREATE TABLE staff_assignments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member receiving the assignment.
  -- Definition: UUID, required, references staff_users(id), deleted together with the parent row.
  staff_id      UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- Department the staff member works in.
  -- Definition: UUID, required, references departments(id).
  department_id UUID NOT NULL REFERENCES departments(id),

  -- Role the staff member holds inside that department.
  -- Definition: UUID, required, references roles(id).
  role_id       UUID NOT NULL REFERENCES roles(id),

  -- Branch where the assignment applies.
  -- Definition: UUID, required, references branches(id).
  branch_id     UUID NOT NULL REFERENCES branches(id),

  -- Marks the default department and role used right after login. Only one per staff member.
  -- Definition: BOOLEAN, required, default FALSE.
  is_primary    BOOLEAN NOT NULL DEFAULT FALSE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (staff_id, department_id, role_id, branch_id)
);
CREATE INDEX idx_staff_assignments_staff ON staff_assignments (staff_id);
CREATE INDEX idx_staff_assignments_dept_role ON staff_assignments (department_id, role_id);
CREATE INDEX idx_staff_assignments_branch ON staff_assignments (branch_id);
CREATE UNIQUE INDEX uq_staff_assignments_primary ON staff_assignments (staff_id) WHERE is_primary;