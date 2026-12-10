-- Isolated synthetic values only. No hospital data.
BEGIN;
DO $$ BEGIN
    IF current_database() <> 'aureka_ci' OR current_user <> 'postgres'
    THEN RAISE EXCEPTION 'disposable CI only'; END IF;
END $$;
INSERT INTO public.master_rooms(id,code,name,sort_order) VALUES (30,'SYN30','Synthetic room 30',30);
INSERT INTO aureka_quality.indicator_profiles VALUES
('00000000-0000-4000-8000-000000000501',2027,'SYN-A',30,'Synthetic room','Synthetic indicator',
 NULL,NULL,'percent',NULL,'>=',98.1234567890123456789,'Synthetic numerator','Synthetic denominator',
 'daily','{"version":1}','[{"value":1}]',1,'published',true,NULL,NULL,'2027-01-01T00:00:00Z','2027-01-01T00:00:00Z');
INSERT INTO aureka_quality.quality_records VALUES
('00000000-0000-4000-8000-000000000502',30,2027,'daily','2027-01-01',NULL,NULL,NULL,
 '{}','{"indicator_values":{"SYN-A":{"numerator":1,"denominator":2}}}',
 'ready',false,'00000000-0000-4000-8000-000000000599',NULL,NULL,NULL,'2027-01-01T00:00:00Z','2027-01-01T00:00:00Z',NULL,NULL);
INSERT INTO aureka_quality.quality_record_responses VALUES
('00000000-0000-4000-8000-000000000503','00000000-0000-4000-8000-000000000502',
 '00000000-0000-4000-8000-000000000501','Synthetic response',1,'{"synthetic":true}',NULL,
 'not_required',NULL,NULL,NULL,NULL,'2027-01-01T00:00:00Z','2027-01-01T00:00:00Z');
CREATE ROLE aureka_quality_storage_ci NOLOGIN NOSUPERUSER NOBYPASSRLS;
DO $$
BEGIN
    IF (SELECT count(*) FROM information_schema.columns WHERE table_schema='aureka_quality')<>58
       OR (SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
           WHERE n.nspname='aureka_quality' AND c.relkind='r' AND c.relrowsecurity AND c.relforcerowsecurity)<>3
       OR EXISTS(SELECT 1 FROM pg_policies WHERE schemaname='aureka_quality')
       OR NOT EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles p
           JOIN aureka_quality.quality_record_responses rr ON rr.indicator_id=p.id
           JOIN aureka_quality.quality_records r ON r.id=rr.record_id
           WHERE p.target_value=98.1234567890123456789 AND rr.raw_value='{"synthetic":true}'::jsonb
             AND r.core_data->'indicator_values'->'SYN-A'->>'denominator'='2')
       OR has_schema_privilege('aureka_quality_storage_ci','aureka_quality','USAGE')
       OR has_table_privilege('aureka_quality_storage_ci','aureka_quality.quality_records','SELECT,INSERT,UPDATE,DELETE')
    THEN RAISE EXCEPTION 'storage shape, precision, joins or deny-default failed'; END IF;
    BEGIN
        UPDATE aureka_quality.quality_record_responses SET record_id='00000000-0000-4000-8000-000000000598';
        RAISE EXCEPTION 'orphan response accepted';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
END $$;
-- Even a narrow accidental grant must not expose rows without policies.
GRANT USAGE ON SCHEMA aureka_quality TO aureka_quality_storage_ci;
GRANT SELECT ON ALL TABLES IN SCHEMA aureka_quality TO aureka_quality_storage_ci;
SET LOCAL ROLE aureka_quality_storage_ci;
DO $$ BEGIN
    IF EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles)
       OR EXISTS(SELECT 1 FROM aureka_quality.quality_records)
       OR EXISTS(SELECT 1 FROM aureka_quality.quality_record_responses)
    THEN RAISE EXCEPTION 'RLS fail-closed violation'; END IF;
END $$;
RESET ROLE;
ROLLBACK;
