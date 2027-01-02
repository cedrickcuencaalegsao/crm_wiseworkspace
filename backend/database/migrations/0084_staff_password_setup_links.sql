-- Staff access-request approval: one-time links to set a new password.
-- When an administrator approves an access request (or uses "Resend email"),
-- the person is emailed a link to /auth/staff/reset-password?token=... instead of a code.
-- Only a hash of the link token is stored. Each link expires 5 minutes after it is created
-- and works only once.
-- The forgot-password codes in staff_password_otps are not changed.

CREATE TABLE IF NOT EXISTS staff_password_setup_links (
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  staff_id    UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- SHA-256 of the random token in the link, as hex. The plain token is only sent by email.
  token_hash  TEXT NOT NULL UNIQUE,

  -- When the link was used to set a new password, or replaced by a newer link.
  consumed_at TIMESTAMPTZ,

  -- Always 5 minutes after creation.
  expires_at  TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '5 minutes'),
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  CONSTRAINT staff_password_setup_links_expiry_check CHECK (expires_at <= created_at + interval '5 minutes')
);
CREATE INDEX IF NOT EXISTS idx_staff_password_setup_links_staff
  ON staff_password_setup_links (staff_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_staff_password_setup_links_expires
  ON staff_password_setup_links (expires_at);
