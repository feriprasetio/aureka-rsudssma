-- Read-only staging preflight. Run using the actual restricted runtime role.
-- A passing result is necessary, not sufficient; test each policy and grant separately.
BEGIN READ ONLY;
SELECT current_user AS runtime_role,
       NOT rolsuper AND NOT rolbypassrls AS non_bypass_role
FROM pg_roles WHERE rolname = current_user;

-- Tables owned by the runtime role or inherited owner roles can bypass ordinary RLS.
SELECT n.nspname AS schema_name, c.relname AS table_name,
       c.relrowsecurity AS rls_enabled, c.relforcerowsecurity AS force_rls,
       pg_has_role(current_user, c.relowner, 'MEMBER') AS member_of_owner
FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE c.relkind IN ('r', 'p')
  AND n.nspname NOT IN ('pg_catalog', 'information_schema')
  AND n.nspname NOT LIKE 'pg_%'
  AND (has_table_privilege(current_user, c.oid, 'SELECT')
       OR has_table_privilege(current_user, c.oid, 'INSERT')
       OR has_table_privilege(current_user, c.oid, 'UPDATE')
       OR has_table_privilege(current_user, c.oid, 'DELETE'))
  AND (NOT c.relrowsecurity OR
       (pg_has_role(current_user, c.relowner, 'MEMBER') AND NOT c.relforcerowsecurity))
ORDER BY 1, 2;

-- Verify transaction-local settings are usable without granting access to data.
SELECT set_config('request.jwt.claims', '{}', true),
       set_config('app.current_user_id', '', true),
       set_config('app.current_unit_id', '', true),
       set_config('app.current_role', '', true);
ROLLBACK;
