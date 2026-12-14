CREATE TABLE leads (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                    UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Branch that owns this record. Used to restrict access per branch.
  -- Definition: UUID, required, references branches(id).
  branch_id             UUID NOT NULL REFERENCES branches(id),

  -- Human-friendly unique lead number shown to staff.
  -- Definition: TEXT, required, unique.
  lead_no               TEXT NOT NULL UNIQUE,

  -- Person's given name.
  -- Definition: TEXT, required.
  first_name             TEXT NOT NULL,

  -- Person's middle name. Optional because not everyone has one.
  -- Definition: TEXT, optional.
  middle_name             TEXT,

  -- Person's family name.
  -- Definition: TEXT, required.
  last_name             TEXT NOT NULL,

  -- Lead's email address. Indexed for duplicate detection.
  -- Definition: CITEXT, optional.
  email                 CITEXT,

  -- Contact phone number, ideally in international format.
  -- Definition: TEXT, optional.
  phone                 TEXT,

  -- Country of citizenship.
  -- Definition: UUID, optional, references countries(id).
  nationality_country_id UUID REFERENCES countries(id),

  -- Country where the person currently lives.
  -- Definition: UUID, optional, references countries(id).
  residence_country_id  UUID REFERENCES countries(id),

  -- Language to use when communicating with this person (portal text, templates).
  -- Definition: TEXT, optional.
  preferred_language    TEXT,

  -- IANA time zone name (for example Asia/Manila) used to show times in the person's local time.
  -- Definition: TEXT, optional.
  timezone              TEXT,

  -- How the lead found the company (masterlist).
  -- Definition: UUID, optional, references lead_sources(id).
  source_id             UUID REFERENCES lead_sources(id),

  -- Current stage in the lead pipeline.
  -- Definition: UUID, optional, references stages(id).
  stage_id              UUID REFERENCES stages(id),

  -- Overall lead state: new, contacted, qualified, converted (became a client) or lost.
  -- Definition: TEXT, required, default 'new', allowed values: new, contacted, qualified, converted, lost.
  status                TEXT NOT NULL DEFAULT 'new'
                        CHECK (status IN ('new','contacted','qualified','converted','lost')),

  -- Marks the lead as an FSW lead so it appears in the FSW leads list.
  -- Definition: BOOLEAN, required, default FALSE.
  is_fsw                BOOLEAN NOT NULL DEFAULT FALSE,

  -- Score used for the Top-50 list and rankings. Higher is better.
  -- Definition: INT, required, default 0.
  rank_score            INT NOT NULL DEFAULT 0,          -- drives Top-50 and rankings

  -- Staff member currently responsible for the lead.
  -- Definition: UUID, optional, references staff_users(id).
  assigned_to           UUID REFERENCES staff_users(id),

  -- Client folio created when the lead converted. Empty until conversion.
  -- Definition: UUID, optional.
  converted_client_id   UUID,

  -- Staff member who created the row.
  -- Definition: UUID, optional, references staff_users(id).
  created_by            UUID REFERENCES staff_users(id),

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_leads_branch_page ON leads (branch_id, created_at DESC, id DESC);
CREATE INDEX idx_leads_assignee_status ON leads (assigned_to, status, created_at DESC);
CREATE INDEX idx_leads_stage ON leads (stage_id);
CREATE INDEX idx_leads_source ON leads (source_id);
CREATE INDEX idx_leads_top ON leads (rank_score DESC, id) WHERE status NOT IN ('converted','lost');
CREATE INDEX idx_leads_email ON leads (email);                   -- duplicate detection
CREATE INDEX idx_leads_phone ON leads (phone);                   -- duplicate detection
CREATE INDEX idx_leads_name_trgm ON leads USING gin ((first_name || ' ' || last_name) gin_trgm_ops);
CREATE INDEX idx_leads_last_first ON leads (last_name, first_name);