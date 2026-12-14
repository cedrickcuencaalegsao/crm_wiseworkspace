CREATE TABLE lead_schedules (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead the appointment is with.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id    UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Case officer who holds the appointment. Cannot be double-booked.
  -- Definition: UUID, required, references staff_users(id).
  staff_id   UUID NOT NULL REFERENCES staff_users(id),

  -- Appointment start.
  -- Definition: TIMESTAMPTZ, required.
  starts_at  TIMESTAMPTZ NOT NULL,

  -- Appointment end. Must be after the start.
  -- Definition: TIMESTAMPTZ, required.
  ends_at    TIMESTAMPTZ NOT NULL,

  -- Where the appointment happens (office, online link).
  -- Definition: TEXT, optional.
  location   TEXT,

  -- Appointment state: scheduled, completed, cancelled or no_show.
  -- Definition: TEXT, required, default 'scheduled', allowed values: scheduled, completed, cancelled, no_show.
  status     TEXT NOT NULL DEFAULT 'scheduled'
             CHECK (status IN ('scheduled','completed','cancelled','no_show')),

  -- Extra notes about the appointment.
  -- Definition: TEXT, optional.
  notes      TEXT,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK (ends_at > starts_at),
  -- a case officer cannot be double-booked
  EXCLUDE USING gist (staff_id WITH =, tstzrange(starts_at, ends_at) WITH &&)
    WHERE (status = 'scheduled')
);
CREATE INDEX idx_lead_schedules_lead ON lead_schedules (lead_id);
CREATE INDEX idx_lead_schedules_staff_time ON lead_schedules (staff_id, starts_at);