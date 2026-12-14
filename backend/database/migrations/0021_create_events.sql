CREATE TABLE events (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id  UUID NOT NULL REFERENCES branches(id),

  -- Event name.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Where the event takes place.
  -- Definition: TEXT, optional.
  venue      TEXT,

  -- When the event starts.
  -- Definition: TIMESTAMPTZ, required.
  starts_at  TIMESTAMPTZ NOT NULL,

  -- When the event ends.
  -- Definition: TIMESTAMPTZ, optional.
  ends_at    TIMESTAMPTZ,

  -- Maximum number of registrations. Empty means no limit.
  -- Definition: INT, optional, must satisfy capacity > 0.
  capacity   INT CHECK (capacity > 0),

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_events_branch_start ON events (branch_id, starts_at DESC, id DESC);