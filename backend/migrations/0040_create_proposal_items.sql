CREATE TABLE proposal_items (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal version the line belongs to.
  -- Definition: UUID, required, references proposal_versions(id), deleted together with the parent row.
  version_id       UUID NOT NULL REFERENCES proposal_versions(id) ON DELETE CASCADE,

  -- Type of line: program, service, package, fee, discount or tax.
  -- Definition: TEXT, required, allowed values: program, service, package, fee, discount, tax.
  kind             TEXT NOT NULL CHECK (kind IN ('program','service','package','fee','discount','tax')),

  -- Study program, when the line is a program.
  -- Definition: UUID, optional, references programs(id).
  program_id       UUID REFERENCES programs(id),

  -- Service, when the line is a service.
  -- Definition: UUID, optional, references services(id).
  service_id       UUID REFERENCES services(id),

  -- Package, when the line is a package.
  -- Definition: UUID, optional, references packages(id).
  package_id       UUID REFERENCES packages(id),

  -- Text shown on the line in the proposal.
  -- Definition: TEXT, required.
  description      TEXT NOT NULL,

  -- How many units are being sold.
  -- Definition: INT, required, default 1, must satisfy quantity > 0.
  quantity         INT NOT NULL DEFAULT 1 CHECK (quantity > 0),

  -- Price of one unit in minor units.
  -- Definition: BIGINT, required.
  unit_price_minor BIGINT NOT NULL,

  -- Discount applied to this line in minor units.
  -- Definition: BIGINT, required, default 0.
  discount_minor   BIGINT NOT NULL DEFAULT 0,

  -- Position used to order rows when displayed. Lower numbers come first.
  -- Definition: INT, required, default 0.
  sort_order       INT NOT NULL DEFAULT 0
);
CREATE INDEX idx_proposal_items_version ON proposal_items (version_id, sort_order);
CREATE INDEX idx_proposal_items_program ON proposal_items (program_id) WHERE program_id IS NOT NULL;
CREATE INDEX idx_proposal_items_service ON proposal_items (service_id) WHERE service_id IS NOT NULL;