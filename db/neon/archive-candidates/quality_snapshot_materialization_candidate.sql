-- Candidate offline materialization only. Do not apply to production.
-- Caller must independently establish provenance, completeness and freshness.
BEGIN;
CREATE FUNCTION aureka_quality_v1.replace_aggregate_snapshot(
    p_room bigint, p_year integer, p_complete boolean, p_snapshot jsonb
) RETURNS void
LANGUAGE plpgsql SECURITY INVOKER
SET search_path = pg_catalog
AS $$
BEGIN
    IF p_room IS NULL OR p_room NOT BETWEEN 1 AND 9007199254740991
       OR p_year IS NULL OR p_year NOT BETWEEN 2000 AND 2100
       OR p_complete IS DISTINCT FROM true
       OR jsonb_typeof(p_snapshot) IS DISTINCT FROM 'object'
       OR (p_snapshot - ARRAY['counts','reporting']) <> '{}'::jsonb
       OR jsonb_typeof(p_snapshot->'counts') IS DISTINCT FROM 'array'
       OR jsonb_typeof(p_snapshot->'reporting') IS DISTINCT FROM 'array'
    THEN RAISE EXCEPTION 'invalid or incomplete snapshot' USING ERRCODE='22023'; END IF;
    IF jsonb_array_length(p_snapshot->'counts') > 10000
       OR jsonb_array_length(p_snapshot->'reporting') > 12
    THEN RAISE EXCEPTION 'snapshot exceeds bounds' USING ERRCODE='22023'; END IF;
    IF EXISTS (
        SELECT 1 FROM jsonb_array_elements(p_snapshot->'counts') e
        WHERE jsonb_typeof(e) IS DISTINCT FROM 'object'
           OR (e - ARRAY['room_id','month','measurement_grain','total']) <> '{}'::jsonb
           OR jsonb_typeof(e->'room_id') IS DISTINCT FROM 'number'
           OR jsonb_typeof(e->'month') IS DISTINCT FROM 'number'
           OR jsonb_typeof(e->'measurement_grain') IS DISTINCT FROM 'string'
           OR jsonb_typeof(e->'total') IS DISTINCT FROM 'number'
    ) OR EXISTS (
        SELECT 1 FROM jsonb_array_elements(p_snapshot->'reporting') e
        WHERE jsonb_typeof(e) IS DISTINCT FROM 'object'
           OR (e - ARRAY['room_id','month','total','latest_report_at','latest_period']) <> '{}'::jsonb
           OR jsonb_typeof(e->'room_id') IS DISTINCT FROM 'number'
           OR jsonb_typeof(e->'month') IS DISTINCT FROM 'number'
           OR jsonb_typeof(e->'total') IS DISTINCT FROM 'number'
           OR COALESCE(jsonb_typeof(e->'latest_report_at'),'missing') NOT IN ('string','null')
           OR jsonb_typeof(e->'latest_period') IS DISTINCT FROM 'string'
    ) THEN RAISE EXCEPTION 'invalid or lossy aggregate fields' USING ERRCODE='22023'; END IF;
    IF EXISTS (
        SELECT 1 FROM jsonb_to_recordset(p_snapshot->'counts')
          AS r(room_id bigint, month smallint, measurement_grain text,total bigint)
        WHERE room_id IS DISTINCT FROM p_room OR month NOT BETWEEN 1 AND 12
           OR octet_length(measurement_grain) NOT BETWEEN 1 AND 64
           OR total NOT BETWEEN 1 AND 9007199254740991
    ) OR EXISTS (
        SELECT 1 FROM jsonb_to_recordset(p_snapshot->'reporting')
          AS r(room_id bigint, month smallint,total bigint,latest_report_at timestamptz,latest_period date)
        WHERE room_id IS DISTINCT FROM p_room OR month NOT BETWEEN 1 AND 12
           OR total NOT BETWEEN 1 AND 9007199254740991
           OR NOT isfinite(latest_period)
           OR extract(year FROM latest_period) <> p_year
           OR extract(month FROM latest_period) <> month
    ) THEN RAISE EXCEPTION 'aggregate outside snapshot contract' USING ERRCODE='22023'; END IF;
    -- Serialize candidate writers by canonical unit row; unrelated units remain independent.
    PERFORM 1 FROM public.master_rooms WHERE id=p_room FOR UPDATE;
    IF NOT FOUND THEN RAISE EXCEPTION 'unknown unit' USING ERRCODE='22023'; END IF;
    DELETE FROM aureka_quality_v1.month_count WHERE room_id=p_room AND profile_year=p_year;
    DELETE FROM aureka_quality_v1.reporting_status WHERE room_id=p_room AND profile_year=p_year;
    INSERT INTO aureka_quality_v1.month_count(room_id,profile_year,month,measurement_grain,total)
    SELECT room_id,p_year,month,measurement_grain,total
    FROM jsonb_to_recordset(p_snapshot->'counts')
      AS r(room_id bigint,month smallint,measurement_grain text,total bigint);
    INSERT INTO aureka_quality_v1.reporting_status(room_id,profile_year,month,total,latest_report_at,latest_period)
    SELECT room_id,p_year,month,total,latest_report_at,latest_period
    FROM jsonb_to_recordset(p_snapshot->'reporting')
      AS r(room_id bigint,month smallint,total bigint,latest_report_at timestamptz,latest_period date);
END;
$$;
REVOKE ALL ON FUNCTION aureka_quality_v1.replace_aggregate_snapshot(bigint,integer,boolean,jsonb) FROM PUBLIC;
COMMIT;
