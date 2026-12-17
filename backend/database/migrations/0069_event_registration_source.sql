-- Lead source used when someone registers for a marketing event.
INSERT INTO lead_sources (code, name)
VALUES ('event_registration', 'Event Registration')
ON CONFLICT (code) DO NOTHING;
