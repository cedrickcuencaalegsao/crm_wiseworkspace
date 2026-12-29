-- Client Portal features (C.1 - C.13):
--   * Document review workflow & re-upload linkage on client_documents
--   * Live school/program applications (C.4) & visa files (C.5)
--   * Proposal revision request flag on proposal_comments (C.10)
--   * E-signature signer name & signature display on contract_signatures (C.12)
--   * Portal channel support on conversations (C.9)
--   * Regional currency / date / phone preferences on portal_users (C.13)

-- 1. C.3: Document review status, rejection reason, and re-upload history
ALTER TABLE client_documents
  ADD COLUMN IF NOT EXISTS review_status TEXT NOT NULL DEFAULT 'pending'
    CHECK (review_status IN ('pending', 'approved', 'rejected')),
  ADD COLUMN IF NOT EXISTS rejection_reason TEXT,
  ADD COLUMN IF NOT EXISTS reviewed_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS reviewed_by UUID REFERENCES staff_users(id),
  ADD COLUMN IF NOT EXISTS replaces_document_id UUID REFERENCES client_documents(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_client_documents_review_status
  ON client_documents (client_id, review_status, created_at DESC);

-- 2. C.4: Live study / program applications
CREATE TABLE IF NOT EXISTS client_applications (
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  client_id           UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
  application_no      TEXT NOT NULL UNIQUE,
  school_id           UUID REFERENCES schools(id),
  program_id          UUID REFERENCES programs(id),
  school_name         TEXT NOT NULL,
  program_name        TEXT NOT NULL,
  destination_country TEXT,
  intake_term         TEXT,
  status              TEXT NOT NULL DEFAULT 'draft'
                      CHECK (status IN ('draft', 'submitted', 'under_review', 'offer', 'enrolled', 'declined')),
  submitted_at        TIMESTAMPTZ,
  offer_received_at   TIMESTAMPTZ,
  enrolled_at         TIMESTAMPTZ,
  notes               TEXT,
  milestones          JSONB NOT NULL DEFAULT '[]'::jsonb,
  assigned_officer_id UUID REFERENCES staff_users(id),
  created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_client_applications_client
  ON client_applications (client_id, updated_at DESC, id DESC);

-- 3. C.5: Live visa progress tracking
CREATE TABLE IF NOT EXISTS client_visa_files (
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  client_id           UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
  application_id      UUID REFERENCES client_applications(id) ON DELETE SET NULL,
  visa_no             TEXT NOT NULL UNIQUE,
  visa_type           TEXT NOT NULL,
  destination_country TEXT NOT NULL,
  embassy_or_center   TEXT,
  status              TEXT NOT NULL DEFAULT 'preparing'
                      CHECK (status IN ('preparing', 'lodged', 'biometrics', 'under_assessment', 'approved', 'refused')),
  lodged_at           TIMESTAMPTZ,
  biometrics_at       TIMESTAMPTZ,
  decision_at         TIMESTAMPTZ,
  visa_expires_on     DATE,
  notes               TEXT,
  milestones          JSONB NOT NULL DEFAULT '[]'::jsonb,
  assigned_officer_id UUID REFERENCES staff_users(id),
  created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_client_visa_files_client
  ON client_visa_files (client_id, updated_at DESC, id DESC);

-- 4. C.10: Proposal revision requests on proposal_comments
ALTER TABLE proposal_comments
  ADD COLUMN IF NOT EXISTS is_revision_request BOOLEAN NOT NULL DEFAULT FALSE;

-- 5. C.12: E-signature signer name & signature display on contract_signatures
ALTER TABLE contract_signatures
  ADD COLUMN IF NOT EXISTS signer_name TEXT,
  ADD COLUMN IF NOT EXISTS signature_data TEXT;

-- 6. C.9: Allow 'portal' as a conversation channel for direct client-consultant chat
ALTER TABLE conversations DROP CONSTRAINT IF EXISTS conversations_channel_check;
ALTER TABLE conversations
  ADD CONSTRAINT conversations_channel_check
  CHECK (channel IN ('whatsapp', 'messenger', 'instagram', 'email', 'sms', 'portal', 'other'));

-- 7. C.13: Client portal display preferences (currency, date format, phone region)
ALTER TABLE portal_users
  ADD COLUMN IF NOT EXISTS preferred_currency CHAR(3)
    CHECK (preferred_currency IS NULL OR preferred_currency ~ '^[A-Z]{3}$'),
  ADD COLUMN IF NOT EXISTS date_format TEXT NOT NULL DEFAULT 'locale'
    CHECK (date_format IN ('locale', 'iso', 'dmy', 'mdy')),
  ADD COLUMN IF NOT EXISTS phone_region TEXT NOT NULL DEFAULT 'PH';

-- Keep updated_at current on new tables if set_updated_at() exists
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM pg_proc WHERE proname = 'set_updated_at') THEN
    IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'trg_client_applications_updated_at') THEN
      CREATE TRIGGER trg_client_applications_updated_at
        BEFORE UPDATE ON client_applications
        FOR EACH ROW EXECUTE FUNCTION set_updated_at();
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'trg_client_visa_files_updated_at') THEN
      CREATE TRIGGER trg_client_visa_files_updated_at
        BEFORE UPDATE ON client_visa_files
        FOR EACH ROW EXECUTE FUNCTION set_updated_at();
    END IF;
  END IF;
END $$;
