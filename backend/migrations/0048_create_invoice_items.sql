CREATE TABLE invoice_items (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Invoice the line belongs to.
  -- Definition: UUID, required, references invoices(id), deleted together with the parent row.
  invoice_id       UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,

  -- Text shown on the line.
  -- Definition: TEXT, required.
  description      TEXT NOT NULL,

  -- How many units are billed.
  -- Definition: INT, required, default 1, must satisfy quantity > 0.
  quantity         INT NOT NULL DEFAULT 1 CHECK (quantity > 0),

  -- Price of one unit in minor units.
  -- Definition: BIGINT, required.
  unit_price_minor BIGINT NOT NULL,

  -- Position used to order rows when displayed. Lower numbers come first.
  -- Definition: INT, required, default 0.
  sort_order       INT NOT NULL DEFAULT 0
);
CREATE INDEX idx_invoice_items_invoice ON invoice_items (invoice_id, sort_order);