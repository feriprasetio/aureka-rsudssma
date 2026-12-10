-- Database integrity candidates. No grants; apply only after catalog import.
BEGIN;
CREATE FUNCTION aureka_system.native_guard_append_only_signature() RETURNS trigger
LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN
    IF TG_OP IN ('DELETE','TRUNCATE') THEN
        RAISE EXCEPTION 'Signature history cannot be removed' USING ERRCODE='23514';
    END IF;
    IF OLD.revoked_at IS NOT NULL OR NEW.revoked_at IS NULL
        OR length(btrim(coalesce(NEW.revoke_reason,'')))<8
        OR (to_jsonb(NEW)-'revoked_at'-'revoke_reason') IS DISTINCT FROM
           (to_jsonb(OLD)-'revoked_at'-'revoke_reason') THEN
        RAISE EXCEPTION 'Signature record is immutable except for revocation' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER native_signature_immutable BEFORE UPDATE OR DELETE ON aureka_system.document_signatures
FOR EACH ROW EXECUTE FUNCTION aureka_system.native_guard_append_only_signature();
CREATE TRIGGER native_signature_no_truncate BEFORE TRUNCATE ON aureka_system.document_signatures
FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_guard_append_only_signature();
REVOKE ALL ON FUNCTION aureka_system.native_guard_append_only_signature() FROM PUBLIC;
CREATE FUNCTION aureka_system.native_document_event_immutable() RETURNS trigger
LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN
    RAISE EXCEPTION 'Document event history is immutable' USING ERRCODE='23514';
END;
$$;
REVOKE ALL ON FUNCTION aureka_system.native_document_event_immutable() FROM PUBLIC;
CREATE TRIGGER native_approval_event_immutable BEFORE UPDATE OR DELETE ON aureka_system.document_approval_events
FOR EACH ROW EXECUTE FUNCTION aureka_system.native_document_event_immutable();
CREATE TRIGGER native_signature_event_immutable BEFORE UPDATE OR DELETE ON aureka_system.document_signature_events
FOR EACH ROW EXECUTE FUNCTION aureka_system.native_document_event_immutable();
CREATE TRIGGER native_asset_event_immutable BEFORE UPDATE OR DELETE ON aureka_system.legal_signature_asset_events
FOR EACH ROW EXECUTE FUNCTION aureka_system.native_document_event_immutable();
CREATE TRIGGER native_approval_event_no_truncate BEFORE TRUNCATE ON aureka_system.document_approval_events
FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_document_event_immutable();
CREATE TRIGGER native_signature_event_no_truncate BEFORE TRUNCATE ON aureka_system.document_signature_events
FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_document_event_immutable();
CREATE TRIGGER native_asset_event_no_truncate BEFORE TRUNCATE ON aureka_system.legal_signature_asset_events
FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_document_event_immutable();
COMMIT;
-- Role/actor authorization belongs to Rust and session-bound RLS. Do not
-- grant direct writes; the guard alone does not authorize a revocation.
