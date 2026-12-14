DO $$
DECLARE t TEXT;
BEGIN
  FOREACH t IN ARRAY ARRAY[
    'staff_users','leads','lead_comments','lead_schedules','events',
    'clients','client_applicants','client_notes','client_documents',
    'proposal_templates','proposals','contracts','invoices','payments',
    'conversations','messages','message_templates','tasks','calendar_events',
    'schools','programs','services','packages','document_types','stages','lead_sources'
  ] LOOP
    EXECUTE format(
      'CREATE TRIGGER trg_%1$s_archive BEFORE DELETE ON %1$I
       FOR EACH ROW EXECUTE FUNCTION archive_on_delete()', t);
  END LOOP;
END $$;