CREATE TABLE staff_mfa_factors (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Staff member who owns the factor.
  -- Definition: UUID, required, references staff_users(id), deleted together with the parent row.
  staff_id         UUID NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,

  -- Type of second factor: authenticator app (totp), security key (webauthn) or recovery code.
  -- Definition: TEXT, required, allowed values: totp, webauthn, recovery_code.
  kind             TEXT NOT NULL CHECK (kind IN ('totp','webauthn','recovery_code')),

  -- Encrypted secret, key or recovery code hash for the factor.
  -- Definition: BYTEA, required.
  secret_encrypted BYTEA NOT NULL,

  -- When the factor was confirmed. Empty means set up but not yet active.
  -- Definition: TIMESTAMPTZ, optional.
  verified_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_staff_mfa_staff ON staff_mfa_factors (staff_id);