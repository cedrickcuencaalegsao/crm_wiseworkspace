CREATE TABLE jobs (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Named queue so different workers can handle different jobs.
  -- Definition: TEXT, required, default 'default'.
  queue        TEXT NOT NULL DEFAULT 'default',

  -- Type of job: send_email, send_sms, send_message, generate_pdf, remind, backup.
  -- Definition: TEXT, required.
  kind         TEXT NOT NULL,           -- send_email, send_sms, send_message, generate_pdf, remind, backup

  -- Job input data as JSON.
  -- Definition: JSONB, required, default '{}'::jsonb.
  payload      JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- Job state: queued, running, succeeded, failed or dead (gave up).
  -- Definition: TEXT, required, default 'queued', allowed values: queued, running, succeeded, failed, dead.
  status       TEXT NOT NULL DEFAULT 'queued'
               CHECK (status IN ('queued','running','succeeded','failed','dead')),

  -- Earliest time the job may run. Used for scheduled reminders and retries.
  -- Definition: TIMESTAMPTZ, required, default now().
  run_at       TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- How many times the job has been tried.
  -- Definition: INT, required, default 0.
  attempts     INT NOT NULL DEFAULT 0,

  -- Attempts allowed before the job is marked dead.
  -- Definition: INT, required, default 5.
  max_attempts INT NOT NULL DEFAULT 5,

  -- When a worker claimed the job.
  -- Definition: TIMESTAMPTZ, optional.
  locked_at    TIMESTAMPTZ,

  -- Name of the worker that claimed the job.
  -- Definition: TEXT, optional.
  locked_by    TEXT,

  -- Error message from the latest failed attempt.
  -- Definition: TEXT, optional.
  last_error   TEXT,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_jobs_ready ON jobs (queue, run_at) WHERE status = 'queued';
CREATE INDEX idx_jobs_stuck ON jobs (locked_at) WHERE status = 'running';
CREATE INDEX idx_jobs_failed ON jobs (created_at DESC) WHERE status IN ('failed','dead');