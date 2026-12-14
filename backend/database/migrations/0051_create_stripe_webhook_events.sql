CREATE TABLE stripe_webhook_events (
  -- Stripe's own event ID. Using it as the key makes webhook handling idempotent (a repeated event is ignored).
  -- Definition: TEXT, required, primary key.
  id           TEXT PRIMARY KEY,               -- Stripe event id

  -- Stripe event name, for example payment_intent.succeeded.
  -- Definition: TEXT, required.
  event_type   TEXT NOT NULL,

  -- Raw event body from Stripe.
  -- Definition: JSONB, required.
  payload      JSONB NOT NULL,

  -- When the webhook arrived.
  -- Definition: TIMESTAMPTZ, required, default now().
  received_at  TIMESTAMPTZ NOT NULL DEFAULT now(),

  -- When the event was handled. Empty means still waiting.
  -- Definition: TIMESTAMPTZ, optional.
  processed_at TIMESTAMPTZ
);
CREATE INDEX idx_stripe_events_unprocessed ON stripe_webhook_events (received_at) WHERE processed_at IS NULL;