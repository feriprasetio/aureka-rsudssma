-- P03 continuation: prepare a read-only group on the canonical identity tables.
-- Review before provisioning on any platform. No login or credential is created.
BEGIN;
CREATE ROLE aureka_identity_reader NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
GRANT USAGE ON SCHEMA aureka_auth, aureka_system TO aureka_identity_reader;
GRANT SELECT (id, disabled_at) ON aureka_auth.auth_users TO aureka_identity_reader;
GRANT SELECT (id, user_id, created_at, expires_at, revoked_at) ON aureka_auth.sessions TO aureka_identity_reader;
GRANT SELECT (user_id, primary_room_id, role_id, is_active, must_change_password, deactivated_at)
    ON aureka_system.user_profiles TO aureka_identity_reader;
GRANT SELECT (id, code, is_active) ON aureka_system.app_roles TO aureka_identity_reader;
GRANT SELECT (user_id, room_id, is_active) ON aureka_system.user_room_assignments TO aureka_identity_reader;
GRANT SELECT (id, is_active) ON public.master_rooms TO aureka_identity_reader;
-- Canonical transaction-local context comes only from a server-verified identity.
-- No service-role bypass, client SQL access, or grants to PUBLIC.
CREATE POLICY identity_reader_user ON aureka_auth.auth_users
    FOR SELECT TO aureka_identity_reader
    USING (id::text = current_setting('app.current_user_id', true));
CREATE POLICY identity_reader_session ON aureka_auth.sessions
    FOR SELECT TO aureka_identity_reader
    USING (user_id::text = current_setting('app.current_user_id', true)
       AND id::text = current_setting('app.current_session_id', true));
CREATE POLICY identity_reader_profile ON aureka_system.user_profiles
    FOR SELECT TO aureka_identity_reader
    USING (user_id::text = current_setting('app.current_user_id', true));
CREATE POLICY identity_reader_assignment ON aureka_system.user_room_assignments
    FOR SELECT TO aureka_identity_reader
    USING (user_id::text = current_setting('app.current_user_id', true));
CREATE POLICY identity_reader_role ON aureka_system.app_roles
    FOR SELECT TO aureka_identity_reader
    USING (EXISTS (
        SELECT 1 FROM aureka_system.user_profiles p WHERE p.role_id = app_roles.id
    ));
CREATE POLICY identity_reader_requested_room ON public.master_rooms
    FOR SELECT TO aureka_identity_reader
    USING (id::text = current_setting('app.current_unit_id', true));
COMMIT;
