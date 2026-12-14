CREATE TABLE staff_users (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Login email. Unique and not case sensitive.
  -- Definition: CITEXT, required, unique.
  email              CITEXT NOT NULL UNIQUE,

  -- Hashed password. The plain password is never stored.
  -- Definition: TEXT, required.
  password_hash      TEXT NOT NULL,

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name          TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name          TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name          TEXT NOT NULL,

  -- Staff contact phone number.
  -- Definition: TEXT, optional.
  phone              TEXT,

  -- Account state: invited (not yet activated), active, or suspended (login blocked).
  -- Definition: TEXT, required, default 'invited', allowed values: invited, active, suspended.
  status             TEXT NOT NULL DEFAULT 'invited'
                     CHECK (status IN ('invited','active','suspended')),

  -- Whether multi-factor authentication is switched on for this account.
  -- Definition: BOOLEAN, required, default FALSE.
  mfa_enabled        BOOLEAN NOT NULL DEFAULT FALSE,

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
CREATE INDEX idx_staff_users_status ON staff_users (status);
CREATE INDEX idx_staff_users_name_trgm ON staff_users USING gin ((first_name || ' ' || last_name) gin_trgm_ops);
CREATE INDEX idx_staff_users_last_first ON staff_users (last_name, first_name);