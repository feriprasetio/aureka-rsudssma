-- Restricted opaque-session RLS foundation. NOLOGIN roles; no clinical reads, credential hashes, document or public-feed access granted.
-- Trusted Worker sets SHA256 digest of bearer token inside transaction. Never permit arbitrary SQL or client GUCs.
BEGIN;
SELECT pg_advisory_xact_lock(hashtextextended('aureka.native.session.rls.v1',0));

GRANT USAGE ON SCHEMA aureka_auth,aureka_system,aureka_governance,public TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

GRANT SELECT (id,user_id,token_digest,created_at,expires_at,revoked_at) ON aureka_auth.access_sessions TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_digest_read ON aureka_auth.access_sessions FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (token_digest=CASE WHEN current_setting('app.current_access_digest',true)~'^[0-9a-f]{64}$' THEN decode(current_setting('app.current_access_digest',true),'hex') END AND revoked_at IS NULL AND created_at<=statement_timestamp() AND expires_at>statement_timestamp());

GRANT SELECT (id,disabled_at) ON aureka_auth.auth_users TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_account_read ON aureka_auth.auth_users FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (EXISTS (SELECT 1 FROM aureka_auth.access_sessions s WHERE s.user_id=auth_users.id));

GRANT SELECT (user_id,role_id,primary_room_id,must_change_password,is_active,deactivated_at) ON aureka_system.user_profiles TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_profile_read ON aureka_system.user_profiles FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (EXISTS (SELECT 1 FROM aureka_auth.access_sessions s WHERE s.user_id=user_profiles.user_id));

GRANT SELECT (id,code,is_active) ON aureka_system.app_roles TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_role_read ON aureka_system.app_roles FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (is_active AND EXISTS (SELECT 1 FROM aureka_system.user_profiles p WHERE p.role_id=app_roles.id AND p.is_active AND p.deactivated_at IS NULL));

GRANT SELECT (user_id,room_id,is_active) ON aureka_system.user_room_assignments TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_assignment_read ON aureka_system.user_room_assignments FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (is_active AND EXISTS (SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=s.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.user_id=user_room_assignments.user_id AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active));

GRANT SELECT (id,code,name,is_active,sort_order) ON public.master_rooms TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_room_reference_read ON public.master_rooms FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (is_active AND EXISTS (SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=s.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active));

GRANT SELECT (role_code,permission,granted) ON aureka_governance.role_permissions TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime;

CREATE POLICY native_session_permission_read ON aureka_governance.role_permissions FOR SELECT TO aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_document_ingest_runtime USING (EXISTS (SELECT 1 FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE r.code=role_permissions.role_code AND u.disabled_at IS NULL AND p.is_active AND NOT p.must_change_password AND p.deactivated_at IS NULL));

GRANT SELECT,INSERT (user_id,id,title,module_slug,unit_scope,period_scope),UPDATE (total_tokens_used,updated_at) ON public.nara_sessions TO aureka_nara_runtime;

CREATE POLICY native_nara_session_read ON public.nara_sessions FOR SELECT TO aureka_nara_runtime USING (deleting_at IS NULL AND EXISTS (SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=s.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.user_id=nara_sessions.user_id AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active));

CREATE POLICY native_nara_session_insert ON public.nara_sessions FOR INSERT TO aureka_nara_runtime WITH CHECK (deleting_at IS NULL AND EXISTS (SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=s.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.user_id=nara_sessions.user_id AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active));

CREATE POLICY native_nara_session_update ON public.nara_sessions FOR UPDATE TO aureka_nara_runtime USING (deleting_at IS NULL AND EXISTS (SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=s.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.user_id=nara_sessions.user_id AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active)) WITH CHECK (deleting_at IS NULL AND EXISTS (SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=s.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.user_id=nara_sessions.user_id AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active));

GRANT SELECT,INSERT (user_id,session_id,turn_id,role,content,prompt_tokens,artifact_json,api_engine_used,completion_tokens) ON public.nara_messages TO aureka_nara_runtime;

CREATE POLICY native_nara_message_read ON public.nara_messages FOR SELECT TO aureka_nara_runtime USING (EXISTS (SELECT 1 FROM public.nara_sessions s WHERE s.user_id=nara_messages.user_id AND s.id=nara_messages.session_id));

CREATE POLICY native_nara_message_insert ON public.nara_messages FOR INSERT TO aureka_nara_runtime WITH CHECK (role IN ('user','assistant') AND EXISTS (SELECT 1 FROM public.nara_sessions s WHERE s.user_id=nara_messages.user_id AND s.id=nara_messages.session_id));

GRANT SELECT,INSERT,UPDATE ON aureka_auth.login_rate_windows TO aureka_nara_runtime,aureka_document_ingest_runtime;

CREATE POLICY native_nara_rate ON aureka_auth.login_rate_windows FOR ALL TO aureka_nara_runtime USING (EXISTS (SELECT 1 FROM aureka_auth.access_sessions s WHERE key_digest=sha256(convert_to('nara:'||s.user_id::text,'UTF8')))) WITH CHECK (EXISTS (SELECT 1 FROM aureka_auth.access_sessions s WHERE key_digest=sha256(convert_to('nara:'||s.user_id::text,'UTF8'))));

CREATE POLICY native_document_rate ON aureka_auth.login_rate_windows FOR ALL TO aureka_document_ingest_runtime USING (EXISTS (SELECT 1 FROM aureka_auth.access_sessions s WHERE key_digest=sha256(convert_to('document:'||s.user_id::text,'UTF8')))) WITH CHECK (EXISTS (SELECT 1 FROM aureka_auth.access_sessions s WHERE key_digest=sha256(convert_to('document:'||s.user_id::text,'UTF8'))));
COMMIT;
