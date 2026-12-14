CREATE TABLE notifications (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Whether the notification goes to staff or a portal user.
  -- Definition: TEXT, required, allowed values: staff, portal.
  recipient_type TEXT NOT NULL CHECK (recipient_type IN ('staff','portal')),

  -- ID of the staff member or portal user.
  -- Definition: UUID, required.
  recipient_id   UUID NOT NULL,

  -- Notification category used for icons and filtering.
  -- Definition: TEXT, required.
  kind           TEXT NOT NULL,

  -- Short headline.
  -- Definition: TEXT, required.
  title          TEXT NOT NULL,

  -- Longer message text.
  -- Definition: TEXT, optional.
  body           TEXT,

  -- Where the notification takes the user when clicked.
  -- Definition: TEXT, optional.
  link           TEXT,

  -- When it was read. Empty means unread.
  -- Definition: TIMESTAMPTZ, optional.
  read_at        TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_notifications_recipient ON notifications (recipient_type, recipient_id, created_at DESC, id DESC);
CREATE INDEX idx_notifications_unread ON notifications (recipient_type, recipient_id) WHERE read_at IS NULL;