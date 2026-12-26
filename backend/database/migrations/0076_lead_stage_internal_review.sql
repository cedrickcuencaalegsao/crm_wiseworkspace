-- Rename the "Qualified" lead stage to "Under Internal Review".
-- The stage keeps its code ('qualified'), so leads.status stays 'qualified' and the
-- existing CHECK on leads.status does not change. Only the display name changes.
-- Safe to run more than once, on local and live Postgres.

UPDATE stages
SET name = 'Under Internal Review'
WHERE scope = 'lead'
  AND code = 'qualified'
  AND name <> 'Under Internal Review';

-- Leads with no stage row show initcap(status); point qualified ones that have no
-- stage at the renamed stage so they land in the "Under Internal Review" column.
UPDATE leads
SET stage_id = (SELECT id FROM stages WHERE scope = 'lead' AND code = 'qualified')
WHERE stage_id IS NULL
  AND status = 'qualified'
  AND EXISTS (SELECT 1 FROM stages WHERE scope = 'lead' AND code = 'qualified');