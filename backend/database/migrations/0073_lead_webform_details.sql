-- Extra details captured on Marketing > Web forms.
ALTER TABLE leads
  -- Home address typed, detected from the browser location, or pinned on the map.
  ADD COLUMN home_address TEXT NOT NULL DEFAULT '',
  -- Map pin of the home address. Both are empty when no pin was chosen.
  ADD COLUMN home_latitude  DOUBLE PRECISION CHECK (home_latitude BETWEEN -90 AND 90),
  ADD COLUMN home_longitude DOUBLE PRECISION CHECK (home_longitude BETWEEN -180 AND 180),
  -- What the person is asking about: student, tourist, owp or other. Empty for leads captured elsewhere.
  ADD COLUMN inquiry_type TEXT NOT NULL DEFAULT ''
    CHECK (inquiry_type IN ('', 'student', 'tourist', 'owp', 'other')),
  -- Free text given when inquiry_type is 'other'.
  ADD COLUMN inquiry_other TEXT NOT NULL DEFAULT '',
  -- Country the person wants to go to.
  ADD COLUMN destination_country_id UUID REFERENCES countries(id);

CREATE INDEX idx_leads_destination ON leads (destination_country_id);