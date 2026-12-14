CREATE TABLE portal_sessions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Portal user who owns the session.
  -- Definition: UUID, required, references portal_users(id), deleted together with the parent row.
  portal_user_id     UUID NOT NULL REFERENCES portal_users(id) ON DELETE CASCADE,

  -- Hash of the refresh token. Only the hash is stored, never the token itself.
  -- Definition: TEXT, required, unique.
  refresh_token_hash TEXT NOT NULL UNIQUE,

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address         INET,

  -- Browser or device identifier sent with the request.
  -- Definition: TEXT, optional.
  user_agent         TEXT,

  -- When the session can no longer be refreshed.
  -- Definition: TIMESTAMPTZ, required.
  expires_at         TIMESTAMPTZ NOT NULL,

  -- When the row was cancelled early. Empty means still valid.
  -- Definition: TIMESTAMPTZ, optional.
  revoked_at         TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_portal_sessions_user ON portal_sessions (portal_user_id) WHERE revoked_at IS NULL;
CREATE INDEX idx_portal_sessions_expiry ON portal_sessions (expires_at);