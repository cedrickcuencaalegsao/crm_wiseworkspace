CREATE TABLE system_metrics (
  -- Unique ID of the row, generated automatically.
  -- Definition: BIGINT, auto-increment, required, primary key.
  id                  BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,

  -- When the snapshot was taken.
  -- Definition: TIMESTAMPTZ, required, default now().
  captured_at         TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- Requests handled per second.
  -- Definition: NUMERIC(10,2), required.
  requests_per_second NUMERIC(10,2) NOT NULL,

  -- Requests waiting in the queue.
  -- Definition: INT, required.
  queued_requests     INT NOT NULL,

  -- Requests currently being processed.
  -- Definition: INT, required.
  pending_requests    INT NOT NULL,

  -- Percentage of requests that failed.
  -- Definition: NUMERIC(5,2), required.
  error_rate          NUMERIC(5,2) NOT NULL,       -- percent

  -- Percentage of requests that succeeded.
  -- Definition: NUMERIC(5,2), required.
  success_rate        NUMERIC(5,2) NOT NULL        -- percent
);
CREATE INDEX idx_system_metrics_time ON system_metrics (captured_at DESC);