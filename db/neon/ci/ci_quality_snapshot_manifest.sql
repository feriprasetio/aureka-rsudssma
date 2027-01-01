BEGIN;
DO $$
BEGIN
    IF current_database()<>'aureka_ci' OR NOT EXISTS(
        SELECT 1 FROM pg_roles WHERE rolname=current_user AND rolsuper
    ) THEN RAISE EXCEPTION 'disposable CI only'; END IF;
END $$;
DO $$
DECLARE
    revision text := repeat('a',40);
    first_id uuid := '00000000-0000-4000-8000-000000000101';
    second_id uuid := '00000000-0000-4000-8000-000000000102';
    other_id uuid := '00000000-0000-4000-8000-000000000103';
    first_payload jsonb := '{"counts":[{"room_id":30,"month":2,"measurement_grain":"daily","total":7}],"reporting":[]}';
    second_payload jsonb := jsonb_set(first_payload,'{counts,0,total}','9');
    stamp timestamptz := transaction_timestamp()-interval '2 days';
    result text;
    i integer;
BEGIN
    result := aureka_quality_v1.apply_aggregate_manifest(first_id,30,2027,1,revision,stamp,true,first_payload);
    IF result<>'applied' THEN RAISE EXCEPTION 'first import failed'; END IF;
    result := aureka_quality_v1.apply_aggregate_manifest(second_id,30,2027,2,revision,stamp+interval '1 day',true,second_payload);
    IF result<>'applied' THEN RAISE EXCEPTION 'second import failed'; END IF;
    result := aureka_quality_v1.apply_aggregate_manifest(first_id,30,2027,1,revision,stamp,true,first_payload);
    IF result<>'already_applied' THEN RAISE EXCEPTION 'replay not idempotent'; END IF;
    FOR i IN 1..6 LOOP
        BEGIN
            CASE i
            WHEN 1 THEN PERFORM aureka_quality_v1.apply_aggregate_manifest(first_id,30,2027,1,revision,stamp,true,second_payload);
            WHEN 2 THEN PERFORM aureka_quality_v1.apply_aggregate_manifest(other_id,30,2027,1,revision,stamp,true,first_payload);
            WHEN 3 THEN PERFORM aureka_quality_v1.apply_aggregate_manifest(other_id,30,2027,4,revision,stamp+interval '36 hours',true,first_payload);
            WHEN 4 THEN PERFORM aureka_quality_v1.apply_aggregate_manifest(other_id,30,2027,3,revision,stamp,true,first_payload);
            WHEN 5 THEN PERFORM aureka_quality_v1.apply_aggregate_manifest(other_id,30,2027,3,revision,stamp+interval '36 hours',false,first_payload);
            ELSE PERFORM aureka_quality_v1.apply_aggregate_manifest(other_id,30,2027,3,revision,stamp+interval '36 hours',true,jsonb_set(first_payload,'{counts,0,room_id}','31'));
            END CASE;
            RAISE EXCEPTION 'bad manifest accepted: %',i;
        EXCEPTION WHEN invalid_parameter_value THEN NULL;
        END;
    END LOOP;
    IF (SELECT count(*) FROM aureka_quality_v1.aggregate_snapshot_manifest)<>2
       OR NOT EXISTS(SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=30 AND profile_year=2027 AND month=2 AND total=9)
       OR NOT EXISTS(SELECT 1 FROM aureka_quality_v1.month_count WHERE room_id=31 AND profile_year=2027 AND total=10)
       OR EXISTS(SELECT 1 FROM aureka_quality_v1.aggregate_snapshot_manifest WHERE batch_id=other_id)
    THEN RAISE EXCEPTION 'replay or rejected batch mutated state'; END IF;
    IF has_table_privilege('aureka_quality_ci_reader','aureka_quality_v1.aggregate_snapshot_manifest','SELECT,INSERT,UPDATE,DELETE')
       OR has_function_privilege('aureka_quality_ci_reader','aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)','EXECUTE')
    THEN RAISE EXCEPTION 'reader has manifest access'; END IF;
END $$;
ROLLBACK;
