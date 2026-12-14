CREATE TABLE permissions (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Permission key checked by the backend on every request, for example lead.read.
  -- Definition: TEXT, required, unique.
  code        TEXT NOT NULL UNIQUE,     -- 'lead.read', 'payment.approve', 'client.document.read'

  -- Feature area the permission belongs to. Used to group permissions in the admin screen.
  -- Definition: TEXT, required.
  module      TEXT NOT NULL,

  -- Plain-language meaning of the permission.
  -- Definition: TEXT, optional.
  description TEXT
);
CREATE INDEX idx_permissions_module ON permissions (module);