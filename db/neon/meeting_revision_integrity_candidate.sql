-- Apply after importing historical revisions and links. No runtime grants.
BEGIN;
CREATE FUNCTION aureka_system.native_meeting_history_immutable() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN
 RAISE EXCEPTION 'Meeting revision history cannot be changed' USING ERRCODE='23514';
END;
$$;
REVOKE ALL ON FUNCTION aureka_system.native_meeting_history_immutable() FROM PUBLIC;
CREATE TRIGGER native_minutes_revision_immutable BEFORE UPDATE OR DELETE ON aureka_system.pmkp_minutes_revisions FOR EACH ROW EXECUTE FUNCTION aureka_system.native_meeting_history_immutable();
CREATE TRIGGER native_minutes_revision_no_truncate BEFORE TRUNCATE ON aureka_system.pmkp_minutes_revisions FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_meeting_history_immutable();
CREATE TRIGGER native_minutes_link_immutable BEFORE UPDATE OR DELETE ON aureka_system.pmkp_minutes_decision_links FOR EACH ROW EXECUTE FUNCTION aureka_system.native_meeting_history_immutable();
CREATE TRIGGER native_minutes_link_no_truncate BEFORE TRUNCATE ON aureka_system.pmkp_minutes_decision_links FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_meeting_history_immutable();
CREATE TRIGGER native_meeting_event_immutable BEFORE UPDATE OR DELETE ON aureka_system.pmkp_meeting_events FOR EACH ROW EXECUTE FUNCTION aureka_system.native_meeting_history_immutable();
CREATE TRIGGER native_meeting_event_no_truncate BEFORE TRUNCATE ON aureka_system.pmkp_meeting_events FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_meeting_history_immutable();
COMMIT;
