CREATE TABLE client_applicants (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                     UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio the applicant belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id              UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Role in the case: principal applicant, spouse, child, parent or other. Only one principal per folio.
  -- Definition: TEXT, required, default 'principal', allowed values: principal, spouse, child, parent, other.
  relationship           TEXT NOT NULL DEFAULT 'principal'
                         CHECK (relationship IN ('principal','spouse','child','parent','other')),

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name              TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name              TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name              TEXT NOT NULL,

  -- Date of birth.
  -- Definition: DATE, optional.
  date_of_birth          DATE,

  -- Country of citizenship.
  -- Definition: UUID, optional, references countries(id).
  nationality_country_id UUID REFERENCES countries(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at             TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_applicants_client ON client_applicants (client_id);
CREATE UNIQUE INDEX uq_client_principal ON client_applicants (client_id) WHERE relationship = 'principal';