-- Read-only target preflight. Required runtime identities must already exist and be disabled.
WITH required(role_name) AS (VALUES
 ('aureka_native_auth_runtime'), ('aureka_native_quality_runtime'), ('aureka_nara_runtime'),
 ('aureka_calculator_runtime'), ('aureka_public_feed_runtime'), ('aureka_document_ingest_runtime'),
 ('aureka_pmkp_report_runtime'), ('aureka_nara_report_runtime')
)
SELECT current_database()='neondb'
 AND current_user='neondb_owner'
 AND d.datdba=(SELECT oid FROM pg_catalog.pg_roles WHERE rolname=current_user)
 AND NOT EXISTS (
  SELECT FROM required x
  LEFT JOIN pg_catalog.pg_roles r ON r.rolname=x.role_name
  WHERE r.oid IS NULL OR r.rolcanlogin OR r.rolsuper OR r.rolbypassrls OR r.rolcreaterole
   OR r.rolcreatedb OR r.rolreplication
   OR EXISTS (
    SELECT FROM pg_catalog.pg_auth_members m
    WHERE m.member=r.oid OR (m.roleid=r.oid AND m.member<>d.datdba)
   )
 )
 AND NOT EXISTS (
  SELECT FROM pg_catalog.pg_roles r
  WHERE r.rolname IN ('aureka_managed_auth_runtime','aureka_worksheet_runtime','aureka_episode_runtime','aureka_episode_writer')
  AND (r.rolcanlogin OR r.rolsuper OR r.rolbypassrls OR r.rolcreaterole
   OR r.rolcreatedb OR r.rolreplication
   OR EXISTS (SELECT FROM pg_catalog.pg_auth_members m
    WHERE m.member=r.oid OR (m.roleid=r.oid AND m.member<>d.datdba)))
 )
 AND NOT EXISTS (
  SELECT FROM pg_catalog.pg_roles r
  CROSS JOIN pg_catalog.pg_class c
  JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace
  WHERE r.rolname IN ('aureka_runtime','aureka_readiness_runtime')
   AND c.relkind IN ('r','p')
   AND (left(n.nspname,7)='aureka_' OR n.nspname IN ('public','nara_legacy_reconciliation'))
   AND (
    (n.nspname<>'aureka_probe' AND has_any_column_privilege(r.oid,c.oid,'SELECT'))
    OR has_table_privilege(r.oid,c.oid,'INSERT,UPDATE,DELETE,TRUNCATE')
    OR has_any_column_privilege(r.oid,c.oid,'INSERT,UPDATE')
   )
 )
FROM pg_catalog.pg_database d
WHERE d.datname=current_database()
