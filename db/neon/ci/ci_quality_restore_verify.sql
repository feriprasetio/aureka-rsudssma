-- Verify backup state and the exact role/function contract after restore.
DO $$
BEGIN
    IF current_database() <> 'aureka_restore_ci' OR current_user <> 'postgres'
    THEN RAISE EXCEPTION 'disposable restored CI only'; END IF;
    IF (SELECT count(*) FROM aureka_quality_v1.aggregate_snapshot_manifest) <> 1
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.aggregate_snapshot_manifest
           WHERE batch_id='00000000-0000-4000-8000-000000000401'
             AND generation=1 AND source_revision=repeat('a',40)
             AND octet_length(payload_sha256)=32)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count
           WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=7)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.reporting_status
           WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=6
             AND latest_report_at='2027-02-15T01:00:00Z'::timestamptz)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count
           WHERE room_id=31 AND profile_year=2027 AND month=1 AND total=10)
    THEN RAISE EXCEPTION 'backup boundary not restored'; END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_proc p JOIN pg_roles r ON r.oid=p.proowner
        WHERE p.oid='aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)'::regprocedure
        AND r.rolname='aureka_quality_snapshot_executor' AND p.prosecdef
        AND p.proconfig @> ARRAY['search_path=pg_catalog','row_security=on'])
       OR (SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
           WHERE n.nspname='aureka_quality_v1' AND c.relname IN
             ('indicator_profile','month_count','reporting_status','aggregate_snapshot_manifest')
           AND c.relrowsecurity AND c.relforcerowsecurity) <> 4
       OR has_table_privilege('aureka_quality_restore_ci','aureka_quality_v1.month_count','SELECT,INSERT,UPDATE,DELETE,TRUNCATE')
       OR has_table_privilege('aureka_quality_restore_ci','aureka_quality_v1.aggregate_snapshot_manifest','SELECT,INSERT,UPDATE,DELETE,TRUNCATE')
       OR has_function_privilege('aureka_quality_restore_ci','aureka_quality_v1.replace_aggregate_snapshot(bigint,integer,boolean,jsonb)','EXECUTE')
       OR NOT has_function_privilege('aureka_quality_restore_ci','aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)','EXECUTE')
    THEN RAISE EXCEPTION 'restored privilege boundary invalid'; END IF;
END $$;
BEGIN;
SET LOCAL SESSION AUTHORIZATION aureka_quality_restore_ci;
DO $$
DECLARE
    p jsonb := '{"counts":[{"room_id":30,"month":2,"measurement_grain":"daily","total":7}],"reporting":[{"room_id":30,"month":2,"total":6,"latest_report_at":"2027-02-15T01:00:00Z","latest_period":"2027-02-14"}]}';
BEGIN
    IF aureka_quality_v1.apply_aggregate_manifest(
        '00000000-0000-4000-8000-000000000401',30,2027,1,repeat('a',40),
        '2020-01-01T00:00:00Z',true,p) <> 'already_applied'
    THEN RAISE EXCEPTION 'restored replay failed'; END IF;
    BEGIN
        DELETE FROM aureka_quality_v1.month_count WHERE room_id=30;
        RAISE EXCEPTION 'restored direct write allowed';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
    IF aureka_quality_v1.apply_aggregate_manifest(
        '00000000-0000-4000-8000-000000000402',30,2027,2,repeat('a',40),
        '2020-01-02T00:00:00Z',true,jsonb_set(p,'{counts,0,total}','9')) <> 'applied'
    THEN RAISE EXCEPTION 'restored forward progress failed'; END IF;
END $$;
RESET SESSION AUTHORIZATION;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count
          WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=9)
       OR (SELECT count(*) FROM aureka_quality_v1.aggregate_snapshot_manifest)<>2
    THEN RAISE EXCEPTION 'restored next generation invalid'; END IF;
END $$;
ROLLBACK;
