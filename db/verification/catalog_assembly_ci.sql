-- Structural checks only: no source data or operational grants.
DO $$
DECLARE n integer; bad text;
BEGIN
 IF current_database() <> 'aureka_catalog_ci' THEN
  RAISE EXCEPTION 'Disposable catalog database required';
 END IF;
 SELECT count(*) INTO n FROM pg_class c JOIN pg_namespace s ON s.oid=c.relnamespace
 WHERE c.relkind IN ('r','p') AND s.nspname IN ('aureka_auth','aureka_governance','aureka_patient_safety','aureka_private','aureka_quality','aureka_risk','aureka_system','public','nara_legacy_reconciliation');
 IF n < 140 THEN RAISE EXCEPTION 'Catalog incomplete: % relations',n; END IF;
 SELECT string_agg(format('%I.%I',s.nspname,c.relname),', ' ORDER BY s.nspname,c.relname) INTO bad
 FROM pg_class c JOIN pg_namespace s ON s.oid=c.relnamespace
 WHERE c.relkind IN ('r','p') AND s.nspname IN ('aureka_auth','aureka_governance','aureka_patient_safety','aureka_private','aureka_quality','aureka_risk','aureka_system','public','nara_legacy_reconciliation')
 AND NOT (c.relrowsecurity AND c.relforcerowsecurity);
 IF bad IS NOT NULL THEN RAISE EXCEPTION 'Missing forced RLS: %',bad; END IF;
 IF EXISTS(SELECT 1 FROM pg_policies WHERE schemaname IN ('aureka_auth','aureka_governance','aureka_patient_safety','aureka_private','aureka_quality','aureka_risk','aureka_system','public','nara_legacy_reconciliation')) THEN
  RAISE EXCEPTION 'Unexpected runtime policies in closed structural assembly';
 END IF;
 IF EXISTS(SELECT 1 FROM pg_class c JOIN pg_namespace s ON s.oid=c.relnamespace CROSS JOIN LATERAL aclexplode(coalesce(c.relacl,acldefault('r',c.relowner))) a
 WHERE c.relkind IN ('r','p') AND s.nspname IN ('aureka_auth','aureka_governance','aureka_patient_safety','aureka_private','aureka_quality','aureka_risk','aureka_system','public','nara_legacy_reconciliation') AND a.grantee=0)
 THEN RAISE EXCEPTION 'Unexpected PUBLIC table privileges'; END IF;
END $$;
SELECT s.nspname AS schema_name,count(*) AS tables,count(*) FILTER (WHERE c.relrowsecurity AND c.relforcerowsecurity) AS forced_rls
FROM pg_class c JOIN pg_namespace s ON s.oid=c.relnamespace
WHERE c.relkind IN ('r','p') AND s.nspname IN ('aureka_auth','aureka_governance','aureka_patient_safety','aureka_private','aureka_quality','aureka_risk','aureka_system','public','nara_legacy_reconciliation')
GROUP BY 1 ORDER BY 1;
SELECT count(*) AS foreign_keys FROM pg_constraint WHERE contype='f' AND connamespace IN (SELECT oid FROM pg_namespace WHERE nspname LIKE 'aureka_%' OR nspname IN ('public','nara_legacy_reconciliation'));
SELECT e.extname,s.nspname AS schema_name,e.extversion FROM pg_extension e JOIN pg_namespace s ON s.oid=e.extnamespace WHERE e.extname IN ('vector','pgcrypto') ORDER BY 1;
