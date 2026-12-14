CREATE TABLE proposal_comments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Proposal being discussed.
  -- Definition: UUID, required, references proposals(id), deleted together with the parent row.
  proposal_id UUID NOT NULL REFERENCES proposals(id) ON DELETE CASCADE,

  -- Version the comment refers to, if any.
  -- Definition: UUID, optional, references proposal_versions(id).
  version_id  UUID REFERENCES proposal_versions(id),

  -- Whether staff or the client wrote the comment.
  -- Definition: TEXT, required, allowed values: staff, portal.
  author_type TEXT NOT NULL CHECK (author_type IN ('staff','portal')),

  -- ID of the author in staff_users or portal_users.
  -- Definition: UUID, required.
  author_id   UUID NOT NULL,

  -- Comment text.
  -- Definition: TEXT, required.
  body        TEXT NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_proposal_comments_proposal ON proposal_comments (proposal_id, created_at DESC, id DESC);