CREATE TABLE channel_consents (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Whether the person is a lead or a client.
  -- Definition: TEXT, required, allowed values: lead, client.
  subject_type TEXT NOT NULL CHECK (subject_type IN ('lead','client')),

  -- ID of the lead or client.
  -- Definition: UUID, required.
  subject_id   UUID NOT NULL,

  -- Messaging channel the consent applies to.
  -- Definition: TEXT, required, allowed values: whatsapp, messenger, instagram, email, sms, other.
  channel      TEXT NOT NULL CHECK (channel IN ('whatsapp','messenger','instagram','email','sms','other')),

  -- opted_in (may be contacted) or opted_out (must not be contacted).
  -- Definition: TEXT, required, allowed values: opted_in, opted_out.
  status       TEXT NOT NULL CHECK (status IN ('opted_in','opted_out')),

  -- How consent was given or withdrawn (form, reply STOP, staff entry).
  -- Definition: TEXT, optional.
  source       TEXT,

  -- When the consent decision was recorded.
  -- Definition: TIMESTAMPTZ, required, default now().
  recorded_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (subject_type, subject_id, channel)
);