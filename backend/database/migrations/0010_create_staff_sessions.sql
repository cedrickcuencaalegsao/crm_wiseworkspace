CREATE TABLE staff_sessions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member who owns the session.
  -- Definition: UUID, required, references staff_users(id), deleted together with the parent row.
  staff_id             UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- Hash of the refresh token. Only the hash is stored, never the token itself.
  -- Definition: TEXT, required, unique.
  refresh_token_hash   TEXT NOT NULL UNIQUE,

  -- Department the staff member is currently working in (the department switcher).
  -- Definition: UUID, optional, references departments(id).
  active_department_id UUID REFERENCES departments(id),

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address           INET,

  -- Browser or device identifier sent with the request.
  -- Definition: TEXT, optional.
  user_agent           TEXT,

  -- When the session can no longer be refreshed.
  -- Definition: TIMESTAMPTZ, required.
  expires_at           TIMESTAMPTZ NOT NULL,

  -- When the row was cancelled early. Empty means still valid.
  -- Definition: TIMESTAMPTZ, optional.
  revoked_at           TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_staff_sessions_staff ON staff_sessions (staff_id) WHERE revoked_at IS NULL;
CREATE INDEX idx_staff_sessions_expiry ON staff_sessions (expires_at);