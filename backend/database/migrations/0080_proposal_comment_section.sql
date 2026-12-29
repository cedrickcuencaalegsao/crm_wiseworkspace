-- Client revision requests on a specific section of the proposal (C.10).
-- Section key of the proposal the client asked to revise: title, service,
-- pricing, summary, items or milestones. Empty for general comments and for
-- whole-proposal revision requests, so existing rows stay valid.

-- Definition: TEXT, optional, allowed values: title, service, pricing, summary, items, milestones.
ALTER TABLE proposal_comments
  ADD COLUMN IF NOT EXISTS section TEXT;

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'proposal_comments_section_check'
  ) THEN
    ALTER TABLE proposal_comments
      ADD CONSTRAINT proposal_comments_section_check
      CHECK (section IS NULL OR section IN ('title','service','pricing','summary','items','milestones'));
  END IF;
END $$;
