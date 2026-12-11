-- Read-only catalog checks; no credentials or row content returned.
SELECT rolname,rolcanlogin,rolsuper,rolbypassrls,rolcreaterole,rolcreatedb,rolreplication
FROM pg_roles WHERE rolname IN ('aureka_readiness_runtime','aureka_native_auth_runtime','aureka_native_quality_runtime','aureka_nara_runtime','aureka_calculator_runtime','aureka_public_feed_runtime','aureka_document_ingest_runtime') ORDER BY 1;
WITH t AS (SELECT c.oid,n.nspname FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE c.relkind IN ('r','p') AND (n.nspname LIKE 'aureka_%' OR n.nspname IN ('public','nara_legacy_reconciliation')))
SELECT count(*) FILTER(WHERE has_table_privilege('aureka_readiness_runtime',oid,'SELECT')) AS readable_tables,
count(*) FILTER(WHERE has_table_privilege('aureka_readiness_runtime',oid,'INSERT,UPDATE,DELETE,TRUNCATE')) AS writable_tables,
count(*) FILTER(WHERE has_any_column_privilege('aureka_readiness_runtime',oid,'SELECT') AND nspname<>'aureka_probe') AS business_column_access
FROM t;
SELECT schemaname,tablename,policyname,roles,cmd FROM pg_policies WHERE schemaname LIKE 'aureka_%' OR schemaname IN ('public','nara_legacy_reconciliation') ORDER BY 1,2,3;
