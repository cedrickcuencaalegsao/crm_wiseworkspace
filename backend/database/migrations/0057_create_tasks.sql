CREATE TABLE tasks (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Short task name.
  -- Definition: TEXT, required.
  title        TEXT NOT NULL,

  -- Free-text explanation shown to staff.
  -- Definition: TEXT, optional.
  description  TEXT,

  -- Staff member who must do the task.
  -- Definition: UUID, optional, references staff_users(id).
  assignee_id  UUID REFERENCES staff_users(id),

  -- Kind of record the task is about (lead, client, proposal).
  -- Definition: TEXT, optional.
  related_type TEXT,

  -- ID of that record.
  -- Definition: UUID, optional.
  related_id   UUID,

  -- Task state: open, in_progress, done or cancelled.
  -- Definition: TEXT, required, default 'open', allowed values: open, in_progress, done, cancelled.
  status       TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','in_progress','done','cancelled')),

  -- Urgency: low, normal, high or urgent.
  -- Definition: TEXT, required, default 'normal', allowed values: low, normal, high, urgent.
  priority     TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low','normal','high','urgent')),

  -- Deadline for the task.
  -- Definition: TIMESTAMPTZ, optional.
  due_at       TIMESTAMPTZ,

  -- When the task was finished.
  -- Definition: TIMESTAMPTZ, optional.
  completed_at TIMESTAMPTZ,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by   UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_tasks_assignee ON tasks (assignee_id, status, due_at);
CREATE INDEX idx_tasks_related ON tasks (related_type, related_id);