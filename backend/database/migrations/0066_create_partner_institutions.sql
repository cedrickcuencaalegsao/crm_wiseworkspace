CREATE TABLE partner_institutions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Partner kind: a school a student can apply to, or a company a worker can join.
  -- Definition: TEXT, required, allowed values: school, company.
  kind       TEXT NOT NULL CHECK (kind IN ('school', 'company')),

  -- Partner name shown to marketing when pitching leads.
  -- Definition: TEXT, required.
  name       TEXT NOT NULL,

  -- Country where the partner is.
  -- Definition: UUID, optional, references countries(id).
  country_id UUID REFERENCES countries(id),

  -- City where the partner is.
  -- Definition: TEXT, optional.
  city       TEXT,

  -- Partner website address.
  -- Definition: TEXT, optional.
  website    TEXT,

  -- Switch to hide the item from pickers and forms without deleting it.
  -- Definition: BOOLEAN, required, default TRUE.
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_partner_institutions_kind_country ON partner_institutions (kind, country_id);
CREATE INDEX idx_partner_institutions_name_trgm ON partner_institutions USING gin (name gin_trgm_ops);

CREATE TRIGGER trg_partner_institutions_archive
  BEFORE DELETE ON partner_institutions
  FOR EACH ROW EXECUTE FUNCTION archive_on_delete();

CREATE TRIGGER trg_partner_institutions_updated
  BEFORE UPDATE ON partner_institutions
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();
