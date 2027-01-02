-- Add Tourist path to the proposal Service dropdown, beside Student pathway and FSW pathway.
INSERT INTO proposal_templates (name, category)
SELECT 'Tourist path', 'service'
WHERE NOT EXISTS (
  SELECT 1 FROM proposal_templates t WHERE t.name = 'Tourist path'
);
