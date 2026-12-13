-- Synthetic only. Never run against clinical or real identity data.
DO $$
DECLARE name text;
BEGIN
 IF current_database() <> 'aureka_synthetic' THEN RAISE EXCEPTION 'Synthetic database required'; END IF;
 FOREACH name IN ARRAY ARRAY['aureka_native_auth_runtime','aureka_native_quality_runtime','aureka_nara_runtime','aureka_calculator_runtime','aureka_document_ingest_runtime'] LOOP
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname=name) THEN
   EXECUTE format('CREATE ROLE %I NOLOGIN NOSUPERUSER NOCREATEROLE NOCREATEDB NOREPLICATION NOBYPASSRLS',name);
  END IF;
 END LOOP;
END $$;
\ir ../neon/managed_google_access_sessions_candidate.sql
BEGIN;
INSERT INTO aureka_auth.auth_users(id) VALUES ('00000000-0000-4000-8000-000000000081'),('00000000-0000-4000-8000-000000000082');
INSERT INTO aureka_system.app_roles(id,code,name) VALUES ('00000000-0000-4000-8000-000000000083','ADMIN','Synthetic Admin');
INSERT INTO aureka_system.user_profiles(user_id,full_name,role_id,must_change_password) VALUES
 ('00000000-0000-4000-8000-000000000081','Synthetic A','00000000-0000-4000-8000-000000000083',false),
 ('00000000-0000-4000-8000-000000000082','Synthetic B','00000000-0000-4000-8000-000000000083',false);
INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
 ('https://fixture.example.invalid','fixture-81','00000000-0000-4000-8000-000000000081'),
 ('https://fixture.example.invalid','fixture-82','00000000-0000-4000-8000-000000000082');
SET LOCAL ROLE aureka_managed_auth_runtime;
SELECT set_config('app.managed_issuer','https://fixture.example.invalid',true),set_config('app.managed_subject','fixture-81',true);
INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at,provider_issuer,provider_subject)
 VALUES('00000000-0000-4000-8000-000000000081',decode(repeat('a',64),'hex'),statement_timestamp()+interval '4 minutes','https://fixture.example.invalid','fixture-81');
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.access_sessions) THEN RAISE EXCEPTION 'Unscoped read'; END IF;
 BEGIN
  INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at,provider_issuer,provider_subject)
   VALUES('00000000-0000-4000-8000-000000000082',decode(repeat('b',64),'hex'),statement_timestamp()+interval '4 minutes','https://fixture.example.invalid','fixture-82');
  RAISE EXCEPTION 'Cross-subject session allowed';
 EXCEPTION WHEN insufficient_privilege THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at,provider_issuer,provider_subject)
   VALUES('00000000-0000-4000-8000-000000000081',decode(repeat('b',64),'hex'),statement_timestamp()+interval '6 minutes','https://fixture.example.invalid','fixture-81');
  RAISE EXCEPTION 'Oversized TTL allowed';
 EXCEPTION WHEN insufficient_privilege THEN NULL;
 END;
END $$;
SELECT set_config('app.current_access_digest',repeat('a',64),true);
DO $$ BEGIN
 IF (SELECT count(user_id) FROM aureka_auth.access_sessions WHERE revoked_at IS NULL)<>1 THEN RAISE EXCEPTION 'Valid session unavailable'; END IF;
END $$;
UPDATE aureka_auth.access_sessions SET revoked_at=statement_timestamp() WHERE token_digest=decode(repeat('a',64),'hex');
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.access_sessions WHERE revoked_at IS NULL) THEN RAISE EXCEPTION 'Logout failed'; END IF;
END $$;
INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at,provider_issuer,provider_subject)
 VALUES('00000000-0000-4000-8000-000000000081',decode(repeat('c',64),'hex'),statement_timestamp()+interval '4 minutes','https://fixture.example.invalid','fixture-81');
RESET ROLE;
GRANT USAGE ON SCHEMA aureka_auth TO aureka_native_quality_runtime;
GRANT SELECT (user_id,token_digest,revoked_at) ON aureka_auth.access_sessions TO aureka_native_quality_runtime;
CREATE POLICY synthetic_digest_reader ON aureka_auth.access_sessions FOR SELECT TO aureka_native_quality_runtime
 USING (token_digest=decode(current_setting('app.current_access_digest',true),'hex') AND revoked_at IS NULL);
SET LOCAL ROLE aureka_native_quality_runtime;
SELECT set_config('app.current_access_digest',repeat('c',64),true);
DO $$ BEGIN
 IF (SELECT count(user_id) FROM aureka_auth.access_sessions)<>1 THEN RAISE EXCEPTION 'Opaque consumer cannot resolve valid session'; END IF;
END $$;
RESET ROLE;
UPDATE aureka_auth.external_identity_links SET disabled_at=statement_timestamp() WHERE subject='fixture-81';
SET LOCAL ROLE aureka_native_quality_runtime;
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.access_sessions) THEN RAISE EXCEPTION 'Disabled identity retained consumer access'; END IF;
END $$;
RESET ROLE;
ROLLBACK;
