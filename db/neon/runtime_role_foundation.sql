-- Applied and verified on Neon production 2026-12-11.
-- Identity foundation only. This creates no password, login, grants,
-- membership, policies or Hyperdrive binding. Existing roles are not changed.
-- Production activation requires role-specific access policies and verification.
BEGIN;
SELECT pg_advisory_xact_lock(hashtextextended('aureka.native.runtime.role.foundation',0));
DO $roles$
DECLARE name text; existing record;
BEGIN
 FOREACH name IN ARRAY ARRAY['aureka_native_auth_runtime','aureka_native_quality_runtime','aureka_nara_runtime','aureka_calculator_runtime','aureka_public_feed_runtime','aureka_document_ingest_runtime'] LOOP
  SELECT rolname,rolsuper,rolcreaterole,rolcreatedb,rolreplication,rolbypassrls INTO existing FROM pg_roles WHERE rolname=name;
  IF NOT FOUND THEN
    EXECUTE format('CREATE ROLE %I NOLOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS',name);
  ELSIF existing.rolsuper OR existing.rolcreaterole OR existing.rolcreatedb OR existing.rolreplication OR existing.rolbypassrls THEN
    RAISE EXCEPTION 'Unsafe existing role %',name;
  END IF;
 END LOOP;
END $roles$;
COMMIT;
-- Readback: 6 roles, zero login-enabled, zero elevated roles.
-- Reference seed transaction: 38 master_rooms, 8 app_roles,
-- 21 permissions, 147 role_permissions without updated_by.
-- Source/target row equality verified with EXCEPT ALL in both directions.
-- Five source permission records with updated_by are deferred pending
-- identity migration. No attribution discarded. Room identity sequence
-- restarted after the highest imported room id.
-- No clinical records, authentication credentials, or source users copied.
-- Catalog snapshot: 145 tables with forced RLS, 305 foreign keys,
-- zero runtime RLS policies. Not a production readiness certificate.
