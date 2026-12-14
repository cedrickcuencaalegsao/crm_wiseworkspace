CREATE TABLE calendar_events (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member whose calendar holds the event.
  -- Definition: UUID, required, references staff_users(id).
  owner_id     UUID NOT NULL REFERENCES staff_users(id),

  -- Type of entry: meeting, reminder, deadline or follow_up.
  -- Definition: TEXT, required, allowed values: meeting, reminder, deadline, follow_up.
  kind         TEXT NOT NULL CHECK (kind IN ('meeting','reminder','deadline','follow_up')),

  -- Event title.
  -- Definition: TEXT, required.
  title        TEXT NOT NULL,

  -- Event start.
  -- Definition: TIMESTAMPTZ, required.
  starts_at    TIMESTAMPTZ NOT NULL,

  -- Event end. Empty for reminders.
  -- Definition: TIMESTAMPTZ, optional.
  ends_at      TIMESTAMPTZ,

  -- IANA time zone name (for example Asia/Manila) used to show times in the person's local time.
  -- Definition: TEXT, required, default 'Asia/Manila'.
  timezone     TEXT NOT NULL DEFAULT 'Asia/Manila',

  -- Repeat rule in iCalendar format for recurring events.
  -- Definition: TEXT, optional.
  rrule        TEXT,                                -- recurring events

  -- Kind of record the event is about (lead, client, proposal, contract, invoice, document).
  -- Definition: TEXT, optional.
  related_type TEXT,                                -- lead, client, proposal, contract, invoice, document

  -- ID of that record.
  -- Definition: UUID, optional.
  related_id   UUID,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_calendar_owner_time ON calendar_events (owner_id, starts_at);
CREATE INDEX idx_calendar_related ON calendar_events (related_type, related_id);