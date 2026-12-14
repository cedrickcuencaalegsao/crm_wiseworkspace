DO $$
DECLARE t TEXT;
BEGIN
  FOREACH t IN ARRAY ARRAY[
    'branches','departments','roles','staff_users','document_types','stages',
    'schools','programs','lead_sources','services','packages','events','leads',
    'clients','client_applicants','client_documents','portal_users',
    'proposal_templates','proposals','contracts','invoices','payments',
    'conversations','message_templates','tasks','calendar_events'
  ] LOOP
    EXECUTE format(
      'CREATE TRIGGER trg_%1$s_updated BEFORE UPDATE ON %1$I
       FOR EACH ROW EXECUTE FUNCTION set_updated_at()', t);
  END LOOP;
END $$;