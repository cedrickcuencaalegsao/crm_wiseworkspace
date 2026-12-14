CREATE TABLE conversations (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id       UUID NOT NULL REFERENCES branches(id),

  -- Whether the conversation is with a lead or a client.
  -- Definition: TEXT, required, allowed values: lead, client.
  subject_type    TEXT NOT NULL CHECK (subject_type IN ('lead','client')),

  -- ID of the lead or client.
  -- Definition: UUID, required.
  subject_id      UUID NOT NULL,

  -- Messaging channel: whatsapp, messenger, instagram, email, sms or other.
  -- Definition: TEXT, required, allowed values: whatsapp, messenger, instagram, email, sms, other.
  channel         TEXT NOT NULL CHECK (channel IN ('whatsapp','messenger','instagram','email','sms','other')),

  -- Conversation or contact ID at the channel provider. Used to match incoming messages.
  -- Definition: TEXT, optional.
  external_id     TEXT,

  -- Officer handling the conversation in the unified inbox.
  -- Definition: UUID, optional, references staff_users(id).
  assigned_to     UUID REFERENCES staff_users(id),

  -- open or closed.
  -- Definition: TEXT, required, default 'open', allowed values: open, closed.
  status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed')),

  -- Time of the newest message. Used to sort the inbox.
  -- Definition: TIMESTAMPTZ, optional.
  last_message_at TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (channel, external_id)
);
CREATE INDEX idx_conversations_inbox ON conversations (assigned_to, status, last_message_at DESC);
CREATE INDEX idx_conversations_subject ON conversations (subject_type, subject_id);
CREATE INDEX idx_conversations_branch ON conversations (branch_id, last_message_at DESC, id DESC);