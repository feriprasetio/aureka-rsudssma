-- Synthetic PostgreSQL only. Verify additive auth schema and fail-closed default.
BEGIN;
DO $$
DECLARE
 n integer;
BEGIN
 IF current_database() <> 'aureka_synthetic' THEN
  RAISE EXCEPTION 'Synthetic fixture database required';
 END IF;
 SELECT count(*) INTO n FROM pg_class c JOIN pg_namespace s ON s.oid=c.relnamespace
 WHERE (s.nspname,c.relname) IN (
 ('aureka_auth','auth_users'),('aureka_auth','sessions'),
 ('aureka_auth','access_sessions'),('aureka_auth','login_rate_windows'),
 ('aureka_auth','native_security_events'),('aureka_system','user_profiles'),
 ('aureka_system','app_roles'),('aureka_system','user_room_assignments'),
 ('public','master_rooms')) AND c.relkind='r' AND c.relrowsecurity AND c.relforcerowsecurity;
 IF n <> 9 THEN RAISE EXCEPTION 'Expected nine forced-RLS identity relations, got %',n; END IF;
 IF NOT EXISTS(SELECT 1 FROM information_schema.columns WHERE table_schema='aureka_system'
 AND table_name='user_profiles' AND column_name='must_change_password_at'
 AND data_type='timestamp with time zone') THEN RAISE EXCEPTION 'Rotation metadata missing'; END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_extension e JOIN pg_namespace s ON s.oid=e.extnamespace
 WHERE e.extname='pgcrypto' AND s.nspname='extensions') THEN RAISE EXCEPTION 'pgcrypto schema mismatch'; END IF;
 IF octet_length(extensions.gen_random_bytes(32)) <> 32
 OR extensions.crypt('synthetic-auth-only',extensions.gen_salt('bf',10)) NOT LIKE '$2a$10$%'
 THEN RAISE EXCEPTION 'Native auth crypto incompatible'; END IF;
 IF EXISTS(SELECT 1 FROM pg_policies WHERE schemaname IN ('aureka_auth','aureka_system'))
 THEN RAISE EXCEPTION 'Unexpected authorization in schema-only rehearsal'; END IF;
END $$;

INSERT INTO aureka_auth.auth_users(id,password_hash) VALUES
 ('00000000-0000-4000-8000-000000000001',extensions.crypt('synthetic-auth-only',extensions.gen_salt('bf',10)));
INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
 VALUES ('00000000-0000-4000-8000-000000000001',sha256(convert_to(repeat('a',64),'UTF8')),now()+interval '15 minutes');
INSERT INTO aureka_auth.login_rate_windows(key_digest,attempts)
 VALUES(sha256(convert_to('synthetic-only','UTF8')),1);
INSERT INTO aureka_auth.native_security_events(actor_id,target_id,event_kind)
 VALUES('00000000-0000-4000-8000-000000000001','00000000-0000-4000-8000-000000000001','password_change');
DO $$
BEGIN
 BEGIN
  UPDATE aureka_auth.native_security_events SET event_kind='admin_password_reset';
  RAISE EXCEPTION 'Security audit update unexpectedly succeeded';
 EXCEPTION WHEN check_violation THEN NULL;
 END;
 BEGIN
  DELETE FROM aureka_auth.native_security_events;
  RAISE EXCEPTION 'Security audit delete unexpectedly succeeded';
 EXCEPTION WHEN check_violation THEN NULL;
 END;
 BEGIN
  TRUNCATE aureka_auth.native_security_events;
  RAISE EXCEPTION 'Security audit truncate unexpectedly succeeded';
 EXCEPTION WHEN check_violation THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
   VALUES('00000000-0000-4000-8000-000000000001',decode('aa','hex'),now()+interval '15 minutes');
  RAISE EXCEPTION 'Invalid token digest unexpectedly accepted';
 EXCEPTION WHEN check_violation THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
   VALUES('00000000-0000-4000-8000-000000000001',sha256(convert_to(repeat('a',64),'UTF8')),now()+interval '15 minutes');
  RAISE EXCEPTION 'Duplicate token digest unexpectedly accepted';
 EXCEPTION WHEN unique_violation THEN NULL;
 END;
END $$;

-- Role is created only in the disposable database and rolled back.
CREATE ROLE aureka_native_auth_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
SET LOCAL ROLE aureka_native_auth_runtime;
DO $$
BEGIN
 BEGIN
  PERFORM id FROM aureka_auth.auth_users;
  RAISE EXCEPTION 'Unconfigured runtime unexpectedly gained read access';
 EXCEPTION WHEN insufficient_privilege THEN NULL;
 END;
 BEGIN
  INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
   VALUES('00000000-0000-4000-8000-000000000001',sha256(convert_to(repeat('b',64),'UTF8')),now()+interval '15 minutes');
  RAISE EXCEPTION 'Unconfigured runtime unexpectedly gained write access';
 EXCEPTION WHEN insufficient_privilege THEN NULL;
 END;
END $$;
RESET ROLE;
ROLLBACK;
