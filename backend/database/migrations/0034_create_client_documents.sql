CREATE TABLE client_documents (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Client folio this row belongs to.
  -- Definition: UUID, required, references clients(id), deleted together with the parent row.
  client_id         UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,

  -- Family member the document belongs to. Empty means the principal or the whole folio.
  -- Definition: UUID, optional, references client_applicants(id).
  applicant_id      UUID REFERENCES client_applicants(id),

  -- Kind of document (passport, permit, test result).
  -- Definition: UUID, required, references document_types(id).
  document_type_id  UUID NOT NULL REFERENCES document_types(id),

  -- Original name of the uploaded file.
  -- Definition: TEXT, required.
  file_name         TEXT NOT NULL,

  -- Path of the stored file on the company server. The file itself is not kept in the database.
  -- Definition: TEXT, required, unique.
  storage_key       TEXT NOT NULL UNIQUE,         -- path on the company server

  -- File format, for example application/pdf.
  -- Definition: TEXT, optional.
  mime_type         TEXT,

  -- File size in bytes after processing.
  -- Definition: BIGINT, optional, must satisfy size_bytes >= 0.
  size_bytes        BIGINT CHECK (size_bytes >= 0),

  -- SHA-256 fingerprint used to prove the file was not altered or corrupted.
  -- Definition: TEXT, required.
  checksum_sha256   TEXT NOT NULL,

  -- Whether the file was compressed during upload.
  -- Definition: BOOLEAN, required, default FALSE.
  is_compressed     BOOLEAN NOT NULL DEFAULT FALSE,

  -- Whether the stored file is encrypted.
  -- Definition: BOOLEAN, required, default FALSE.
  is_encrypted      BOOLEAN NOT NULL DEFAULT FALSE,

  -- Identifier of the key used to encrypt the file. The key itself is never stored here.
  -- Definition: TEXT, optional.
  encryption_key_id TEXT,

  -- Upload progress: uploading, stored or failed.
  -- Definition: TEXT, required, default 'uploading', allowed values: uploading, stored, failed.
  status            TEXT NOT NULL DEFAULT 'uploading'
                    CHECK (status IN ('uploading','stored','failed')),

  -- Expiry date of the document (passports, permits). Drives reminders.
  -- Definition: DATE, optional.
  expires_on        DATE,

  -- Whether a staff member or a portal user uploaded the file.
  -- Definition: TEXT, required, allowed values: staff, portal.
  uploader_type     TEXT NOT NULL CHECK (uploader_type IN ('staff','portal')),

  -- ID of the uploader in staff_users or portal_users, depending on uploader_type.
  -- Definition: UUID, required.
  uploader_id       UUID NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the row was last changed (UTC). Kept current by the set_updated_at trigger.
  -- Definition: TIMESTAMPTZ, required, default now().
  updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_client_documents_client ON client_documents (client_id, created_at DESC, id DESC);
CREATE INDEX idx_client_documents_type ON client_documents (document_type_id);
CREATE INDEX idx_client_documents_applicant ON client_documents (applicant_id);
CREATE INDEX idx_client_documents_expiry ON client_documents (expires_on) WHERE expires_on IS NOT NULL;
CREATE INDEX idx_client_documents_status ON client_documents (status) WHERE status <> 'stored';