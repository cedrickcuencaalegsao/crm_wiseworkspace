CREATE TABLE audit_logs (
  -- Unique ID of the row, generated automatically.
  -- Definition: BIGINT, auto-increment, required, primary key.
  id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

  -- Who did it: staff, portal (client) or system.
  -- Definition: TEXT, required, allowed values: staff, portal, system.
  actor_type  TEXT NOT NULL CHECK (actor_type IN ('staff','portal','system')),

  -- ID of the staff member or portal user. Empty for system actions.
  -- Definition: UUID, optional.
  actor_id    UUID,

  -- What was done: view, create, update, download, export, login and so on.
  -- Definition: TEXT, required.
  action      TEXT NOT NULL,            -- view, create, update, download, export, login, ...

  -- Kind of record that was touched (client, document, payment).
  -- Definition: TEXT, required.
  entity_type TEXT NOT NULL,

  -- ID of the record that was touched.
  -- Definition: UUID, optional.
  entity_id   UUID,

  -- Branch of the record, for per-branch audit review.
  -- Definition: UUID, optional, references branches(id).
  branch_id   UUID REFERENCES branches(id),

  -- IP address the request came from, kept for security review.
  -- Definition: INET, optional.
  ip_address  INET,

  -- Extra details as JSON. Never contains document contents or message bodies.
  -- Definition: JSONB, required, default '{}'::jsonb.
  meta        JSONB NOT NULL DEFAULT '{}'::jsonb,   -- never document contents or message bodies

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_audit_entity ON audit_logs (entity_type, entity_id, created_at DESC);
CREATE INDEX idx_audit_actor ON audit_logs (actor_type, actor_id, created_at DESC);
CREATE INDEX idx_audit_created_brin ON audit_logs USING brin (created_at);