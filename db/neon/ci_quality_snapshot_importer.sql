BEGIN;
DO $$
BEGIN
    IF current_database()<>'aureka_ci' OR NOT EXISTS(
        SELECT 1 FROM pg_roles WHERE rolname=current_user AND rolsuper
    ) THEN RAISE EXCEPTION 'disposable CI only'; END IF;
END $$;
CREATE ROLE aureka_quality_ci_importer LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB;
GRANT aureka_quality_snapshot_importer TO aureka_quality_ci_importer;
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname='aureka_quality_snapshot_executor'
               AND (rolcanlogin OR rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb))
       OR pg_has_role('aureka_quality_ci_importer','aureka_quality_snapshot_executor','MEMBER')
       OR pg_has_role('aureka_quality_ci_reader','aureka_quality_snapshot_importer','MEMBER')
       OR has_schema_privilege('aureka_quality_snapshot_executor','aureka_quality_v1','CREATE')
       OR has_table_privilege('aureka_quality_snapshot_executor','aureka_quality_v1.aggregate_snapshot_manifest','UPDATE,DELETE,TRUNCATE')
       OR has_table_privilege('aureka_quality_snapshot_executor','aureka_quality_v1.indicator_profile','SELECT,INSERT,UPDATE,DELETE')
       OR has_column_privilege('aureka_quality_snapshot_executor','public.master_rooms','name','SELECT,UPDATE')
       OR has_table_privilege('aureka_quality_ci_importer','aureka_quality_v1.month_count','SELECT,INSERT,UPDATE,DELETE,TRUNCATE')
       OR has_table_privilege('aureka_quality_ci_importer','aureka_quality_v1.reporting_status','SELECT,INSERT,UPDATE,DELETE,TRUNCATE')
       OR has_table_privilege('aureka_quality_ci_importer','aureka_quality_v1.aggregate_snapshot_manifest','SELECT,INSERT,UPDATE,DELETE,TRUNCATE')
       OR has_function_privilege('aureka_quality_ci_importer','aureka_quality_v1.replace_aggregate_snapshot(bigint,integer,boolean,jsonb)','EXECUTE')
       OR has_function_privilege('aureka_quality_ci_reader','aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)','EXECUTE')
       OR NOT EXISTS (
         SELECT 1 FROM pg_proc p JOIN pg_roles r ON r.oid=p.proowner
         WHERE p.oid='aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)'::regprocedure
           AND r.rolname='aureka_quality_snapshot_executor' AND p.prosecdef
           AND p.proconfig @> ARRAY['search_path=pg_catalog','row_security=on']
       )
    THEN RAISE EXCEPTION 'importer privilege boundary failed'; END IF;
END $$;

SET SESSION AUTHORIZATION aureka_quality_ci_importer;
DO $$
DECLARE
    payload jsonb := '{"counts":[{"room_id":30,"month":3,"measurement_grain":"daily","total":13}],"reporting":[]}';
    b uuid := '00000000-0000-4000-8000-000000000201';
    stamp timestamptz := transaction_timestamp()-interval '1 day';
BEGIN
    IF aureka_quality_v1.apply_aggregate_manifest(b,30,2027,1,repeat('b',40),stamp,true,payload)<>'applied'
       OR aureka_quality_v1.apply_aggregate_manifest(b,30,2027,1,repeat('b',40),stamp,true,payload)<>'already_applied'
    THEN RAISE EXCEPTION 'restricted importer cannot apply/replay'; END IF;
    BEGIN
        DELETE FROM aureka_quality_v1.month_count WHERE room_id=30;
        RAISE EXCEPTION 'direct aggregate write allowed';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
    BEGIN
        DELETE FROM aureka_quality_v1.aggregate_snapshot_manifest;
        RAISE EXCEPTION 'direct journal deletion allowed';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
    BEGIN
        PERFORM aureka_quality_v1.replace_aggregate_snapshot(30,2027,true,payload);
        RAISE EXCEPTION 'unlogged replacement allowed';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
END $$;
RESET SESSION AUTHORIZATION;

SET LOCAL ROLE aureka_quality_snapshot_executor;
DO $$
BEGIN
    BEGIN
        UPDATE public.master_rooms SET id=id WHERE id=30;
        RAISE EXCEPTION 'room update allowed';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
END $$;
RESET ROLE;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2027 AND month=3 AND total=13)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=31 AND profile_year=2027 AND total=10)
       OR (SELECT count(*) FROM aureka_quality_v1.aggregate_snapshot_manifest)<>1
    THEN RAISE EXCEPTION 'restricted apply or isolation failed'; END IF;
END $$;
ROLLBACK;
