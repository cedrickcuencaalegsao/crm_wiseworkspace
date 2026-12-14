CREATE TABLE stages (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Whether the stage is used in the lead pipeline or the client process.
  -- Definition: TEXT, required, allowed values: lead, client.
  scope         TEXT NOT NULL CHECK (scope IN ('lead','client')),

  -- Stable machine-readable stage key, unique within its scope.
  -- Definition: CITEXT, required.
  code          CITEXT NOT NULL,

  -- Display name of the stage.
  -- Definition: TEXT, required.
  name          TEXT NOT NULL,

  -- Position of the stage in the pipeline or Kanban board.
  -- Definition: INT, required, default 0.
  sort_order    INT NOT NULL DEFAULT 0,

  -- Department that owns work in this stage. Optional.
  -- Definition: UUID, optional, references departments(id).
  department_id UUID REFERENCES departments(id),

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active     BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (scope, code)
);
CREATE INDEX idx_stages_scope_order ON stages (scope, sort_order);