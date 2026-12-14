-- Candidate only. Approved username resolution is private and exact-match.
-- No public execution, password hash access, or automatic account approval.
-- The fixed Neon provider verifies current email ownership and subject after password proof.
-- Legacy internal email_confirmed_at is not the authority for a managed identity.
BEGIN;
CREATE ROLE aureka_managed_alias_lookup NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
GRANT USAGE,CREATE ON SCHEMA aureka_auth TO aureka_managed_alias_lookup;
GRANT USAGE ON SCHEMA aureka_system TO aureka_managed_alias_lookup;
GRANT SELECT (issuer,subject,user_id,disabled_at) ON aureka_auth.external_identity_links TO aureka_managed_alias_lookup;
GRANT SELECT (id,email,disabled_at) ON aureka_auth.auth_users TO aureka_managed_alias_lookup;
GRANT SELECT (user_id,username,role_id,is_active,deactivated_at,must_change_password) ON aureka_system.user_profiles TO aureka_managed_alias_lookup;
GRANT SELECT (id,is_active) ON aureka_system.app_roles TO aureka_managed_alias_lookup;
CREATE POLICY managed_alias_active_link ON aureka_auth.external_identity_links FOR SELECT TO aureka_managed_alias_lookup USING (disabled_at IS NULL);
CREATE POLICY managed_alias_active_user ON aureka_auth.auth_users FOR SELECT TO aureka_managed_alias_lookup USING (disabled_at IS NULL);
CREATE POLICY managed_alias_active_profile ON aureka_system.user_profiles FOR SELECT TO aureka_managed_alias_lookup USING (is_active AND deactivated_at IS NULL AND NOT must_change_password);
CREATE POLICY managed_alias_active_role ON aureka_system.app_roles FOR SELECT TO aureka_managed_alias_lookup USING (is_active);
CREATE FUNCTION aureka_auth.managed_username_target(p_issuer text,p_username text)
RETURNS TABLE(provider_subject text,login_email text) LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp SET row_security = on
AS $$
SELECT l.subject,u.email FROM aureka_auth.external_identity_links l
JOIN aureka_auth.auth_users u ON u.id=l.user_id
JOIN aureka_system.user_profiles p ON p.user_id=u.id
JOIN aureka_system.app_roles r ON r.id=p.role_id
WHERE l.issuer=p_issuer AND p_username~'^[a-z0-9][a-z0-9._-]{2,29}$'
AND lower(p.username)=p_username AND l.disabled_at IS NULL
AND u.disabled_at IS NULL AND u.email IS NOT NULL
AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active
$$;
REVOKE ALL ON FUNCTION aureka_auth.managed_username_target(text,text) FROM PUBLIC;
GRANT aureka_managed_alias_lookup TO CURRENT_USER WITH SET TRUE;
ALTER FUNCTION aureka_auth.managed_username_target(text,text) OWNER TO aureka_managed_alias_lookup;
GRANT aureka_managed_alias_lookup TO CURRENT_USER WITH SET FALSE;
REVOKE CREATE ON SCHEMA aureka_auth FROM aureka_managed_alias_lookup;
GRANT EXECUTE ON FUNCTION aureka_auth.managed_username_target(text,text) TO aureka_managed_auth_runtime;
COMMIT;
