CREATE TABLE proposal_events (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal the activity belongs to.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version involved in the activity, if any.
  -- Definition: UUID, optional, references proposal_versions(id).
  version_id  UUID REFERENCES proposal_versions(id),

  -- What happened (sent, viewed, downloaded, accepted, and so on).
  -- Definition: TEXT, required.
  event_type  TEXT NOT NULL,

  -- Who did it: staff, portal (client) or system.
  -- Definition: TEXT, required, allowed values: staff, portal, system.
  actor_type  TEXT NOT NULL CHECK (actor_type IN ('staff','portal','system')),

  -- ID of the staff member or portal user. Empty for system events.
  -- Definition: UUID, optional.
  actor_id    UUID,

  -- Extra details about the event as JSON.
  -- Definition: JSONB, required, default '{}'::jsonb.
  meta        JSONB NOT NULL DEFAULT '{}'::jsonb,

  -- When the event happened.
  -- Definition: TIMESTAMPTZ, required, default now().
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposal_events_proposal ON proposal_events (proposal_id, occurred_at DESC, id DESC);