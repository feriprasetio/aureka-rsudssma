-- Read-only native-auth readiness inventory. Safe to run on neondb without
-- reading credential, account or patient rows. This is not an activation grant.
WITH required(schema_name,table_name) AS (
 VALUES ('aureka_auth','auth_users'),('aureka_auth','sessions'),
 ('aureka_auth','access_sessions'),('aureka_auth','login_rate_windows'),
 ('aureka_auth','native_security_events'),('aureka_system','user_profiles'),
 ('aureka_system','app_roles'),('aureka_system','user_room_assignments'),
 ('public','master_rooms')
)
SELECT schema_name,table_name,
 to_regclass(format('%I.%I',schema_name,table_name)) IS NOT NULL AS table_exists,
 coalesce((SELECT c.relrowsecurity AND c.relforcerowsecurity FROM pg_class c
 WHERE c.oid=to_regclass(format('%I.%I',schema_name,table_name))),false) AS forced_rls,
 (SELECT count(*) FROM pg_policies p WHERE p.schemaname=schema_name AND p.tablename=table_name) AS policy_count
FROM required ORDER BY schema_name,table_name;

SELECT EXISTS(SELECT 1 FROM information_schema.columns WHERE table_schema='aureka_system'
 AND table_name='user_profiles' AND column_name='must_change_password_at') AS rotation_metadata,
 EXISTS(SELECT 1 FROM pg_extension e JOIN pg_namespace n ON n.oid=e.extnamespace
 WHERE e.extname='pgcrypto' AND n.nspname='extensions') AS pgcrypto_in_extensions,
 EXISTS(SELECT 1 FROM pg_roles WHERE rolname='aureka_native_auth_runtime'
 AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole AND NOT rolcreatedb) AS restricted_runtime_exists;
-- A nonzero policy count is not authorization proof; actual positive and
-- negative permission tests under the final runtime role are still mandatory.
