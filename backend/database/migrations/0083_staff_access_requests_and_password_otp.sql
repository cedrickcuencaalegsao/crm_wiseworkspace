-- Staff sign-in helpers: access requests and password-reset one-time codes (OTP).
-- Used by /auth/staff/request-access, /auth/staff/forgot-password,
-- /auth/staff/confirm-otp and /auth/staff/reset-password.
-- Staff only: client portal accounts (portal_users) are not touched.
-- No lead or staff rows are inserted.

-- People without an account ask an administrator for one from the staff sign-in page.
CREATE TABLE IF NOT EXISTS staff_access_requests (
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Name typed on the request access form.
  full_name   TEXT NOT NULL CHECK (char_length(full_name) BETWEEN 1 AND 200),

  -- Work email typed on the form. Not case sensitive.
  email       CITEXT NOT NULL,

  -- Optional team or department typed on the form.
  team        TEXT CHECK (team IS NULL OR char_length(team) <= 200),

  -- Optional note for the administrator.
  reason      TEXT CHECK (reason IS NULL OR char_length(reason) <= 2000),

  -- Review state: pending, approved or rejected.
  status      TEXT NOT NULL DEFAULT 'pending'
              CHECK (status IN ('pending','approved','rejected')),

  reviewed_by UUID REFERENCES staff_users(id) ON DELETE SET NULL,
  reviewed_at TIMESTAMPTZ,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Only one open request per email.
CREATE UNIQUE INDEX IF NOT EXISTS uq_staff_access_requests_pending_email
  ON staff_access_requests (email) WHERE status = 'pending';
CREATE INDEX IF NOT EXISTS idx_staff_access_requests_status
  ON staff_access_requests (status, created_at DESC);

-- One-time codes emailed to staff who forgot their password.
-- Only a hash of the 6-digit code is stored. Each code expires 5 minutes after it is created.
CREATE TABLE IF NOT EXISTS staff_password_otps (
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  staff_id    UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- SHA-256 of the staff id and the code. The plain code is only sent by email.
  code_hash   TEXT NOT NULL,

  -- Wrong guesses so far. The code stops working after too many.
  attempts    INT NOT NULL DEFAULT 0 CHECK (attempts >= 0),

  -- When the code was confirmed on the OTP page.
  verified_at TIMESTAMPTZ,

  -- When the code was used to set a new password, or replaced by a newer code.
  consumed_at TIMESTAMPTZ,

  -- Always 5 minutes after creation.
  expires_at  TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '5 minutes'),
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  CONSTRAINT staff_password_otps_expiry_check CHECK (expires_at <= created_at + interval '5 minutes')
);
CREATE INDEX IF NOT EXISTS idx_staff_password_otps_staff
  ON staff_password_otps (staff_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_staff_password_otps_expires
  ON staff_password_otps (expires_at);
