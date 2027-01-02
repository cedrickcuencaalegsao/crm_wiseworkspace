-- Schedule slots a case officer opens for a day. Automatic lead distribution
-- places a new lead only in a slot the officer opened and that is still free.
CREATE TABLE IF NOT EXISTS case_officer_schedule_slots (
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  staff_id   UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,
  slot_on    DATE NOT NULL,
  starts_at  TIME NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (staff_id, slot_on, starts_at)
);
CREATE INDEX IF NOT EXISTS idx_case_officer_slots_day
  ON case_officer_schedule_slots (slot_on, staff_id);

-- Deadline of a lead: 3 days after it was assigned (or created, when it has
-- no assignment). A lead still open after its deadline is flagged.
ALTER TABLE leads ADD COLUMN IF NOT EXISTS deadline_at TIMESTAMPTZ;

UPDATE leads l
SET deadline_at = COALESCE(
      (SELECT la.assigned_at
       FROM lead_assignments la
       WHERE la.lead_id = l.id
       ORDER BY la.assigned_at DESC, la.id DESC
       LIMIT 1),
      l.created_at
    ) + INTERVAL '3 days'
WHERE l.deadline_at IS NULL;

ALTER TABLE leads ALTER COLUMN deadline_at SET DEFAULT (now() + INTERVAL '3 days');

-- Every new assignment, from any path, restarts the 3-day deadline.
CREATE OR REPLACE FUNCTION leads_restart_deadline_on_assignment()
RETURNS trigger AS $$
BEGIN
  UPDATE leads
  SET deadline_at = NEW.assigned_at + INTERVAL '3 days'
  WHERE id = NEW.lead_id;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_lead_assignment_deadline ON lead_assignments;
CREATE TRIGGER trg_lead_assignment_deadline
AFTER INSERT ON lead_assignments
FOR EACH ROW
EXECUTE PROCEDURE leads_restart_deadline_on_assignment();

CREATE INDEX IF NOT EXISTS idx_leads_deadline ON leads (deadline_at)
  WHERE status NOT IN ('converted', 'lost');
