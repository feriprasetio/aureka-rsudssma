-- Synthetic backup boundary; never run against a hospital database.
DO $$
BEGIN
    IF current_database() <> 'aureka_ci' OR current_user <> 'postgres'
    THEN RAISE EXCEPTION 'disposable CI only'; END IF;
END $$;
CREATE ROLE aureka_quality_restore_ci LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB;
GRANT aureka_quality_snapshot_importer TO aureka_quality_restore_ci;
SET SESSION AUTHORIZATION aureka_quality_restore_ci;
SELECT aureka_quality_v1.apply_aggregate_manifest(
    '00000000-0000-4000-8000-000000000401',30,2027,1,repeat('a',40),
    '2020-01-01T00:00:00Z',true,
    '{"counts":[{"room_id":30,"month":2,"measurement_grain":"daily","total":7}],"reporting":[{"room_id":30,"month":2,"total":6,"latest_report_at":"2027-02-15T01:00:00Z","latest_period":"2027-02-14"}]}'::jsonb
);
RESET SESSION AUTHORIZATION;
