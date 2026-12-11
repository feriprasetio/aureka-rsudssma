-- Disposable PostgreSQL rehearsal only; never run with operational data.
BEGIN;
DO $$
BEGIN
 IF current_database() <> 'aureka_synthetic' THEN
  RAISE EXCEPTION 'Synthetic fixture database required';
 END IF;
 IF NOT EXISTS (
  SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
  WHERE n.nspname='aureka_auth' AND c.relname='external_identity_links'
    AND c.relrowsecurity AND c.relforcerowsecurity
 ) THEN RAISE EXCEPTION 'Forced RLS missing'; END IF;
 IF EXISTS (SELECT 1 FROM pg_policies WHERE schemaname='aureka_auth'
            AND tablename='external_identity_links') THEN
  RAISE EXCEPTION 'Unexpected runtime policy';
 END IF;
END $$;
INSERT INTO aureka_auth.auth_users(id) VALUES
 ('00000000-0000-4000-8000-000000000001'),
 ('00000000-0000-4000-8000-000000000002');
INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
 ('https://identity.example.invalid/auth','fixture-subject-1','00000000-0000-4000-8000-000000000001');
DO $$
BEGIN
 BEGIN
  INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
   ('https://identity.example.invalid/auth','fixture-subject-1','00000000-0000-4000-8000-000000000002');
  RAISE EXCEPTION 'Duplicate external identity unexpectedly accepted';
 EXCEPTION WHEN unique_violation THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
   ('https://identity.example.invalid/auth','fixture-subject-2','00000000-0000-4000-8000-000000000001');
  RAISE EXCEPTION 'Multiple links to same local user unexpectedly accepted';
 EXCEPTION WHEN unique_violation THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
   ('http://identity.example.invalid/auth','fixture-subject-3','00000000-0000-4000-8000-000000000002');
  RAISE EXCEPTION 'Insecure issuer unexpectedly accepted';
 EXCEPTION WHEN check_violation THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
   ('https://identity.example.invalid/auth','fixture-subject-4','00000000-0000-4000-8000-000000000003');
  RAISE EXCEPTION 'Missing local user unexpectedly accepted';
 EXCEPTION WHEN foreign_key_violation THEN NULL;
 END;
 BEGIN
  DELETE FROM aureka_auth.auth_users WHERE id='00000000-0000-4000-8000-000000000001';
  RAISE EXCEPTION 'Deletion of linked identity unexpectedly accepted';
 EXCEPTION WHEN restrict_violation OR foreign_key_violation THEN NULL;
 END;
END $$;
CREATE ROLE aureka_managed_auth_fixture NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
GRANT USAGE ON SCHEMA aureka_auth TO aureka_managed_auth_fixture;
GRANT SELECT ON aureka_auth.external_identity_links TO aureka_managed_auth_fixture;
SET LOCAL ROLE aureka_managed_auth_fixture;
DO $$
BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.external_identity_links) THEN
  RAISE EXCEPTION 'Unconfigured runtime read identity link despite default-deny RLS';
 END IF;
 BEGIN
  INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
   ('https://identity.example.invalid/auth','fixture-subject-5','00000000-0000-4000-8000-000000000002');
  RAISE EXCEPTION 'Unconfigured runtime wrote identity link';
 EXCEPTION WHEN insufficient_privilege THEN NULL;
 END;
END $$;
RESET ROLE;
ROLLBACK;
