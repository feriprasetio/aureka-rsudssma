-- Offline candidate only; requires separately authorized provenance and importer.
BEGIN;
CREATE TABLE aureka_quality_v1.aggregate_snapshot_manifest (
    batch_id uuid PRIMARY KEY CHECK (batch_id <> '00000000-0000-0000-0000-000000000000'),
    room_id bigint NOT NULL REFERENCES public.master_rooms(id),
    profile_year integer NOT NULL CHECK (profile_year BETWEEN 2000 AND 2100),
    generation bigint NOT NULL CHECK (generation > 0),
    source_revision text NOT NULL CHECK (source_revision ~ '^[0-9a-f]{40}$'),
    source_snapshot_at timestamptz NOT NULL CHECK (isfinite(source_snapshot_at)),
    payload_sha256 bytea NOT NULL CHECK (octet_length(payload_sha256)=32),
    applied_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    UNIQUE (room_id,profile_year,generation)
);
REVOKE ALL ON aureka_quality_v1.aggregate_snapshot_manifest FROM PUBLIC;
ALTER TABLE aureka_quality_v1.aggregate_snapshot_manifest ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.aggregate_snapshot_manifest FORCE ROW LEVEL SECURITY;

CREATE FUNCTION aureka_quality_v1.apply_aggregate_manifest(
    p_batch uuid, p_room bigint, p_year integer, p_generation bigint,
    p_revision text, p_snapshot_at timestamptz, p_complete boolean, p_snapshot jsonb
) RETURNS text
LANGUAGE plpgsql SECURITY INVOKER SET search_path=pg_catalog
AS $$
DECLARE
    digest bytea;
    previous aureka_quality_v1.aggregate_snapshot_manifest%ROWTYPE;
    existing aureka_quality_v1.aggregate_snapshot_manifest%ROWTYPE;
BEGIN
    IF p_batch IS NULL OR p_batch='00000000-0000-0000-0000-000000000000'
       OR p_room IS NULL OR p_room NOT BETWEEN 1 AND 9007199254740991
       OR p_year IS NULL OR p_year NOT BETWEEN 2000 AND 2100
       OR p_generation IS NULL OR p_generation < 1
       OR p_revision IS NULL OR p_revision !~ '^[0-9a-f]{40}$'
       OR p_snapshot_at IS NULL OR NOT isfinite(p_snapshot_at)
       OR p_snapshot_at > transaction_timestamp()
       OR p_complete IS DISTINCT FROM true
       OR jsonb_typeof(p_snapshot) IS DISTINCT FROM 'object'
       OR pg_column_size(p_snapshot) > 8388608
    THEN RAISE EXCEPTION 'invalid manifest' USING ERRCODE='22023'; END IF;

    -- A shared canonical room lock serializes cooperating writers, including replacement.
    PERFORM 1 FROM public.master_rooms WHERE id=p_room FOR UPDATE;
    IF NOT FOUND THEN RAISE EXCEPTION 'unknown unit' USING ERRCODE='22023'; END IF;
    digest := sha256(convert_to(p_snapshot::text,'UTF8'));
    SELECT * INTO existing FROM aureka_quality_v1.aggregate_snapshot_manifest WHERE batch_id=p_batch;
    IF FOUND THEN
        IF existing.room_id=p_room AND existing.profile_year=p_year
           AND existing.generation=p_generation AND existing.source_revision=p_revision
           AND existing.source_snapshot_at=p_snapshot_at AND existing.payload_sha256=digest
        THEN RETURN 'already_applied'; END IF;
        RAISE EXCEPTION 'batch identity conflict' USING ERRCODE='22023';
    END IF;
    SELECT * INTO previous FROM aureka_quality_v1.aggregate_snapshot_manifest
        WHERE room_id=p_room AND profile_year=p_year ORDER BY generation DESC LIMIT 1;
    IF FOUND THEN
        IF p_generation <= previous.generation
           OR p_generation - previous.generation <> 1
           OR p_snapshot_at <= previous.source_snapshot_at
        THEN RAISE EXCEPTION 'stale or noncontiguous snapshot' USING ERRCODE='22023'; END IF;
    ELSIF p_generation<>1 THEN
        RAISE EXCEPTION 'first generation must be one' USING ERRCODE='22023';
    END IF;

    PERFORM aureka_quality_v1.replace_aggregate_snapshot(p_room,p_year,true,p_snapshot);
    INSERT INTO aureka_quality_v1.aggregate_snapshot_manifest
        (batch_id,room_id,profile_year,generation,source_revision,source_snapshot_at,payload_sha256)
        VALUES (p_batch,p_room,p_year,p_generation,p_revision,p_snapshot_at,digest);
    RETURN 'applied';
END;
$$;
REVOKE ALL ON FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb) FROM PUBLIC;
COMMIT;
