-- ============================================================================
-- AUREKA 0005: Superadmin (ADMIN) Full Unrestricted Access & User Role Admin
-- Strictly additive & idempotent. No destructive DDL or patient data mutation.
-- ============================================================================

-- 1. Add user-role administration governance permission and ensure ADMIN has
--    100% of ALL permissions in aureka_governance.permissions without exception.
INSERT INTO aureka_governance.permissions (code, label, sensitive)
VALUES ('users.manage_roles', 'Mengelola akun pengguna, penugasan unit, dan role', true)
ON CONFLICT (code) DO UPDATE
   SET label = EXCLUDED.label,
       sensitive = EXCLUDED.sensitive;

INSERT INTO aureka_governance.role_permissions (role_code, permission, granted, updated_at)
SELECT 'ADMIN', p.code, true, now()
  FROM aureka_governance.permissions p
ON CONFLICT (role_code, permission) DO UPDATE
   SET granted = true,
       updated_at = now();

-- Ensure ADMIN role label clearly reflects full hospital-wide Superadmin scope
-- while preserving the canonical role code 'ADMIN' used by all RLS & Worker gates.
UPDATE aureka_system.app_roles
   SET name = 'Superadmin (Akses Penuh RS & PMKP)',
       is_active = true
 WHERE code = 'ADMIN';

-- Ensure Fery Prastio, S.Stat (feri.prasetio@gmail.com) is active ADMIN with
-- unrestricted hospital-wide scope (primary_room_id = NULL -> all 38 units).
UPDATE aureka_system.user_profiles p
   SET role_id = (SELECT id FROM aureka_system.app_roles WHERE code = 'ADMIN' LIMIT 1),
       primary_room_id = NULL,
       is_active = true,
       must_change_password = false,
       deactivated_at = NULL,
       updated_at = now()
  FROM aureka_auth.auth_users u
 WHERE u.id = p.user_id
   AND lower(u.email) = 'feri.prasetio@gmail.com';

UPDATE aureka_auth.auth_users
   SET disabled_at = NULL,
       updated_at = now()
 WHERE lower(email) = 'feri.prasetio@gmail.com';

-- 2. Harden _actor_context to recognize ADMIN, SUPERADMIN, SUPER_ADMIN, PMKP consistently.
CREATE OR REPLACE FUNCTION aureka_worksheets._actor_context(p_hash text)
RETURNS TABLE(
    actor_id uuid,
    primary_room_id bigint,
    role_code text,
    full_name text,
    email text,
    can_read_all boolean,
    is_admin_or_pmkp boolean
)
LANGUAGE sql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
    SELECT
        i.uid AS actor_id,
        NULLIF(i.scope_room, 0) AS primary_room_id,
        r.code AS role_code,
        coalesce(p.full_name, 'Pengguna AUREKA') AS full_name,
        coalesce(p.email, u.email, '') AS email,
        (upper(r.code) IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN', 'PMKP', 'DIREKTUR', 'MANAGEMENT', 'KABID', 'DEWAN_PENGAWAS')) AS can_read_all,
        (upper(r.code) IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN', 'PMKP')) AS is_admin_or_pmkp
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_auth.auth_users u ON u.id = i.uid
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active
     WHERE p_hash IS NOT NULL AND p_hash ~ '^[0-9a-f]{64}$'
     LIMIT 1
$fn$;

-- 3. Upgrade rpc_settings_system_get to also expose is_superadmin flag for UI controls.
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_system_get(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_settings jsonb;
    v_roles jsonb;
    v_perms jsonb;
    v_grants jsonb;
    v_rooms jsonb;
    v_audit jsonb;
    v_legal jsonb;
    v_is_sa boolean;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    v_is_sa := upper(coalesce(ctx.role_code, '')) IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN');

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'key', key, 'label', label, 'value', value, 'description', description, 'updated_at', updated_at
    ) ORDER BY key), '[]'::jsonb)
      INTO v_settings
      FROM aureka_governance.system_settings;

    SELECT coalesce(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name, 'is_active', is_active) ORDER BY CASE WHEN code = 'ADMIN' THEN 0 WHEN code = 'PMKP' THEN 1 ELSE 2 END, code), '[]'::jsonb)
      INTO v_roles FROM aureka_system.app_roles;

    SELECT coalesce(jsonb_agg(jsonb_build_object('code', code, 'label', label, 'sensitive', sensitive) ORDER BY code), '[]'::jsonb)
      INTO v_perms FROM aureka_governance.permissions;

    SELECT coalesce(jsonb_agg(jsonb_build_object('role_code', role_code, 'permission', permission, 'granted', granted)), '[]'::jsonb)
      INTO v_grants FROM aureka_governance.role_permissions;

    SELECT coalesce(jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name, 'is_active', is_active) ORDER BY sort_order, id), '[]'::jsonb)
      INTO v_rooms FROM public.master_rooms;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'actor_name', coalesce(actor_name, 'Sistem'), 'actor_role', coalesce(actor_role, ''),
        'action', action, 'object_type', object_type, 'created_at', created_at
    ) ORDER BY created_at DESC), '[]'::jsonb)
      INTO v_audit
      FROM (SELECT * FROM aureka_governance.audit_log ORDER BY created_at DESC LIMIT 40) a;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'asset_code', asset_code, 'signer_name', signer_name, 'signer_position', signer_position,
        'required_role', required_role, 'status', status
    ) ORDER BY created_at DESC), '[]'::jsonb)
      INTO v_legal
      FROM aureka_system.legal_signature_assets;

    RETURN jsonb_build_object(
        'status', 200,
        'can_edit', ctx.is_admin_or_pmkp,
        'is_superadmin', v_is_sa,
        'role_code', ctx.role_code,
        'settings', v_settings,
        'roles', v_roles,
        'permissions', v_perms,
        'grants', v_grants,
        'rooms', v_rooms,
        'audit_log', v_audit,
        'legal_assets', v_legal
    );
END
$fn$;

-- 4. Superadmin RPC: List ALL users with their role, unit, and active status.
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_users_list(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_search text := lower(btrim(coalesce(p_payload->>'search', '')));
    v_users jsonb;
    v_roles jsonb;
    v_rooms jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF upper(coalesce(ctx.role_code, '')) NOT IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'user_id', u.id,
        'email', coalesce(p.email, u.email, ''),
        'username', coalesce(p.username, ''),
        'full_name', coalesce(p.full_name, u.email, 'Pengguna AUREKA'),
        'role_id', p.role_id,
        'role_code', coalesce(r.code, ''),
        'role_name', coalesce(r.name, 'Belum ditetapkan'),
        'primary_room_id', p.primary_room_id,
        'primary_room_name', coalesce(m.name, 'Semua Unit (RS / PMKP)'),
        'is_active', (coalesce(p.is_active, false) AND u.disabled_at IS NULL AND p.deactivated_at IS NULL),
        'must_change_password', coalesce(p.must_change_password, false),
        'updated_at', coalesce(p.updated_at, u.updated_at)
    ) ORDER BY CASE WHEN r.code = 'ADMIN' THEN 0 WHEN r.code = 'PMKP' THEN 1 ELSE 2 END, coalesce(p.full_name, u.email)), '[]'::jsonb)
      INTO v_users
      FROM aureka_auth.auth_users u
      LEFT JOIN aureka_system.user_profiles p ON p.user_id = u.id
      LEFT JOIN aureka_system.app_roles r ON r.id = p.role_id
      LEFT JOIN public.master_rooms m ON m.id = p.primary_room_id
     WHERE v_search = ''
        OR lower(coalesce(p.full_name, '') || ' ' || coalesce(p.email, u.email, '') || ' ' || coalesce(p.username, '') || ' ' || coalesce(r.code, '') || ' ' || coalesce(r.name, '') || ' ' || coalesce(m.name, '')) LIKE '%' || v_search || '%';

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'code', code, 'name', name, 'is_active', is_active
    ) ORDER BY CASE WHEN code = 'ADMIN' THEN 0 WHEN code = 'PMKP' THEN 1 ELSE 2 END, code), '[]'::jsonb)
      INTO v_roles
      FROM aureka_system.app_roles
     WHERE is_active;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', id, 'name', name
    ) ORDER BY sort_order, id), '[]'::jsonb)
      INTO v_rooms
      FROM public.master_rooms
     WHERE is_active;

    RETURN jsonb_build_object(
        'status', 200,
        'current_actor_id', ctx.actor_id,
        'total_users', jsonb_array_length(v_users),
        'users', v_users,
        'roles', v_roles,
        'rooms', v_rooms
    );
END
$fn$;

-- 5. Superadmin RPC: Edit role, unit scope, display name, and active status for ANY user.
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_user_role_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_uid_txt text := btrim(coalesce(p_payload->>'user_id', ''));
    v_uid uuid;
    v_role_code text := upper(btrim(coalesce(p_payload->>'role_code', '')));
    v_role_id uuid;
    v_room_txt text := btrim(coalesce(p_payload->>'primary_room_id', ''));
    v_room_id bigint;
    v_full_name text := btrim(coalesce(p_payload->>'full_name', ''));
    v_is_active boolean;
    v_old_role text;
    v_old_active boolean;
    v_other_active_admins integer;
    v_target_email text;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF upper(coalesce(ctx.role_code, '')) NOT IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_uid_txt !~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'ID pengguna tidak valid.');
    END IF;
    v_uid := v_uid_txt::uuid;

    SELECT email INTO v_target_email FROM aureka_auth.auth_users WHERE id = v_uid;
    IF NOT FOUND THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Akun pengguna tidak ditemukan.');
    END IF;

    SELECT id INTO v_role_id
      FROM aureka_system.app_roles
     WHERE upper(code) = v_role_code AND is_active
     LIMIT 1;
    IF v_role_id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Role tidak dikenali atau tidak aktif: ' || v_role_code);
    END IF;

    IF v_room_txt = '' OR lower(v_room_txt) = 'null' OR v_room_txt = '0' THEN
        v_room_id := NULL;
    ELSIF v_room_txt ~ '^[0-9]+$' AND v_room_txt::bigint BETWEEN 1 AND 38 THEN
        v_room_id := v_room_txt::bigint;
    ELSE
        RETURN jsonb_build_object('status', 400, 'error', 'Unit kerja tidak valid.');
    END IF;

    v_is_active := CASE
        WHEN p_payload ? 'is_active' AND lower(coalesce(p_payload->>'is_active', '')) IN ('true', 'false')
        THEN (p_payload->>'is_active')::boolean
        ELSE true
    END;

    SELECT r.code, coalesce(p.is_active, false)
      INTO v_old_role, v_old_active
      FROM aureka_system.user_profiles p
      LEFT JOIN aureka_system.app_roles r ON r.id = p.role_id
     WHERE p.user_id = v_uid;

    -- Safeguard: never allow removing or deactivating the last active Superadmin (ADMIN).
    IF upper(coalesce(v_old_role, '')) IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN')
       AND (v_role_code NOT IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN') OR NOT v_is_active) THEN
        SELECT count(*) INTO v_other_active_admins
          FROM aureka_system.user_profiles p
          JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active
          JOIN aureka_auth.auth_users u ON u.id = p.user_id
         WHERE p.user_id <> v_uid
           AND upper(r.code) IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN')
           AND p.is_active
           AND p.deactivated_at IS NULL
           AND u.disabled_at IS NULL;
        IF v_other_active_admins = 0 THEN
            RETURN jsonb_build_object(
                'status', 400,
                'error', 'Tidak dapat menurunkan atau menonaktifkan satu-satunya Superadmin aktif. Tetapkan Superadmin lain terlebih dahulu.'
            );
        END IF;
    END IF;

    INSERT INTO aureka_system.user_profiles (
        user_id, full_name, email, primary_room_id, role_id, is_active, must_change_password, deactivated_at, created_at, updated_at
    ) VALUES (
        v_uid,
        coalesce(NULLIF(v_full_name, ''), coalesce(v_target_email, 'Pengguna AUREKA')),
        v_target_email,
        v_room_id,
        v_role_id,
        v_is_active,
        false,
        CASE WHEN v_is_active THEN NULL ELSE now() END,
        now(),
        now()
    )
    ON CONFLICT (user_id) DO UPDATE
       SET role_id = EXCLUDED.role_id,
           primary_room_id = EXCLUDED.primary_room_id,
           full_name = CASE WHEN v_full_name <> '' THEN v_full_name ELSE aureka_system.user_profiles.full_name END,
           is_active = EXCLUDED.is_active,
           deactivated_at = CASE WHEN EXCLUDED.is_active THEN NULL ELSE coalesce(aureka_system.user_profiles.deactivated_at, now()) END,
           updated_at = now();

    UPDATE aureka_auth.auth_users
       SET disabled_at = CASE WHEN v_is_active THEN NULL ELSE coalesce(disabled_at, now()) END,
           updated_at = now()
     WHERE id = v_uid;

    INSERT INTO aureka_governance.audit_log (
        actor_user_id, actor_name, actor_role, action, object_type, object_id, detail
    ) VALUES (
        ctx.actor_id,
        ctx.full_name,
        ctx.role_code,
        'update_user_role',
        'user_profiles',
        v_uid::text,
        jsonb_build_object(
            'target_email', v_target_email,
            'old_role', coalesce(v_old_role, ''),
            'new_role', v_role_code,
            'primary_room_id', v_room_id,
            'old_active', v_old_active,
            'new_active', v_is_active
        )
    );

    RETURN jsonb_build_object(
        'status', 200,
        'user_id', v_uid,
        'role_code', v_role_code,
        'primary_room_id', v_room_id,
        'is_active', v_is_active,
        'message', 'Role dan hak akses pengguna berhasil diperbarui di Neon.'
    );
END
$fn$;

-- 6. Superadmin RPC: Toggle role permissions in RBAC matrix (ADMIN stays full access).
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_role_permission_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_role text := upper(btrim(coalesce(p_payload->>'role_code', '')));
    v_perm text := btrim(coalesce(p_payload->>'permission', ''));
    v_granted boolean;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF upper(coalesce(ctx.role_code, '')) NOT IN ('ADMIN', 'SUPERADMIN', 'SUPER_ADMIN') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_role = 'ADMIN' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Role Superadmin (ADMIN) selalu memiliki akses penuh tanpa terkecuali.');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM aureka_system.app_roles WHERE upper(code) = v_role AND is_active) THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Role tidak ditemukan.');
    END IF;
    IF NOT EXISTS (SELECT 1 FROM aureka_governance.permissions WHERE code = v_perm) THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Kode hak akses tidak ditemukan.');
    END IF;

    v_granted := lower(coalesce(p_payload->>'granted', 'false')) = 'true';

    INSERT INTO aureka_governance.role_permissions (role_code, permission, granted, updated_by, updated_at)
    VALUES (v_role, v_perm, v_granted, ctx.actor_id, now())
    ON CONFLICT (role_code, permission) DO UPDATE
       SET granted = EXCLUDED.granted,
           updated_by = ctx.actor_id,
           updated_at = now();

    INSERT INTO aureka_governance.audit_log (
        actor_user_id, actor_name, actor_role, action, object_type, object_id, detail
    ) VALUES (
        ctx.actor_id, ctx.full_name, ctx.role_code, 'update_role_permission', 'role_permissions',
        v_role || ':' || v_perm, jsonb_build_object('role_code', v_role, 'permission', v_perm, 'granted', v_granted)
    );

    RETURN jsonb_build_object('status', 200, 'role_code', v_role, 'permission', v_perm, 'granted', v_granted, 'message', 'Matriks hak akses berhasil diperbarui.');
END
$fn$;

-- 7. Strict execution grants (aureka_worksheet_runtime ONLY)
DO $grants$
DECLARE
    fn text;
    fns text[] := ARRAY[
        'aureka_worksheets.rpc_settings_system_get(text, jsonb)',
        'aureka_worksheets.rpc_settings_users_list(text, jsonb)',
        'aureka_worksheets.rpc_settings_user_role_save(text, jsonb)',
        'aureka_worksheets.rpc_settings_role_permission_save(text, jsonb)'
    ];
BEGIN
    FOREACH fn IN ARRAY fns LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END
$grants$;
