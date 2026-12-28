-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0008: Fullstack Never-Expire Session & Keepalive
-- ============================================================================
-- 100% additive & idempotent. Preserves manual logout (revoked_at) and
-- disabled/deactivated user revocation while eliminating automatic 5-minute
-- and 30-minute session expirations across Neon PostgreSQL & Cloudflare.
-- ============================================================================

-- 1. Relax managed_access_insert RLS policy on aureka_auth.access_sessions
--    (remove the 5-minute upper ceiling while keeping all identity, active user,
--     and non-revoked security checks intact).
DROP POLICY IF EXISTS managed_access_insert ON aureka_auth.access_sessions;
CREATE POLICY managed_access_insert ON aureka_auth.access_sessions
    FOR INSERT
    TO aureka_managed_auth_runtime
    WITH CHECK (
        provider_issuer IS NOT NULL
        AND provider_subject IS NOT NULL
        AND provider_issuer = current_setting('app.managed_issuer'::text, true)
        AND provider_subject = current_setting('app.managed_subject'::text, true)
        AND revoked_at IS NULL
        AND expires_at > statement_timestamp()
        AND EXISTS (
            SELECT 1
            FROM aureka_auth.external_identity_links l
            JOIN aureka_auth.auth_users u ON u.id = l.user_id
            JOIN aureka_system.user_profiles p ON p.user_id = u.id
            JOIN aureka_system.app_roles r ON r.id = p.role_id
            WHERE l.user_id = access_sessions.user_id
              AND l.issuer = access_sessions.provider_issuer
              AND l.subject = access_sessions.provider_subject
              AND l.disabled_at IS NULL
              AND u.disabled_at IS NULL
              AND p.is_active
              AND p.deactivated_at IS NULL
              AND NOT p.must_change_password
              AND r.is_active
        )
    );

-- 2. Trigger function: ensure every new access_session never expires automatically
--    (expires_at = 2099-12-31 23:59:59+00). Manual logout still revokes via revoked_at.
CREATE OR REPLACE FUNCTION aureka_auth.fn_access_sessions_never_expire()
RETURNS TRIGGER
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $$
BEGIN
    IF NEW.revoked_at IS NULL THEN
        NEW.expires_at := GREATEST(
            COALESCE(NEW.expires_at, '2099-12-31 23:59:59+00'::timestamptz),
            '2099-12-31 23:59:59+00'::timestamptz
        );
    END IF;
    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS trg_access_sessions_never_expire ON aureka_auth.access_sessions;
CREATE TRIGGER trg_access_sessions_never_expire
    BEFORE INSERT ON aureka_auth.access_sessions
    FOR EACH ROW
    EXECUTE FUNCTION aureka_auth.fn_access_sessions_never_expire();

-- 3. Extend all currently active (unrevoked) sessions so logged-in users stay connected.
UPDATE aureka_auth.access_sessions
SET expires_at = '2099-12-31 23:59:59+00'::timestamptz
WHERE revoked_at IS NULL
  AND expires_at < '2099-12-31 23:59:59+00'::timestamptz;

-- 4. Allow 0 (Never Expire) in system settings for session_timeout_minutes and set as default.
UPDATE aureka_auth.role_setting_policies
SET floor_value = '0'::jsonb
WHERE setting_key = 'session_timeout_minutes';

UPDATE aureka_auth.system_settings
SET value_json = '0'::jsonb,
    updated_at = now()
WHERE key = 'session_timeout_minutes';

-- 5. Keepalive RPC: verifies active session, keeps Cloudflare + Neon warm, and
--    guarantees expires_at remains never-expired while unrevoked.
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_session_keepalive(
    p_token_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
)
RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $$
DECLARE
    v_ctx JSONB;
BEGIN
    v_ctx := aureka_worksheets._actor_context(p_token_hash);
    IF COALESCE((v_ctx->>'status')::int, 401) <> 200 THEN
        RETURN jsonb_build_object('status', 401, 'error', 'unauthorized');
    END IF;

    UPDATE aureka_auth.access_sessions
    SET expires_at = '2099-12-31 23:59:59+00'::timestamptz
    WHERE token_digest = decode(p_token_hash, 'hex')
      AND revoked_at IS NULL
      AND expires_at < '2099-12-31 23:59:59+00'::timestamptz;

    RETURN jsonb_build_object(
        'status', 200,
        'active', true,
        'never_expires', true,
        'expires_at', '2099-12-31T23:59:59Z',
        'server_time', now()
    );
END;
$$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_session_keepalive(TEXT, JSONB) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_session_keepalive(TEXT, JSONB) TO aureka_worksheet_runtime;
