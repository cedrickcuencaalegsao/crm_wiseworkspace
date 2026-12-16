CREATE TABLE staff_absences (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Officer who is out.
  -- Definition: UUID, required, references staff_users(id).
  staff_id   UUID NOT NULL REFERENCES staff_users(id),

  -- Calendar day the officer is absent, in the branch's local date.
  -- Definition: DATE, required.
  absent_on  DATE NOT NULL,

  -- Staff member who marked the absence.
  -- Definition: UUID, optional, references staff_users(id).
  created_by UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- One absence row per officer per day.
  UNIQUE (staff_id, absent_on)
);
CREATE INDEX idx_staff_absences_day ON staff_absences (absent_on, staff_id);

-- Every assigned lead already on file gets one calendar block so the
-- calendar shows the full book, not only leads created after this change.
-- The block starts when the lead was created. Unassigned leads stay off
-- the calendar until someone owns them.
INSERT INTO calendar_events (
  owner_id, kind, title, starts_at, ends_at, timezone, related_type, related_id
)
SELECT l.assigned_to,
       'follow_up',
       trim(l.first_name || ' ' || l.last_name),
       l.created_at,
       l.created_at + INTERVAL '1 hour',
       'Asia/Manila',
       'lead',
       l.id
FROM leads l
WHERE l.assigned_to IS NOT NULL
  AND NOT EXISTS (
    SELECT 1
    FROM calendar_events e
    WHERE e.related_type = 'lead'
      AND e.related_id = l.id
  );
