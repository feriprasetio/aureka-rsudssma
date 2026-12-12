-- Read-only assertions after applying the session schema in a disposable
-- PostgreSQL database. No accounts or session records are inserted.
DO $assert$
DECLARE
    runtime text := 'aureka_managed_auth_runtime';
    sessions text := 'aureka_auth.firebase_workspace_sessions';
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_class
        WHERE oid = to_regclass(sessions) AND relrowsecurity AND relforcerowsecurity
    ) THEN
        RAISE EXCEPTION 'Firebase session table must enforce RLS';
    END IF;
    IF (SELECT count(*) FROM pg_policies
        WHERE schemaname = 'aureka_auth' AND tablename = 'firebase_workspace_sessions'
          AND roles = ARRAY[runtime::name] AND cmd IN ('SELECT','INSERT','UPDATE')) <> 3 THEN
        RAISE EXCEPTION 'Firebase session policies do not match the dedicated role';
    END IF;
    IF NOT has_column_privilege(runtime, sessions, 'revoked_at', 'UPDATE')
        OR NOT has_column_privilege(runtime, sessions, 'digest', 'INSERT')
        OR has_column_privilege(runtime, sessions, 'expires_at', 'UPDATE')
        OR has_column_privilege(runtime, sessions, 'issuer', 'UPDATE')
        OR has_table_privilege(runtime, sessions, 'DELETE')
        OR has_table_privilege(runtime, sessions, 'TRUNCATE')
        OR has_column_privilege(runtime, 'aureka_auth.auth_users', 'password_hash', 'SELECT')
        OR has_column_privilege(runtime, 'aureka_auth.sessions', 'refresh_digest', 'SELECT')
    THEN
        RAISE EXCEPTION 'Firebase runtime grants are unsafe or incomplete';
    END IF;
END;
$assert$;
