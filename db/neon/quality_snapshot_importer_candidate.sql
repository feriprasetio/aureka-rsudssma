-- Offline candidate only. Do not apply to production before approval.
-- Keep the callable entry point and the privileged execution identity separate.
BEGIN;
CREATE ROLE aureka_quality_snapshot_executor NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
CREATE ROLE aureka_quality_snapshot_importer NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;

GRANT USAGE ON SCHEMA public,aureka_quality_v1 TO aureka_quality_snapshot_executor;
GRANT USAGE ON SCHEMA aureka_quality_v1 TO aureka_quality_snapshot_importer;
-- The UPDATE column grant is required for SELECT FOR UPDATE. RLS prohibits any row change.
GRANT SELECT(id),UPDATE(id) ON public.master_rooms TO aureka_quality_snapshot_executor;
CREATE POLICY snapshot_executor_room_read ON public.master_rooms
    FOR SELECT TO aureka_quality_snapshot_executor USING (true);
CREATE POLICY snapshot_executor_room_lock ON public.master_rooms
    FOR UPDATE TO aureka_quality_snapshot_executor USING (true) WITH CHECK (false);

GRANT SELECT,INSERT,DELETE ON aureka_quality_v1.month_count,
    aureka_quality_v1.reporting_status TO aureka_quality_snapshot_executor;
CREATE POLICY snapshot_executor_counts_read ON aureka_quality_v1.month_count
    FOR SELECT TO aureka_quality_snapshot_executor USING (true);
CREATE POLICY snapshot_executor_counts_delete ON aureka_quality_v1.month_count
    FOR DELETE TO aureka_quality_snapshot_executor USING (true);
CREATE POLICY snapshot_executor_counts_insert ON aureka_quality_v1.month_count
    FOR INSERT TO aureka_quality_snapshot_executor WITH CHECK (true);
CREATE POLICY snapshot_executor_reporting_read ON aureka_quality_v1.reporting_status
    FOR SELECT TO aureka_quality_snapshot_executor USING (true);
CREATE POLICY snapshot_executor_reporting_delete ON aureka_quality_v1.reporting_status
    FOR DELETE TO aureka_quality_snapshot_executor USING (true);
CREATE POLICY snapshot_executor_reporting_insert ON aureka_quality_v1.reporting_status
    FOR INSERT TO aureka_quality_snapshot_executor WITH CHECK (true);

GRANT SELECT,INSERT ON aureka_quality_v1.aggregate_snapshot_manifest TO aureka_quality_snapshot_executor;
CREATE POLICY snapshot_executor_manifest_read ON aureka_quality_v1.aggregate_snapshot_manifest
    FOR SELECT TO aureka_quality_snapshot_executor USING (true);
CREATE POLICY snapshot_executor_manifest_insert ON aureka_quality_v1.aggregate_snapshot_manifest
    FOR INSERT TO aureka_quality_snapshot_executor WITH CHECK (true);

GRANT EXECUTE ON FUNCTION aureka_quality_v1.replace_aggregate_snapshot(bigint,integer,boolean,jsonb)
    TO aureka_quality_snapshot_executor;

-- Change only the manifest entry point to SECURITY DEFINER. Explicitly pin
-- search_path = pg_catalog, pg_temp and row_security = on.
-- Both aureka_quality_snapshot_executor (NOINHERIT) and aureka_pmkp_report_runtime
-- (NOINHERIT) are non-inheriting least-privilege roles; future narrowing may bind
-- session GUCs app.snapshot_room and app.snapshot_year inside apply_aggregate_manifest.
GRANT CREATE ON SCHEMA aureka_quality_v1 TO aureka_quality_snapshot_executor;
ALTER FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)
    OWNER TO aureka_quality_snapshot_executor;
REVOKE CREATE ON SCHEMA aureka_quality_v1 FROM aureka_quality_snapshot_executor;
ALTER FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)
    SECURITY DEFINER;
ALTER FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)
    SET search_path = pg_catalog, pg_temp;
ALTER FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)
    SET row_security = on;
REVOKE ALL ON FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_quality_v1.apply_aggregate_manifest(uuid,bigint,integer,bigint,text,timestamptz,boolean,jsonb)
    TO aureka_quality_snapshot_importer;
COMMIT;
