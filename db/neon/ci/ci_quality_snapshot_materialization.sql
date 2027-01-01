-- Synthetic fixture only; transaction is rolled back.
BEGIN;
DO $$
BEGIN
    IF current_database() <> 'aureka_ci' OR NOT EXISTS (
        SELECT 1 FROM pg_roles WHERE rolname=current_user AND rolsuper
    ) THEN RAISE EXCEPTION 'requires disposable CI database'; END IF;
END $$;
INSERT INTO aureka_quality_v1.month_count VALUES (30,2026,1,'monthly',11);
DO $$
DECLARE
    good jsonb := '{"counts":[{"room_id":30,"month":2,"measurement_grain":"daily","total":7}],"reporting":[{"room_id":30,"month":2,"total":6,"latest_report_at":"2027-02-15T08:00:00+07:00","latest_period":"2027-02-14"}]}';
    bad jsonb;
    case_id integer;
BEGIN
    PERFORM aureka_quality_v1.replace_aggregate_snapshot(30,2027,true,good);
    PERFORM aureka_quality_v1.replace_aggregate_snapshot(30,2027,true,good);
    IF (SELECT count(*) FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2027) <> 1
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=7)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.reporting_status WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=6 AND latest_report_at='2027-02-15T01:00:00Z'::timestamptz)
    THEN RAISE EXCEPTION 'replacement or idempotence failed'; END IF;
    FOR case_id IN 1..7 LOOP
        bad := CASE case_id
          WHEN 1 THEN jsonb_set(good,'{counts,0,room_id}','31')
          WHEN 2 THEN jsonb_set(good,'{counts,0,measurement_grain}','null')
          WHEN 3 THEN jsonb_set(good,'{counts}',(good->'counts')||(good->'counts'))
          WHEN 4 THEN jsonb_set(good,'{reporting,0,latest_period}','"2026-02-14"')
          WHEN 5 THEN jsonb_set(good,'{reporting}',(good->'reporting')||(good->'reporting'))
          WHEN 6 THEN jsonb_set(good,'{counts,0,total}','"7"')
          ELSE good - 'reporting' END;
        BEGIN
            PERFORM aureka_quality_v1.replace_aggregate_snapshot(30,2027,true,bad);
            RAISE EXCEPTION 'invalid snapshot accepted: %',case_id;
        EXCEPTION WHEN invalid_parameter_value OR unique_violation THEN NULL;
        END;
        IF (SELECT count(*) FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=7) <> 1
           OR (SELECT count(*) FROM aureka_quality_v1.reporting_status WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=6) <> 1
        THEN RAISE EXCEPTION 'failed snapshot changed previous state'; END IF;
    END LOOP;
    BEGIN
        PERFORM aureka_quality_v1.replace_aggregate_snapshot(30,2027,false,'{"counts":[],"reporting":[]}');
        RAISE EXCEPTION 'incomplete empty snapshot accepted';
    EXCEPTION WHEN invalid_parameter_value THEN NULL;
    END;
    PERFORM aureka_quality_v1.replace_aggregate_snapshot(30,2027,true,'{"counts":[],"reporting":[]}');
    IF EXISTS (SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2027)
       OR EXISTS (SELECT 1 FROM aureka_quality_v1.reporting_status WHERE room_id=30 AND profile_year=2027)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=31 AND profile_year=2027 AND total=10)
       OR NOT EXISTS (SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2026 AND total=11)
    THEN RAISE EXCEPTION 'scoped empty snapshot or isolation failed'; END IF;
    IF has_function_privilege('aureka_quality_ci_reader','aureka_quality_v1.replace_aggregate_snapshot(bigint,integer,boolean,jsonb)','EXECUTE')
       OR has_table_privilege('aureka_quality_ci_reader','aureka_quality_v1.month_count','INSERT,UPDATE,DELETE')
    THEN RAISE EXCEPTION 'runtime reader can write'; END IF;
END $$;
ROLLBACK;
