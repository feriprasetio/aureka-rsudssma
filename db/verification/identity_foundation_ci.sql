-- PostgreSQL synthetic CI only; no production credentials.
DO $$
DECLARE n integer;
BEGIN
  SELECT count(*) INTO n FROM pg_class c JOIN pg_namespace s ON s.oid=c.relnamespace
    WHERE c.relkind='r' AND (s.nspname IN ('aureka_auth','aureka_system') OR (s.nspname='public' AND c.relname='master_rooms'))
    AND c.relrowsecurity AND c.relforcerowsecurity;
  IF n <> 6 THEN RAISE EXCEPTION 'identity schema must have 6 forced-RLS tables, found %', n; END IF;
END $$;
CREATE ROLE aureka_ci_probe LOGIN NOBYPASSRLS NOSUPERUSER;
GRANT USAGE ON SCHEMA aureka_probe TO aureka_ci_probe;
GRANT SELECT, INSERT, UPDATE, DELETE ON aureka_probe.unit_probe TO aureka_ci_probe;
SET ROLE aureka_ci_probe;
BEGIN;
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM aureka_probe.unit_probe) THEN RAISE EXCEPTION 'anonymous access'; END IF;
END $$;
SELECT set_config('app.current_unit_id','101',true);
DO $$ BEGIN
  IF (SELECT count(*) FROM aureka_probe.unit_probe) <> 1 OR EXISTS (SELECT 1 FROM aureka_probe.unit_probe WHERE unit_id=202) THEN RAISE EXCEPTION 'unit isolation'; END IF;
  BEGIN
    INSERT INTO aureka_probe.unit_probe VALUES (3,202,'invalid');
    RAISE EXCEPTION 'cross-unit write unexpectedly succeeded';
  EXCEPTION WHEN insufficient_privilege THEN NULL;
  END;
  IF has_schema_privilege(current_user,'aureka_auth','USAGE') OR has_table_privilege(current_user,'public.master_rooms','SELECT') THEN RAISE EXCEPTION 'unexpected identity privileges'; END IF;
END $$;
COMMIT;
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM aureka_probe.unit_probe) THEN RAISE EXCEPTION 'transaction context leaked'; END IF;
END $$;
RESET ROLE;
