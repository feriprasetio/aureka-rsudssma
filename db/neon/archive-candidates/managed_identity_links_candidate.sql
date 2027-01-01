-- Candidate only. Dedicated read-only role, never the native password role.
-- Apply only after the canonical external identity foundation and release evidence.
-- The trusted Worker sets issuer and subject transaction-locally only after JWT verification.
BEGIN;
CREATE ROLE aureka_managed_auth_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
GRANT USAGE ON SCHEMA aureka_auth,aureka_system TO aureka_managed_auth_runtime;
GRANT SELECT (issuer,subject,user_id,disabled_at) ON aureka_auth.external_identity_links TO aureka_managed_auth_runtime;
CREATE POLICY managed_subject_read ON aureka_auth.external_identity_links FOR SELECT TO aureka_managed_auth_runtime
    USING (disabled_at IS NULL AND issuer=current_setting('app.managed_issuer',true) AND subject=current_setting('app.managed_subject',true));
GRANT SELECT (id,disabled_at) ON aureka_auth.auth_users TO aureka_managed_auth_runtime;
CREATE POLICY managed_account_read ON aureka_auth.auth_users FOR SELECT TO aureka_managed_auth_runtime
    USING (disabled_at IS NULL AND EXISTS (SELECT 1 FROM aureka_auth.external_identity_links l WHERE l.user_id=auth_users.id));
GRANT SELECT (user_id,role_id,primary_room_id,must_change_password,is_active,deactivated_at) ON aureka_system.user_profiles TO aureka_managed_auth_runtime;
CREATE POLICY managed_profile_read ON aureka_system.user_profiles FOR SELECT TO aureka_managed_auth_runtime
    USING (is_active AND deactivated_at IS NULL AND EXISTS (SELECT 1 FROM aureka_auth.external_identity_links l JOIN aureka_auth.auth_users u ON u.id=l.user_id WHERE l.user_id=user_profiles.user_id));
GRANT SELECT (id,code,is_active) ON aureka_system.app_roles TO aureka_managed_auth_runtime;
CREATE POLICY managed_role_read ON aureka_system.app_roles FOR SELECT TO aureka_managed_auth_runtime
    USING (is_active AND EXISTS (SELECT 1 FROM aureka_system.user_profiles p WHERE p.role_id=app_roles.id));
COMMIT;
