CREATE TABLE roles (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Stable machine-readable role key (admin, sales_manager, case_officer, accounting).
  -- Definition: CITEXT, required, unique.
  code        CITEXT NOT NULL UNIQUE,   -- admin, sales_manager, case_officer, accounting, ...

  -- Display name of the role.
  -- Definition: TEXT, required.
  name        TEXT NOT NULL,

  -- What the role is for and what it can do.
  -- Definition: TEXT, optional.
  description TEXT,

  -- Marks built-in roles so they cannot be edited or removed from the admin screen.
  -- Definition: BOOLEAN, required, default FALSE.
  is_system   BOOLEAN NOT NULL DEFAULT FALSE,  -- protects built-in roles

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);