-- Candidate database-native enforcement. Apply only after the governance
-- table candidates. No grants, deployment or production execution.
BEGIN;
CREATE FUNCTION aureka_governance.audit_log_immutable()
RETURNS trigger LANGUAGE plpgsql SET search_path TO '' AS $$
BEGIN
    RAISE EXCEPTION 'Audit log bersifat append-only: baris tidak boleh diubah atau dihapus.'
        USING ERRCODE='42501';
END;
$$;
REVOKE ALL ON FUNCTION aureka_governance.audit_log_immutable() FROM PUBLIC;
CREATE TRIGGER governance_audit_no_mutation
BEFORE UPDATE OR DELETE OR TRUNCATE ON aureka_governance.audit_log
FOR EACH STATEMENT EXECUTE FUNCTION aureka_governance.audit_log_immutable();
COMMIT;
