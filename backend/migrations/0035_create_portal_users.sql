CREATE TABLE portal_users (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this login gives access to. One login per client.
  -- Definition: UUID, required, unique, references clients(id), deleted together with the parent row.
  client_id          UUID NOT NULL UNIQUE REFERENCES clients(id) ON DELETE CASCADE,

  -- Portal login email. Unique and not case sensitive.
  -- Definition: CITEXT, required, unique.
  email              CITEXT NOT NULL UNIQUE,

  -- Hashed password. The plain password is never stored.
  -- Definition: TEXT, required.
  password_hash      TEXT NOT NULL,

  -- Language to use when communicating with this person (portal text, templates).
  -- Definition: TEXT, optional.
  preferred_language TEXT,

  -- Account state: invited, active or suspended.
  -- Definition: TEXT, required, default 'invited', allowed values: invited, active, suspended.
  status             TEXT NOT NULL DEFAULT 'invited'
                     CHECK (status IN ('invited','active','suspended')),

  -- Number of failed logins in a row. Used to lock the account after too many attempts.
  -- Definition: INT, required, default 0.
  failed_login_count INT NOT NULL DEFAULT 0,

  -- If set and in the future, logins are refused until this time.
  -- Definition: TIMESTAMPTZ, optional.
  locked_until       TIMESTAMPTZ,

  -- When the user last logged in successfully.
  -- Definition: TIMESTAMPTZ, optional.
  last_login_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_portal_users_status ON portal_users (status);