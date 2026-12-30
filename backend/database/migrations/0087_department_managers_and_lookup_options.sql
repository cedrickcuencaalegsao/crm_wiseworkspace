-- Department managers and database-backed dropdown options.
--
-- 1. Every department has a manager role. The four built-in departments already
--    have one; any other department (for example one added on the admin
--    Departments page) gets "<code>_manager" when it has no manager role yet.
-- 2. lookup_options holds the choice lists that used to be hardcoded in the
--    frontend (languages, timezones, currencies, interests, inquiry types,
--    engagement kinds, document kinds, contract kinds, portal preferences).
--    Dropdowns read these rows, so admins can change them in the database.
-- 3. Proposal templates used by the proposal "Service" dropdown.
--
-- No staff accounts are created here.

INSERT INTO roles (code, name, description, is_system)
SELECT d.code || '_manager', d.name || ' manager', 'Manages the ' || d.name || ' department', FALSE
FROM departments d
WHERE NOT EXISTS (
  SELECT 1 FROM roles r
  WHERE r.code = d.code || '_manager'
     OR (d.code = 'accounting' AND r.code = 'accounting_manager')
)
ON CONFLICT (code) DO NOTHING;

CREATE TABLE IF NOT EXISTS lookup_options (
  id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  -- Which dropdown the option belongs to (language, timezone, currency, ...).
  kind       CITEXT NOT NULL,
  -- Value stored on the record.
  code       CITEXT NOT NULL,
  -- Label shown in the dropdown.
  name       TEXT NOT NULL,
  sort_order INT NOT NULL DEFAULT 0,
  is_active  BOOLEAN NOT NULL DEFAULT TRUE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (kind, code)
);

INSERT INTO lookup_options (kind, code, name, sort_order) VALUES
  ('language', 'English', 'English', 10),
  ('language', 'Tagalog', 'Tagalog', 20),
  ('language', 'Cebuano', 'Cebuano', 30),
  ('language', 'Korean', 'Korean', 40),
  ('language', 'Japanese', 'Japanese', 50),
  ('language', 'Chinese', 'Chinese', 60),
  ('timezone', 'Asia/Manila', 'Asia/Manila', 10),
  ('timezone', 'Asia/Seoul', 'Asia/Seoul', 20),
  ('timezone', 'Asia/Tokyo', 'Asia/Tokyo', 30),
  ('timezone', 'Asia/Dubai', 'Asia/Dubai', 40),
  ('timezone', 'Australia/Sydney', 'Australia/Sydney', 50),
  ('timezone', 'Europe/London', 'Europe/London', 60),
  ('timezone', 'America/Toronto', 'America/Toronto', 70),
  ('timezone', 'America/Vancouver', 'America/Vancouver', 80),
  ('currency', 'PHP', 'PHP', 10),
  ('currency', 'USD', 'USD', 20),
  ('currency', 'CAD', 'CAD', 30),
  ('currency', 'AUD', 'AUD', 40),
  ('currency', 'KRW', 'KRW', 50),
  ('currency', 'EUR', 'EUR', 60),
  ('portal_currency', 'PHP', 'PHP (₱)', 10),
  ('portal_currency', 'USD', 'USD ($)', 20),
  ('portal_currency', 'AUD', 'AUD (A$)', 30),
  ('portal_currency', 'CAD', 'CAD (C$)', 40),
  ('portal_currency', 'NZD', 'NZD (NZ$)', 50),
  ('portal_currency', 'GBP', 'GBP (£)', 60),
  ('portal_currency', 'EUR', 'EUR (€)', 70),
  ('portal_language', 'en', 'English (EN)', 10),
  ('portal_language', 'fil', 'Filipino (FIL)', 20),
  ('date_format', 'locale', 'Regional (Dec 27, 2026 / 27 Dis 2026)', 10),
  ('date_format', 'iso', 'ISO (2026-12-27)', 20),
  ('date_format', 'dmy', 'DD/MM/YYYY (27/12/2026)', 30),
  ('date_format', 'mdy', 'MM/DD/YYYY (12/27/2026)', 40),
  ('interest', 'Student Visa', 'Student Visa', 10),
  ('interest', 'Tourist Visa', 'Tourist Visa', 20),
  ('interest', 'Work Permit', 'Work Permit', 30),
  ('interest', 'Study Program', 'Study Program', 40),
  ('interest', 'Permanent Residence', 'Permanent Residence', 50),
  ('inquiry_type', 'student', 'Student', 10),
  ('inquiry_type', 'tourist', 'Tourist', 20),
  ('inquiry_type', 'owp', 'OWP', 30),
  ('inquiry_type', 'eeprofile', 'EE Profile', 40),
  ('inquiry_type', 'other', 'Others, please specify', 50),
  ('engagement_kind', 'call', 'Call', 10),
  ('engagement_kind', 'meeting', 'Meeting', 20),
  ('engagement_kind', 'email', 'Email', 30),
  ('engagement_kind', 'chat', 'Chat', 40),
  ('engagement_kind', 'visit', 'Visit', 50),
  ('engagement_kind', 'other', 'Other', 60),
  ('lead_engagement_kind', 'call', 'Call', 10),
  ('lead_engagement_kind', 'meeting', 'Meeting', 20),
  ('lead_engagement_kind', 'email', 'Email', 30),
  ('document_kind', 'passport', 'Passport', 10),
  ('document_kind', 'permit', 'Permit', 20),
  ('document_kind', 'test', 'Test result', 30),
  ('document_kind', 'other', 'Other', 40),
  ('contract_kind', 'initial_consultation', 'Initial consultation', 10),
  ('contract_kind', 'moa_education', 'MOA education services', 20),
  ('contract_kind', 'moa_generic', 'MOA generic services', 30),
  ('contract_kind', 'retainer', 'Retainer', 40),
  ('lead_schedule', 'Mon 09:00', 'Mon 09:00', 10),
  ('lead_schedule', 'Tue 11:00', 'Tue 11:00', 20),
  ('lead_schedule', 'Wed 14:00', 'Wed 14:00', 30),
  ('lead_schedule', 'Thu 16:00', 'Thu 16:00', 40),
  ('lead_schedule', 'Fri 10:00', 'Fri 10:00', 50),
  ('partner_kind', 'school', 'School', 10),
  ('partner_kind', 'company', 'Company', 20),
  ('message_channel', 'whatsapp', 'whatsapp', 10),
  ('message_channel', 'messenger', 'messenger', 20),
  ('message_channel', 'email', 'email', 30),
  ('message_channel', 'sms', 'sms', 40)
ON CONFLICT (kind, code) DO NOTHING;

INSERT INTO proposal_templates (name, category)
SELECT v.name, 'service'
FROM (VALUES ('Student pathway'), ('FSW pathway')) AS v(name)
WHERE NOT EXISTS (SELECT 1 FROM proposal_templates t WHERE t.name = v.name);
