-- Governance native dependencies. Candidate only; after governance tables.
-- Restore the actual sequence high-water mark at controlled cutover before any
-- recommendation allocation. This empty-target sequence is not a data migration.
BEGIN;
CREATE SEQUENCE aureka_governance.recommendation_code_seq AS bigint
    INCREMENT BY 1 MINVALUE 1 MAXVALUE 9223372036854775807 START WITH 1 CACHE 1 NO CYCLE;
REVOKE ALL ON SEQUENCE aureka_governance.recommendation_code_seq FROM PUBLIC;
CREATE FUNCTION aureka_governance.indicator_proposal_event_immutable()
RETURNS trigger LANGUAGE plpgsql SET search_path TO '' AS $$
BEGIN
    RAISE EXCEPTION 'Riwayat usulan indikator bersifat append-only.' USING ERRCODE='42501';
END;
$$;
REVOKE ALL ON FUNCTION aureka_governance.indicator_proposal_event_immutable() FROM PUBLIC;
CREATE TRIGGER proposal_events_no_mutation
BEFORE UPDATE OR DELETE OR TRUNCATE ON aureka_governance.indicator_proposal_events
FOR EACH STATEMENT EXECUTE FUNCTION aureka_governance.indicator_proposal_event_immutable();
COMMIT;
