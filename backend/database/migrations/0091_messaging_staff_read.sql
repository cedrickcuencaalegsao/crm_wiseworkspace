-- Messaging: remember when staff last read a portal conversation, so the
-- staff Messages icon can show how many client messages are still unread.
ALTER TABLE conversations
  ADD COLUMN IF NOT EXISTS staff_read_at TIMESTAMPTZ;

-- Messages sent before this feature are treated as already read, so the
-- Messages count starts at zero and only counts new client messages.
UPDATE conversations SET staff_read_at = now() WHERE staff_read_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_messages_inbound_unread
  ON messages (conversation_id, created_at)
  WHERE direction = 'inbound';
