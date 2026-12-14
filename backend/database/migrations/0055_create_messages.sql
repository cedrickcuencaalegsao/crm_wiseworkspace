CREATE TABLE messages (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Conversation the message belongs to.
  -- Definition: UUID, required, references conversations(id), deleted together with the parent row.
  conversation_id     UUID NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,

  -- inbound (from the person) or outbound (from staff).
  -- Definition: TEXT, required, allowed values: inbound, outbound.
  direction           TEXT NOT NULL CHECK (direction IN ('inbound','outbound')),

  -- Message text. Never written to logs.
  -- Definition: TEXT, optional.
  body                TEXT,

  -- Template used to send the message, if any.
  -- Definition: UUID, optional, references message_templates(id).
  template_id         UUID REFERENCES message_templates(id),

  -- List of attached files as JSON.
  -- Definition: JSONB, required, default '[]'::jsonb.
  attachments         JSONB NOT NULL DEFAULT '[]'::jsonb,

  -- Delivery state: queued, sent, delivered, read, failed or received.
  -- Definition: TEXT, required, default 'queued', allowed values: queued, sent, delivered, read, failed, received.
  status              TEXT NOT NULL DEFAULT 'queued'
                      CHECK (status IN ('queued','sent','delivered','read','failed','received')),

  -- Message ID at the provider. Prevents duplicate processing of the same webhook.
  -- Definition: TEXT, optional.
  external_message_id TEXT,

  -- Staff member who sent an outbound message.
  -- Definition: UUID, optional, references staff_users(id).
  sent_by             UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (conversation_id, external_message_id)    -- idempotent inbound webhooks
);
CREATE INDEX idx_messages_conversation ON messages (conversation_id, created_at DESC, id DESC);
CREATE INDEX idx_messages_queue ON messages (created_at) WHERE status = 'queued';