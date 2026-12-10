-- Catalog-only observation; never reads application rows. Scope excludes managed platform schemas.
-- Digests are change detectors within a PostgreSQL major and fixed search_path, not parity proof.
WITH scoped AS (
    SELECT oid, nspname FROM pg_catalog.pg_namespace
    WHERE nspname = 'public' OR nspname = 'nara_legacy_reconciliation'
       OR nspname LIKE 'aureka\_%' ESCAPE '\'
), rel AS (
    SELECT c.*, s.nspname FROM pg_catalog.pg_class c JOIN scoped s ON s.oid=c.relnamespace
    WHERE c.relkind IN ('r','p','v','m','S')
), obj AS (
    SELECT 'schema' AS kind, nspname::text AS identity, jsonb_build_array(nspname) AS definition FROM scoped
    UNION ALL
    SELECT 'table', format('%I.%I',nspname,relname), jsonb_build_array(relkind,relrowsecurity,relforcerowsecurity,relpersistence)
    FROM rel WHERE relkind IN ('r','p')
    UNION ALL
    SELECT 'column', format('%I.%I.%I',r.nspname,r.relname,a.attname),
           jsonb_build_array(a.attnum,format_type(a.atttypid,a.atttypmod),a.attnotnull,a.attidentity,a.attgenerated,pg_get_expr(d.adbin,d.adrelid))
    FROM rel r JOIN pg_catalog.pg_attribute a ON a.attrelid=r.oid AND a.attnum>0 AND NOT a.attisdropped
    LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid=r.oid AND d.adnum=a.attnum WHERE r.relkind IN ('r','p')
    UNION ALL
    SELECT 'constraint', format('%I.%I.%I',r.nspname,r.relname,c.conname), jsonb_build_array(pg_get_constraintdef(c.oid),c.convalidated,c.condeferrable,c.condeferred)
    FROM rel r JOIN pg_catalog.pg_constraint c ON c.conrelid=r.oid
    UNION ALL
    SELECT 'index', format('%I.%I',r.nspname,i.relname), jsonb_build_array(pg_get_indexdef(i.oid),x.indisvalid,x.indisready)
    FROM rel r JOIN pg_catalog.pg_index x ON x.indrelid=r.oid JOIN pg_catalog.pg_class i ON i.oid=x.indexrelid
    UNION ALL
    SELECT 'policy', format('%I.%I.%I',r.nspname,r.relname,p.polname),
           jsonb_build_array(p.polcmd,p.polpermissive,
             (SELECT jsonb_agg(CASE WHEN role_oid=0 THEN 'PUBLIC' ELSE pg_get_userbyid(role_oid)::text END ORDER BY CASE WHEN role_oid=0 THEN 'PUBLIC' ELSE pg_get_userbyid(role_oid)::text END COLLATE "C") FROM unnest(p.polroles) AS u(role_oid)),
             pg_get_expr(p.polqual,p.polrelid),pg_get_expr(p.polwithcheck,p.polrelid))
    FROM rel r JOIN pg_catalog.pg_policy p ON p.polrelid=r.oid
    UNION ALL
    SELECT 'trigger', format('%I.%I.%I',r.nspname,r.relname,t.tgname), jsonb_build_array(pg_get_triggerdef(t.oid),t.tgenabled)
    FROM rel r JOIN pg_catalog.pg_trigger t ON t.tgrelid=r.oid WHERE NOT t.tgisinternal
    UNION ALL
    SELECT 'view', format('%I.%I',nspname,relname), jsonb_build_array(relkind,pg_get_viewdef(oid),reloptions) FROM rel WHERE relkind IN ('v','m')
    UNION ALL
    SELECT 'sequence', format('%I.%I',r.nspname,r.relname), jsonb_build_array(format_type(s.seqtypid,NULL),s.seqstart,s.seqincrement,s.seqmax,s.seqmin,s.seqcache,s.seqcycle)
    FROM rel r JOIN pg_catalog.pg_sequence s ON s.seqrelid=r.oid
    UNION ALL
    SELECT 'routine', format('%I.%I(%s)',s.nspname,p.proname,pg_get_function_identity_arguments(p.oid)),
           jsonb_build_array(p.prokind,p.prosecdef,p.provolatile,p.proleakproof,p.proisstrict,p.proparallel,p.proconfig,
             CASE WHEN p.prokind IN ('f','p','w') THEN pg_get_functiondef(p.oid) ELSE p.prosrc END)
    FROM scoped s JOIN pg_catalog.pg_proc p ON p.pronamespace=s.oid
), kinds(kind) AS (VALUES ('schema'),('table'),('column'),('constraint'),('index'),('policy'),('trigger'),('view'),('sequence'),('routine'))
SELECT k.kind, count(o.identity)::integer AS object_count,
       md5(COALESCE(string_agg(md5(jsonb_build_array(o.identity,o.definition)::text),'' ORDER BY o.identity COLLATE "C") FILTER (WHERE o.identity IS NOT NULL),'')) AS fingerprint,
       count(*) FILTER (WHERE o.kind='table' AND o.definition->>1='true')::integer AS rls_tables
FROM kinds k LEFT JOIN obj o USING(kind)
GROUP BY k.kind ORDER BY k.kind COLLATE "C";
