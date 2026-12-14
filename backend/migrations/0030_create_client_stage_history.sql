CREATE TABLE client_stage_history (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id  UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Stage the client moved into.
  -- Definition: UUID, required, references stages(id).
  stage_id   UUID NOT NULL REFERENCES stages(id),

  -- Staff member who moved the client.
  -- Definition: UUID, optional, references staff_users(id).
  changed_by UUID REFERENCES staff_users(id),

  -- Optional explanation of the move.
  -- Definition: TEXT, optional.
  notes      TEXT,

  -- When the stage changed. Rows form the client's progress timeline.
  -- Definition: TIMESTAMPTZ, required, default now().
  changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_stage_history_client ON client_stage_history (client_id, changed_at DESC);
CREATE INDEX idx_client_stage_history_stage ON client_stage_history (stage_id);