-- Candidate only: short-lived Neon-to-opaque-session bridge. Rehearse before production.
BEGIN;
ALTER TABLE aureka_auth.access_sessions
 ADD COLUMN provider_issuer text,
 ADD COLUMN provider_subject text,
 ADD CONSTRAINT access_session_provider_pair CHECK ((provider_issuer IS NULL) = (provider_subject IS NULL)),
 ADD CONSTRAINT access_session_provider_link FOREIGN KEY (provider_issuer,provider_subject)
 REFERENCES aureka_auth.external_identity_links(issuer,subject) ON DELETE RESTRICT;

-- Non-login, narrowly privileged link verifier. No public execution or writes.
CREATE ROLE aureka_managed_link_checker NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
GRANT USAGE, CREATE ON SCHEMA aureka_auth TO aureka_managed_link_checker;
GRANT SELECT (issuer,subject,user_id,disabled_at) ON aureka_auth.external_identity_links TO aureka_managed_link_checker;
CREATE POLICY managed_link_checker_read ON aureka_auth.external_identity_links FOR SELECT TO aureka_managed_link_checker USING (disabled_at IS NULL);
CREATE FUNCTION aureka_auth.managed_session_link_active(p_issuer text,p_subject text,p_user uuid)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp SET row_security = on
AS $$ SELECT EXISTS (SELECT 1 FROM aureka_auth.external_identity_links WHERE issuer=p_issuer AND subject=p_subject AND user_id=p_user AND disabled_at IS NULL) $$;
REVOKE ALL ON FUNCTION aureka_auth.managed_session_link_active(text,text,uuid) FROM PUBLIC;
-- Neon database owners need explicit SET permission for the ownership transfer.
GRANT aureka_managed_link_checker TO CURRENT_USER WITH SET TRUE;
ALTER FUNCTION aureka_auth.managed_session_link_active(text,text,uuid) OWNER TO aureka_managed_link_checker;
GRANT aureka_managed_link_checker TO CURRENT_USER WITH SET FALSE;
REVOKE CREATE ON SCHEMA aureka_auth FROM aureka_managed_link_checker;
GRANT SELECT (user_id,token_digest,expires_at,created_at,revoked_at,provider_issuer,provider_subject),
 INSERT (user_id,token_digest,expires_at,provider_issuer,provider_subject), UPDATE (revoked_at)
 ON aureka_auth.access_sessions TO aureka_managed_auth_runtime;
GRANT USAGE ON SCHEMA extensions TO aureka_managed_auth_runtime;
GRANT EXECUTE ON FUNCTION extensions.gen_random_bytes(integer) TO aureka_managed_auth_runtime;
CREATE POLICY managed_access_insert ON aureka_auth.access_sessions FOR INSERT TO aureka_managed_auth_runtime WITH CHECK (
 provider_issuer IS NOT NULL AND provider_subject IS NOT NULL
 AND provider_issuer=current_setting('app.managed_issuer',true) AND provider_subject=current_setting('app.managed_subject',true)
 AND revoked_at IS NULL AND expires_at>statement_timestamp() AND expires_at<=statement_timestamp()+interval '5 minutes'
 AND EXISTS (SELECT 1 FROM aureka_auth.external_identity_links l JOIN aureka_auth.auth_users u ON u.id=l.user_id
 JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
 WHERE l.user_id=access_sessions.user_id AND l.issuer=access_sessions.provider_issuer AND l.subject=access_sessions.provider_subject
 AND l.disabled_at IS NULL AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active));
CREATE POLICY managed_access_read ON aureka_auth.access_sessions FOR SELECT TO aureka_managed_auth_runtime USING (
 provider_issuer IS NOT NULL AND token_digest=CASE WHEN current_setting('app.current_access_digest',true)~'^[0-9a-f]{64}$'
 THEN decode(current_setting('app.current_access_digest',true),'hex') END AND created_at<=statement_timestamp() AND expires_at>statement_timestamp());
CREATE POLICY managed_access_revoke ON aureka_auth.access_sessions FOR UPDATE TO aureka_managed_auth_runtime USING (
 provider_issuer IS NOT NULL AND revoked_at IS NULL AND token_digest=CASE WHEN current_setting('app.current_access_digest',true)~'^[0-9a-f]{64}$'
 THEN decode(current_setting('app.current_access_digest',true),'hex') END) WITH CHECK (provider_issuer IS NOT NULL AND revoked_at IS NOT NULL);
-- Fail if an expected opaque session consumer role is absent.
GRANT EXECUTE ON FUNCTION aureka_auth.managed_session_link_active(text,text,uuid)
 TO aureka_managed_auth_runtime,aureka_native_auth_runtime,aureka_native_quality_runtime,aureka_nara_runtime,aureka_calculator_runtime,aureka_document_ingest_runtime;
CREATE POLICY managed_link_still_active ON aureka_auth.access_sessions AS RESTRICTIVE FOR SELECT
 TO aureka_managed_auth_runtime,aureka_native_auth_runtime,aureka_native_quality_runtime,aureka_nara_runtime,aureka_calculator_runtime,aureka_document_ingest_runtime
 USING (provider_issuer IS NULL OR aureka_auth.managed_session_link_active(provider_issuer,provider_subject,user_id));
COMMIT;
