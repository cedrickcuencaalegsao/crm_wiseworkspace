-- A case officer's saved schedule repeats every day from the day it was saved,
-- with no end date, until the officer saves a change on a later day.
-- Each officer has their own versions; saving one officer never touches another.

-- One row per officer per day a schedule starts to apply.
-- A version with no slot rows means the officer closed every slot from that day.
CREATE TABLE IF NOT EXISTS case_officer_schedule_versions (
  staff_id       UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,
  effective_from DATE NOT NULL,
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (staff_id, effective_from)
);

-- The start times opened by one schedule version.
CREATE TABLE IF NOT EXISTS case_officer_schedule_template_slots (
  staff_id       UUID NOT NULL,
  effective_from DATE NOT NULL,
  starts_at      TIME NOT NULL,
  PRIMARY KEY (staff_id, effective_from, starts_at),
  FOREIGN KEY (staff_id, effective_from)
    REFERENCES case_officer_schedule_versions (staff_id, effective_from)
    ON DELETE CASCADE
);

-- Every start time an officer has ever opened. A slot that already holds a lead
-- stays visible on that day even after the officer removes it from the schedule.
CREATE TABLE IF NOT EXISTS case_officer_schedule_opened_starts (
  staff_id  UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,
  starts_at TIME NOT NULL,
  PRIMARY KEY (staff_id, starts_at)
);

-- Schedules saved per day before this change become repeating versions.
INSERT INTO case_officer_schedule_versions (staff_id, effective_from)
SELECT DISTINCT staff_id, slot_on
FROM case_officer_schedule_slots
ON CONFLICT DO NOTHING;

INSERT INTO case_officer_schedule_template_slots (staff_id, effective_from, starts_at)
SELECT staff_id, slot_on, starts_at
FROM case_officer_schedule_slots
ON CONFLICT DO NOTHING;

INSERT INTO case_officer_schedule_opened_starts (staff_id, starts_at)
SELECT DISTINCT staff_id, starts_at
FROM case_officer_schedule_slots
ON CONFLICT DO NOTHING;

-- Slots each officer has open on each day in a range.
-- A day saved on its own (before repeating schedules) keeps its saved rows.
-- Any other day uses the officer's latest schedule version that starts on or
-- before that day. A start time that holds a lead that day stays open.
CREATE OR REPLACE FUNCTION case_officer_effective_slots(p_from DATE, p_to DATE)
RETURNS TABLE (staff_id UUID, slot_on DATE, starts_at TIME)
LANGUAGE sql
STABLE
AS $$
  WITH days AS (
    SELECT d::date AS slot_on
    FROM generate_series(p_from::timestamp, p_to::timestamp, INTERVAL '1 day') AS d
  ),
  officers AS (
    SELECT s.staff_id FROM case_officer_schedule_slots s
    UNION
    SELECT v.staff_id FROM case_officer_schedule_versions v
  ),
  base AS (
    SELECT s.staff_id, s.slot_on, s.starts_at
    FROM case_officer_schedule_slots s
    WHERE s.slot_on BETWEEN p_from AND p_to
    UNION
    SELECT o.staff_id, days.slot_on, t.starts_at
    FROM officers o
    CROSS JOIN days
    JOIN LATERAL (
      SELECT v.effective_from
      FROM case_officer_schedule_versions v
      WHERE v.staff_id = o.staff_id
        AND v.effective_from <= days.slot_on
      ORDER BY v.effective_from DESC
      LIMIT 1
    ) v ON TRUE
    JOIN case_officer_schedule_template_slots t
      ON t.staff_id = o.staff_id
     AND t.effective_from = v.effective_from
    WHERE NOT EXISTS (
      SELECT 1
      FROM case_officer_schedule_slots s
      WHERE s.staff_id = o.staff_id
        AND s.slot_on = days.slot_on
    )
  ),
  booked AS (
    SELECT DISTINCT e.owner_id AS staff_id,
           (e.starts_at AT TIME ZONE 'Asia/Manila')::date AS slot_on,
           c.starts_at
    FROM calendar_events e
    JOIN case_officer_schedule_opened_starts c
      ON c.staff_id = e.owner_id
    WHERE e.related_type = 'lead'
      AND (e.starts_at AT TIME ZONE 'Asia/Manila')::date BETWEEN p_from AND p_to
      AND (e.starts_at AT TIME ZONE 'Asia/Manila')::time < c.starts_at + INTERVAL '1 hour'
      AND c.starts_at < (COALESCE(e.ends_at, e.starts_at + INTERVAL '1 hour') AT TIME ZONE 'Asia/Manila')::time
      AND EXISTS (
        SELECT 1
        FROM case_officer_schedule_versions v
        WHERE v.staff_id = e.owner_id
          AND v.effective_from <= (e.starts_at AT TIME ZONE 'Asia/Manila')::date
      )
  )
  SELECT b.staff_id, b.slot_on, b.starts_at FROM base b
  UNION
  SELECT k.staff_id, k.slot_on, k.starts_at FROM booked k
$$;
