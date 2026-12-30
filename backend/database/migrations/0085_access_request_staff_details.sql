-- Staff access-request approval: the administrator edits the staff details on the
-- request, and approval emails a link to create a password. The staff account is
-- created only when the person sets that password, using the edited details.
-- No staff rows are inserted by this migration.

ALTER TABLE staff_access_requests
  ADD COLUMN IF NOT EXISTS first_name    TEXT CHECK (first_name IS NULL OR char_length(first_name) <= 100),
  ADD COLUMN IF NOT EXISTS middle_name   TEXT CHECK (middle_name IS NULL OR char_length(middle_name) <= 100),
  ADD COLUMN IF NOT EXISTS last_name     TEXT CHECK (last_name IS NULL OR char_length(last_name) <= 100),
  ADD COLUMN IF NOT EXISTS phone         TEXT CHECK (phone IS NULL OR char_length(phone) <= 50),
  ADD COLUMN IF NOT EXISTS role_id       UUID REFERENCES roles(id) ON DELETE SET NULL,
  ADD COLUMN IF NOT EXISTS department_id UUID REFERENCES departments(id) ON DELETE SET NULL,
  ADD COLUMN IF NOT EXISTS branch_id     UUID REFERENCES branches(id) ON DELETE SET NULL,
  -- When the person set their password and the staff account was created.
  ADD COLUMN IF NOT EXISTS account_created_at TIMESTAMPTZ;

-- A setup link can belong to an approved access request that has no staff account yet.
ALTER TABLE staff_password_setup_links
  ALTER COLUMN staff_id DROP NOT NULL,
  ADD COLUMN IF NOT EXISTS access_request_id UUID REFERENCES staff_access_requests(id) ON DELETE CASCADE;

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'staff_password_setup_links_owner_check'
  ) THEN
    ALTER TABLE staff_password_setup_links
      ADD CONSTRAINT staff_password_setup_links_owner_check
      CHECK (staff_id IS NOT NULL OR access_request_id IS NOT NULL);
  END IF;
END $$;

CREATE INDEX IF NOT EXISTS idx_staff_password_setup_links_request
  ON staff_password_setup_links (access_request_id, created_at DESC);
