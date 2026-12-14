CREATE TABLE clients (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id               UUID NOT NULL REFERENCES branches(id),

  -- Human-friendly unique client number (folio number).
  -- Definition: TEXT, required, unique.
  client_no               TEXT NOT NULL UNIQUE,

  -- Lead this client was converted from. Empty if created directly.
  -- Definition: UUID, optional, unique, references leads(id).
  lead_id                 UUID UNIQUE REFERENCES leads(id),

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name               TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name               TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name               TEXT NOT NULL,

  -- Client's email address.
  -- Definition: CITEXT, optional.
  email                   CITEXT,

  -- Contact phone number, ideally in international format.
  -- Definition: TEXT, optional.
  phone                   TEXT,

  -- Date of birth.
  -- Definition: DATE, optional.
  date_of_birth           DATE,

  -- Country of citizenship.
  -- Definition: UUID, optional, references countries(id).
  nationality_country_id  UUID REFERENCES countries(id),

  -- Country where the person currently lives.
  -- Definition: UUID, optional, references countries(id).
  residence_country_id    UUID REFERENCES countries(id),

  -- Country the client plans to move to.
  -- Definition: UUID, optional, references countries(id).
  destination_country_id  UUID REFERENCES countries(id),

  -- Language to use when communicating with this person (portal text, templates).
  -- Definition: TEXT, optional.
  preferred_language      TEXT,

  -- IANA time zone name (for example Asia/Manila) used to show times in the person's local time.
  -- Definition: TEXT, optional.
  timezone                TEXT,

  -- Current stage in the client process.
  -- Definition: UUID, optional, references stages(id).
  stage_id                UUID REFERENCES stages(id),

  -- Overall case state: active, on_hold, completed or closed.
  -- Definition: TEXT, required, default 'active', allowed values: active, on_hold, completed, closed.
  status                  TEXT NOT NULL DEFAULT 'active'
                          CHECK (status IN ('active','on_hold','completed','closed')),

  -- Case officer in charge of the client.
  -- Definition: UUID, optional, references staff_users(id).
  case_officer_id         UUID REFERENCES staff_users(id),

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by              UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_clients_branch_page ON clients (branch_id, created_at DESC, id DESC);
CREATE INDEX idx_clients_case_officer ON clients (case_officer_id, status);
CREATE INDEX idx_clients_stage ON clients (stage_id);
CREATE INDEX idx_clients_destination ON clients (destination_country_id);
CREATE INDEX idx_clients_email ON clients (email);
CREATE INDEX idx_clients_name_trgm ON clients USING gin ((first_name || ' ' || last_name) gin_trgm_ops);
CREATE INDEX idx_clients_last_first ON clients (last_name, first_name);

ALTER TABLE leads
  ADD CONSTRAINT fk_leads_converted_client
  FOREIGN KEY (converted_client_id) REFERENCES clients(id);
CREATE INDEX idx_leads_converted_client ON leads (converted_client_id);