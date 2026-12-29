CREATE TABLE portal_invites (
  -- Unique ID of the invite token row, generated automatically.
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Portal user this setup link activates.
  portal_user_id UUID NOT NULL REFERENCES portal_users(id) ON DELETE CASCADE,

  -- SHA-256 hex digest of the opaque setup token sent by email. Never store the raw token.
  token_hash     TEXT NOT NULL UNIQUE,

  -- When this setup link stops working.
  expires_at     TIMESTAMPTZ NOT NULL,

  -- Set when the token is consumed or superseded by a newer invite.
  used_at        TIMESTAMPTZ,

  -- When the invite was created (UTC).
  created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_portal_invites_user
  ON portal_invites (portal_user_id)
  WHERE used_at IS NULL;

CREATE INDEX idx_portal_invites_expiry
  ON portal_invites (expires_at);
