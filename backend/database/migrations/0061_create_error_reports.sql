CREATE TABLE error_reports (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Where the error came from: backend, frontend, worker or provider.
  -- Definition: TEXT, required, allowed values: backend, frontend, worker, provider.
  source           TEXT NOT NULL CHECK (source IN ('backend','frontend','worker','provider')),

  -- warning, error or critical. Decides whether an SMS alert is sent.
  -- Definition: TEXT, required, default 'error', allowed values: warning, error, critical.
  severity         TEXT NOT NULL DEFAULT 'error' CHECK (severity IN ('warning','error','critical')),

  -- HTTP status code, if the error came from a request.
  -- Definition: INT, optional.
  status_code      INT,

  -- Request path where the error happened.
  -- Definition: TEXT, optional.
  route            TEXT,

  -- ID that ties the error to the request logs.
  -- Definition: TEXT, optional.
  request_id       TEXT,

  -- Short error message.
  -- Definition: TEXT, required.
  message          TEXT NOT NULL,

  -- Technical detail such as a stack trace. Must not contain secrets or personal data.
  -- Definition: TEXT, optional.
  detail           TEXT,                          -- stack trace, no secrets or personal data

  -- When the detailed email report was sent.
  -- Definition: TIMESTAMPTZ, optional.
  email_sent_at    TIMESTAMPTZ,

  -- When the SMS alert was sent.
  -- Definition: TIMESTAMPTZ, optional.
  sms_sent_at      TIMESTAMPTZ,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_error_reports_created ON error_reports (created_at DESC, id DESC);
CREATE INDEX idx_error_reports_severity ON error_reports (severity, created_at DESC);
CREATE INDEX idx_error_reports_unsent ON error_reports (created_at)
  WHERE email_sent_at IS NULL OR sms_sent_at IS NULL;