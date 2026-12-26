-- Enforce globally unique non-empty email (case-insensitive, trimmed) and
-- normalized phone number on leads.
--
-- Before applying to an existing database that may contain duplicate test rows,
-- run these read-only checks to identify any rows to merge or clean up:
--
--   SELECT lower(btrim(email::text)) AS norm_email, array_agg(lead_no ORDER BY created_at)
--   FROM leads
--   WHERE email IS NOT NULL AND btrim(email::text) <> ''
--   GROUP BY 1
--   HAVING count(*) > 1;
--
--   SELECT regexp_replace(btrim(phone), '[^0-9+]', '', 'g') AS norm_phone,
--          array_agg(lead_no ORDER BY created_at)
--   FROM leads
--   WHERE phone IS NOT NULL
--     AND btrim(phone) <> ''
--     AND regexp_replace(btrim(phone), '[^0-9+]', '', 'g') <> ''
--   GROUP BY 1
--   HAVING count(*) > 1;

CREATE UNIQUE INDEX IF NOT EXISTS uq_leads_email_ci
  ON leads (lower(btrim(email::text)))
  WHERE email IS NOT NULL AND btrim(email::text) <> '';

CREATE UNIQUE INDEX IF NOT EXISTS uq_leads_phone_norm
  ON leads (regexp_replace(btrim(phone), '[^0-9+]', '', 'g'))
  WHERE phone IS NOT NULL
    AND btrim(phone) <> ''
    AND regexp_replace(btrim(phone), '[^0-9+]', '', 'g') <> '';