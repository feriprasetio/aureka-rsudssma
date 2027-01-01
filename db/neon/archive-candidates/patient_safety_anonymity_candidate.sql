-- Candidate database-side safety survey invariant. Apply only after the
-- application tables and historical data import. Existing legacy records remain.
-- Identity and room authorization are enforced by the trusted Rust repository;
-- this guard is defense in depth, not an independent authorization mechanism.
BEGIN;
CREATE FUNCTION aureka_patient_safety.guard_anonymous_response_native()
RETURNS trigger LANGUAGE plpgsql SET search_path TO '' AS $$
BEGIN
    IF TG_OP <> 'INSERT' THEN
        RAISE EXCEPTION 'Survey responses are append-only.' USING ERRCODE='42501';
    END IF;
    IF NEW.identity_mode IS DISTINCT FROM 'anonymous'
        OR NEW.respondent_person_id IS NOT NULL
        OR NEW.respondent_room_id IS NOT NULL
        OR NEW.submitted_by_user_id IS NOT NULL
        OR coalesce(NEW.respondent_identity_confirmed,false) THEN
        RAISE EXCEPTION 'New responses must be anonymous.' USING ERRCODE='23514';
    END IF;
    NEW.respondent_identity_confirmed_at:=NULL;
    RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION aureka_patient_safety.guard_anonymous_response_native() FROM PUBLIC;
CREATE TRIGGER culture_responses_anonymous_insert
BEFORE INSERT ON aureka_patient_safety.culture_responses FOR EACH ROW
EXECUTE FUNCTION aureka_patient_safety.guard_anonymous_response_native();
CREATE TRIGGER culture_responses_no_mutation
BEFORE UPDATE OR DELETE OR TRUNCATE ON aureka_patient_safety.culture_responses FOR EACH STATEMENT
EXECUTE FUNCTION aureka_patient_safety.guard_anonymous_response_native();
COMMIT;
