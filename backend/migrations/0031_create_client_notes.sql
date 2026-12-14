CREATE TABLE client_notes (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id     UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Department the author wrote the note for or from.
  -- Definition: UUID, optional, references departments(id).
  department_id UUID REFERENCES departments(id),

  -- Staff member who wrote the note.
  -- Definition: UUID, required, references staff_users(id).
  author_id     UUID NOT NULL REFERENCES staff_users(id),

  -- Note text.
  -- Definition: TEXT, required.
  body          TEXT NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_notes_client ON client_notes (client_id, created_at DESC, id DESC);