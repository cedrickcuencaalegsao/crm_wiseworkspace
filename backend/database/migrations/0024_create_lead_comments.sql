CREATE TABLE lead_comments (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Lead the comment is about.
  -- Definition: UUID, required, references leads(id), deleted together with the parent row.
  lead_id    UUID NOT NULL REFERENCES leads(id) ON DELETE CASCADE,

  -- Staff member who wrote the comment.
  -- Definition: UUID, required, references staff_users(id).
  author_id  UUID NOT NULL REFERENCES staff_users(id),

  -- Comment text.
  -- Definition: TEXT, required.
  body       TEXT NOT NULL,

  -- When the row was created (stored in UTC).
  -- Definition: TIMESTAMPTZ, required, default now().
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_lead_comments_lead ON lead_comments (lead_id, created_at DESC, id DESC);