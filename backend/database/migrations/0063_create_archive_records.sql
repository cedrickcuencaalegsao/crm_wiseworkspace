CREATE TABLE archive_records (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Table the deleted row came from.
  -- Definition: TEXT, required.
  source_table TEXT NOT NULL,

  -- ID the row had in its source table.
  -- Definition: UUID, required.
  source_id    UUID NOT NULL,

  -- Complete copy of the deleted row as JSON, ready to restore.
  -- Definition: JSONB, required.
  payload      JSONB NOT NULL,

  -- Staff member who deleted the row, taken from the app.current_user_id setting.
  -- Definition: UUID, optional.
  deleted_by   UUID,                                -- from the app.current_user_id session setting

  -- When the row was deleted.
  -- Definition: TIMESTAMPTZ, required, default now().
  deleted_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_archive_source ON archive_records (source_table, source_id);
CREATE INDEX idx_archive_deleted_at ON archive_records (deleted_at DESC);

CREATE OR REPLACE FUNCTION archive_on_delete() RETURNS trigger AS $$
BEGIN
  INSERT INTO archive_records (source_table, source_id, payload, deleted_by)
  VALUES (TG_TABLE_NAME, OLD.id, to_jsonb(OLD),
          NULLIF(current_setting('app.current_user_id', true), '')::uuid);
  RETURN OLD;
END;
$$ LANGUAGE plpgsql;