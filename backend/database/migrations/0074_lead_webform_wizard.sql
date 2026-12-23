-- Multi-step web form capture (Marketing > Web forms).
-- 1) Allow the 'eeprofile' inquiry type.
ALTER TABLE leads DROP CONSTRAINT IF EXISTS leads_inquiry_type_check;
ALTER TABLE leads
  ADD CONSTRAINT leads_inquiry_type_check
  CHECK (inquiry_type IN ('', 'student', 'tourist', 'owp', 'eeprofile', 'other'));

-- 2) Birthday from step 1. Named like clients.date_of_birth.
ALTER TABLE leads
  ADD COLUMN date_of_birth DATE CHECK (date_of_birth IS NULL OR date_of_birth >= DATE '1900-01-01');

-- 3) Social media accounts or links from step 2, for example
--    {"facebook": "...", "instagram": "...", "tiktok": "...", "linkedin": "..."}.
ALTER TABLE leads
  ADD COLUMN social_media JSONB NOT NULL DEFAULT '{}'::jsonb
  CHECK (jsonb_typeof(social_media) = 'object');

-- 4) Sources offered on the last step that are not in the masterlist yet.
INSERT INTO lead_sources (code, name) VALUES
  ('social_media', 'Social media'),
  ('instagram', 'Instagram'),
  ('campaign', 'Campaign')
ON CONFLICT (code) DO NOTHING;
