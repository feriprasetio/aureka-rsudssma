-- Synthetic PostgreSQL only. No production credentials or records.
BEGIN;
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema='aureka_system' AND table_name='user_profiles'
          AND column_name='must_change_password_at'
          AND data_type='timestamp with time zone'
          AND is_nullable='YES' AND column_default IS NULL
    ) THEN RAISE EXCEPTION 'rotation metadata column mismatch'; END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
        WHERE n.nspname='aureka_system' AND c.relname='user_profiles'
          AND c.relrowsecurity AND c.relforcerowsecurity
    ) THEN RAISE EXCEPTION 'RLS weakened'; END IF;
END $$;
INSERT INTO aureka_auth.auth_users(id,email)
VALUES ('00000000-0000-4000-8000-000000000001','synthetic@example.invalid');
INSERT INTO aureka_system.user_profiles(user_id,full_name)
VALUES ('00000000-0000-4000-8000-000000000001','Synthetic');
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM aureka_system.user_profiles
        WHERE user_id='00000000-0000-4000-8000-000000000001'
        AND must_change_password IS TRUE AND must_change_password_at IS NULL
    ) THEN RAISE EXCEPTION 'fail-closed password default changed'; END IF;
END $$;
UPDATE aureka_system.user_profiles
SET must_change_password_at='2026-01-01T01:02:03+07:00'::timestamptz
WHERE user_id='00000000-0000-4000-8000-000000000001';
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM aureka_system.user_profiles
        WHERE user_id='00000000-0000-4000-8000-000000000001'
        AND must_change_password_at='2025-12-31T18:02:03Z'::timestamptz
        AND must_change_password
    ) THEN RAISE EXCEPTION 'rotation timestamp roundtrip failed'; END IF;
END $$;
CREATE ROLE rotation_ci_denied NOLOGIN NOSUPERUSER NOBYPASSRLS;
DO $$
BEGIN
    IF has_schema_privilege('rotation_ci_denied','aureka_system','USAGE')
        OR has_table_privilege('rotation_ci_denied','aureka_system.user_profiles','SELECT,INSERT,UPDATE,DELETE')
        OR has_column_privilege('rotation_ci_denied','aureka_system.user_profiles','must_change_password_at','SELECT,INSERT,UPDATE,REFERENCES')
    THEN RAISE EXCEPTION 'unexpected rotation metadata privilege'; END IF;
END $$;
ROLLBACK;
