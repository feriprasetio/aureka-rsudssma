-- AUREKA RSUD SSMA — 10 Platform Engines (Non-Indikator Mutu) Additive Migration & Scoped RPCs
-- File: db/neon/0005_aureka_platform_engines_rpc.sql
-- Strictly additive & idempotent:
--   CREATE SCHEMA IF NOT EXISTS, CREATE TABLE IF NOT EXISTS,
--   CREATE OR REPLACE FUNCTION, CREATE INDEX IF NOT EXISTS, ON CONFLICT DO NOTHING.
-- ZERO DROP TABLE, ZERO DROP COLUMN, ZERO TRUNCATE, ZERO column-type alterations.
-- Security model:
--   * All new tables in aureka_auth, aureka_quality, aureka_r2_quota, aureka_system have
--     ENABLE ROW LEVEL SECURITY + FORCE ROW LEVEL SECURITY + REVOKE ALL FROM PUBLIC.
--   * All RPCs in aureka_worksheets are SECURITY DEFINER with SET search_path = pg_catalog,
--     REVOKE ALL FROM PUBLIC, GRANT EXECUTE TO aureka_worksheet_runtime.
--   * Authenticated RPCs enforce fail-closed session verification via aureka_worksheets._actor_context(p_hash).
--   * Public RPCs (rpc_public_ikp_submit, rpc_public_certificate_verify, rpc_public_portal_get)
--     expose zero patient PII and enforce rate limiting / token validation.

-- ============================================================================
-- 0. ADDITIVE TABLES WITH RLS & FORCE RLS
-- ============================================================================

-- 0.1 Engine 9: Settings 3-Zona Final di skema aureka_auth
CREATE TABLE IF NOT EXISTS aureka_auth.system_settings (
    key TEXT PRIMARY KEY,
    value_json JSONB NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('personal', 'policy_governed', 'admin_quality', 'admin_infra')),
    version BIGINT NOT NULL DEFAULT 1,
    updated_by UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS aureka_auth.system_settings_audit (
    id BIGSERIAL PRIMARY KEY,
    setting_key TEXT NOT NULL,
    before_json JSONB,
    after_json JSONB NOT NULL,
    change_reason TEXT NOT NULL,
    version BIGINT NOT NULL,
    actor_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS aureka_auth.role_setting_policies (
    role_code TEXT NOT NULL,
    setting_key TEXT NOT NULL,
    control_mode TEXT NOT NULL CHECK (control_mode IN ('editable', 'locked', 'hidden')),
    floor_value JSONB,
    ceiling_value JSONB,
    updated_by UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (role_code, setting_key)
);

CREATE TABLE IF NOT EXISTS aureka_auth.user_preferences (
    user_id UUID NOT NULL,
    setting_key TEXT NOT NULL,
    value_json JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, setting_key)
);

CREATE TABLE IF NOT EXISTS aureka_auth.user_delegations (
    id BIGSERIAL PRIMARY KEY,
    delegator_user_id UUID NOT NULL,
    delegate_user_id UUID NOT NULL,
    room_id BIGINT REFERENCES public.master_rooms(id),
    role_code TEXT NOT NULL,
    reason TEXT NOT NULL,
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_by UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_at > starts_at)
);

-- Enable + Force RLS and REVOKE PUBLIC on all 5 new aureka_auth tables
ALTER TABLE aureka_auth.system_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.system_settings FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.system_settings FROM PUBLIC;

ALTER TABLE aureka_auth.system_settings_audit ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.system_settings_audit FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.system_settings_audit FROM PUBLIC;

ALTER TABLE aureka_auth.role_setting_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.role_setting_policies FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.role_setting_policies FROM PUBLIC;

ALTER TABLE aureka_auth.user_preferences ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.user_preferences FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.user_preferences FROM PUBLIC;

ALTER TABLE aureka_auth.user_delegations ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.user_delegations FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.user_delegations FROM PUBLIC;

-- Idempotent RLS policies for aureka_auth settings tables
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_auth' AND tablename = 'system_settings' AND policyname = 'system_settings_deny_default') THEN
        CREATE POLICY system_settings_deny_default ON aureka_auth.system_settings FOR ALL USING (false) WITH CHECK (false);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_auth' AND tablename = 'system_settings_audit' AND policyname = 'system_settings_audit_deny_default') THEN
        CREATE POLICY system_settings_audit_deny_default ON aureka_auth.system_settings_audit FOR ALL USING (false) WITH CHECK (false);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_auth' AND tablename = 'role_setting_policies' AND policyname = 'role_setting_policies_deny_default') THEN
        CREATE POLICY role_setting_policies_deny_default ON aureka_auth.role_setting_policies FOR ALL USING (false) WITH CHECK (false);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_auth' AND tablename = 'user_preferences' AND policyname = 'user_preferences_self_or_deny') THEN
        CREATE POLICY user_preferences_self_or_deny ON aureka_auth.user_preferences
            FOR ALL
            USING (user_id::text = current_setting('app.current_user_id', true))
            WITH CHECK (user_id::text = current_setting('app.current_user_id', true));
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_auth' AND tablename = 'user_delegations' AND policyname = 'user_delegations_participant_read') THEN
        CREATE POLICY user_delegations_participant_read ON aureka_auth.user_delegations
            FOR SELECT
            USING (
                delegator_user_id::text = current_setting('app.current_user_id', true)
                OR delegate_user_id::text = current_setting('app.current_user_id', true)
            );
    END IF;
END
$$;

-- 0.2 Engine 1: Monthly period lock state (additive companion to monthly_report_validations)
CREATE TABLE IF NOT EXISTS aureka_quality.monthly_period_locks (
    room_id BIGINT NOT NULL REFERENCES public.master_rooms(id),
    report_year INTEGER NOT NULL CHECK (report_year BETWEEN 2020 AND 2099),
    report_month SMALLINT NOT NULL CHECK (report_month BETWEEN 1 AND 12),
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'submitted_unit', 'validated_pmkp', 'locked')),
    submitted_by UUID,
    submitted_at TIMESTAMPTZ,
    validated_by UUID,
    validated_at TIMESTAMPTZ,
    locked_by UUID,
    locked_at TIMESTAMPTZ,
    reopen_note TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (room_id, report_year, report_month)
);
ALTER TABLE aureka_quality.monthly_period_locks ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.monthly_period_locks FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.monthly_period_locks FROM PUBLIC;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_quality' AND tablename = 'monthly_period_locks' AND policyname = 'monthly_period_locks_deny_default') THEN
        CREATE POLICY monthly_period_locks_deny_default ON aureka_quality.monthly_period_locks FOR ALL USING (false) WITH CHECK (false);
    END IF;
END
$$;

-- 0.3 Engine 6: R2 Free-Tier Account Guard (idempotent companion)
CREATE SCHEMA IF NOT EXISTS aureka_r2_quota;
REVOKE ALL ON SCHEMA aureka_r2_quota FROM PUBLIC;
CREATE TABLE IF NOT EXISTS aureka_r2_quota.account_guard (
    singleton BOOLEAN PRIMARY KEY DEFAULT true CHECK (singleton),
    period_start TIMESTAMPTZ NOT NULL,
    period_end TIMESTAMPTZ NOT NULL CHECK (period_end > period_start),
    verified_at TIMESTAMPTZ NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT true,
    reserved_bytes BIGINT NOT NULL DEFAULT 0 CHECK (reserved_bytes BETWEEN 0 AND 9000000000),
    class_a BIGINT NOT NULL DEFAULT 0 CHECK (class_a BETWEEN 0 AND 900000),
    class_b BIGINT NOT NULL DEFAULT 0 CHECK (class_b BETWEEN 0 AND 9000000),
    CHECK (verified_at >= period_start AND verified_at < period_end)
);
ALTER TABLE aureka_r2_quota.account_guard ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_r2_quota.account_guard FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_r2_quota.account_guard FROM PUBLIC;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_r2_quota' AND tablename = 'account_guard' AND policyname = 'r2_account_guard_deny_default') THEN
        CREATE POLICY r2_account_guard_deny_default ON aureka_r2_quota.account_guard FOR ALL USING (false) WITH CHECK (false);
    END IF;
END
$$;
INSERT INTO aureka_r2_quota.account_guard (singleton, period_start, period_end, verified_at, enabled, reserved_bytes, class_a, class_b)
VALUES (
    true,
    date_trunc('month', now()),
    date_trunc('month', now()) + interval '1 month',
    now(),
    true,
    0,
    0,
    0
)
ON CONFLICT (singleton) DO NOTHING;

-- 0.4 Engine 7: Document Embedding Approvals (governance gate for NARA RAG)
CREATE TABLE IF NOT EXISTS aureka_system.document_embedding_approvals (
    version_id UUID PRIMARY KEY REFERENCES aureka_system.controlled_document_versions(id) ON DELETE RESTRICT,
    content_sha256 TEXT NOT NULL CHECK (content_sha256 ~ '^[a-f0-9]{64}$'),
    model TEXT NOT NULL DEFAULT 'pg-fts-indonesian',
    approved_by UUID NOT NULL,
    approved_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ,
    CHECK (revoked_at IS NULL OR revoked_at >= approved_at)
);
ALTER TABLE aureka_system.document_embedding_approvals ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.document_embedding_approvals FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_system.document_embedding_approvals FROM PUBLIC;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE schemaname = 'aureka_system' AND tablename = 'document_embedding_approvals' AND policyname = 'doc_embedding_approvals_deny_default') THEN
        CREATE POLICY doc_embedding_approvals_deny_default ON aureka_system.document_embedding_approvals FOR ALL USING (false) WITH CHECK (false);
    END IF;
END
$$;

-- Additive indexes for performance
CREATE INDEX IF NOT EXISTS idx_system_settings_audit_key_created
    ON aureka_auth.system_settings_audit (setting_key, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_user_delegations_active
    ON aureka_auth.user_delegations (delegate_user_id, starts_at, ends_at)
    WHERE revoked_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_knowledge_chunks_search_vec
    ON aureka_system.knowledge_chunks USING GIN (search_vector);
CREATE INDEX IF NOT EXISTS idx_public_report_links_active_token
    ON aureka_patient_safety.public_report_links (token)
    WHERE is_active = true;
CREATE INDEX IF NOT EXISTS idx_public_incident_reports_status
    ON aureka_patient_safety.public_incident_reports (status, created_at DESC);

-- 0.5 Idempotent seed for Settings 3-Zona global defaults (role_code = '*')
INSERT INTO aureka_auth.system_settings (key, value_json, category, version) VALUES
    ('theme_palette', '"alkadrie"'::jsonb, 'personal', 1),
    ('color_mode', '"system"'::jsonb, 'personal', 1),
    ('density_mode', '"comfortable"'::jsonb, 'personal', 1),
    ('privacy_mask_default', 'false'::jsonb, 'policy_governed', 1),
    ('session_timeout_minutes', '60'::jsonb, 'policy_governed', 1),
    ('export_watermark_enabled', 'true'::jsonb, 'policy_governed', 1),
    ('active_program_year', '2026'::jsonb, 'admin_quality', 1),
    ('logbook_deadline_day', '5'::jsonb, 'admin_quality', 1),
    ('cp_min_fill_pct', '85'::jsonb, 'admin_quality', 1),
    ('cp_target_compliance_pct', '100'::jsonb, 'admin_quality', 1),
    ('hsopsc_min_respondents', '5'::jsonb, 'admin_quality', 1),
    ('nara_daily_limit', '200'::jsonb, 'admin_infra', 1),
    ('r2_soft_warn_gb', '8'::jsonb, 'admin_infra', 1),
    ('maintenance_mode', 'false'::jsonb, 'admin_infra', 1),
    ('maintenance_message', '"Sistem AUREKA RSUD SSMA sedang dalam pemeliharaan terjadwal. Hanya Superadmin yang dapat masuk."'::jsonb, 'admin_infra', 1)
ON CONFLICT (key) DO NOTHING;

INSERT INTO aureka_auth.role_setting_policies (role_code, setting_key, control_mode, floor_value, ceiling_value) VALUES
    ('*', 'theme_palette', 'editable', NULL, NULL),
    ('*', 'color_mode', 'editable', NULL, NULL),
    ('*', 'density_mode', 'editable', NULL, NULL),
    ('*', 'privacy_mask_default', 'editable', NULL, NULL),
    ('*', 'session_timeout_minutes', 'editable', '15'::jsonb, '120'::jsonb),
    ('*', 'export_watermark_enabled', 'locked', NULL, NULL),
    ('*', 'active_program_year', 'locked', '2026'::jsonb, '2027'::jsonb),
    ('*', 'logbook_deadline_day', 'locked', '1'::jsonb, '15'::jsonb),
    ('*', 'cp_min_fill_pct', 'locked', '70'::jsonb, '100'::jsonb),
    ('*', 'cp_target_compliance_pct', 'locked', '80'::jsonb, '100'::jsonb),
    ('*', 'hsopsc_min_respondents', 'locked', '5'::jsonb, '20'::jsonb),
    ('*', 'nara_daily_limit', 'hidden', '10'::jsonb, '1000'::jsonb),
    ('*', 'r2_soft_warn_gb', 'hidden', '1'::jsonb, '9'::jsonb),
    ('*', 'maintenance_mode', 'hidden', NULL, NULL),
    ('*', 'maintenance_message', 'hidden', NULL, NULL),
    ('PMKP', 'active_program_year', 'editable', '2026'::jsonb, '2027'::jsonb),
    ('PMKP', 'logbook_deadline_day', 'editable', '1'::jsonb, '15'::jsonb),
    ('PMKP', 'cp_min_fill_pct', 'editable', '70'::jsonb, '100'::jsonb),
    ('ADMIN', 'active_program_year', 'editable', '2026'::jsonb, '2027'::jsonb),
    ('ADMIN', 'logbook_deadline_day', 'editable', '1'::jsonb, '15'::jsonb),
    ('ADMIN', 'nara_daily_limit', 'editable', '10'::jsonb, '2000'::jsonb),
    ('ADMIN', 'r2_soft_warn_gb', 'editable', '1'::jsonb, '9'::jsonb),
    ('ADMIN', 'maintenance_mode', 'editable', NULL, NULL),
    ('ADMIN', 'maintenance_message', 'editable', NULL, NULL)
ON CONFLICT (role_code, setting_key) DO NOTHING;

-- ============================================================================
-- ENGINE 1: VALIDASI BULANAN, REKONSILIASI & LOCK PERIODE + 4 UNIT RETENSI
-- ============================================================================

-- Helper: retention-safe profile lookup (Rooms 5, 16, 17, 38 fallback COALESCE to latest active year)
CREATE OR REPLACE FUNCTION aureka_worksheets.fn_effective_room_profiles(
    p_room_id BIGINT,
    p_year INTEGER DEFAULT 2027
) RETURNS TABLE(
    id UUID,
    code TEXT,
    title TEXT,
    profile_year INTEGER,
    effective_from_fallback BOOLEAN,
    measurement_grain TEXT,
    target_text TEXT
)
LANGUAGE sql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
    WITH target_year AS (
        SELECT COALESCE(
            (SELECT p.profile_year
               FROM aureka_quality.indicator_profiles p
              WHERE p.room_id = p_room_id
                AND p.profile_year = p_year
                AND p.is_active
              LIMIT 1),
            (SELECT max(p.profile_year)
               FROM aureka_quality.indicator_profiles p
              WHERE p.room_id = p_room_id
                AND p.is_active)
        ) AS yr
    )
    SELECT
        p.id,
        p.code,
        p.title,
        p.profile_year,
        (p.profile_year IS DISTINCT FROM p_year) AS effective_from_fallback,
        p.measurement_grain,
        coalesce(p.target_text, '') AS target_text
      FROM aureka_quality.indicator_profiles p
      JOIN target_year ty ON ty.yr = p.profile_year
     WHERE p.room_id = p_room_id
       AND p.is_active
     ORDER BY length(p.code), p.code
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_monthly_validation_status(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_year INTEGER := CASE
        WHEN (p_payload->>'year') ~ '^20[2-9][0-9]$' THEN (p_payload->>'year')::integer
        WHEN (p_payload->>'profile_year') ~ '^20[2-9][0-9]$' THEN (p_payload->>'profile_year')::integer
        ELSE extract(year FROM now() AT TIME ZONE 'Asia/Pontianak')::integer
    END;
    v_month INTEGER := CASE
        WHEN (p_payload->>'month') ~ '^(1[0-2]|[1-9])$' THEN (p_payload->>'month')::integer
        ELSE extract(month FROM now() AT TIME ZONE 'Asia/Pontianak')::integer
    END;
    v_room_id BIGINT := CASE
        WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint
        ELSE NULL
    END;
    v_deadline_day INTEGER := 5;
    v_deadline DATE;
    v_today DATE := (now() AT TIME ZONE 'Asia/Pontianak')::date;
    v_rows JSONB;
    v_retention JSONB;
    v_recent_audit JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF NOT ctx.can_read_all THEN
        v_room_id := coalesce(v_room_id, ctx.primary_room_id);
        IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room_id) THEN
            RETURN '{"status":403}'::jsonb;
        END IF;
    END IF;

    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$'
             THEN LEAST(GREATEST((s.value_json#>>'{}')::integer, 1), 28)
             ELSE 5 END,
        5
    ) INTO v_deadline_day
      FROM aureka_auth.system_settings s
     WHERE s.key = 'logbook_deadline_day';

    v_deadline := (make_date(v_year, v_month, 1) + interval '1 month')::date + (v_deadline_day - 1);

    SELECT coalesce(jsonb_agg(item ORDER BY (item->>'room_id')::bigint), '[]'::jsonb)
      INTO v_rows
      FROM (
          SELECT jsonb_build_object(
              'room_id', m.id,
              'room_code', m.code,
              'room_name', m.name,
              'year', v_year,
              'month', v_month,
              'deadline_date', v_deadline,
              'lock_status', coalesce(l.status, CASE WHEN v.id IS NOT NULL THEN 'validated_pmkp' ELSE 'open' END),
              'submitted_at', l.submitted_at,
              'validated_at', coalesce(l.validated_at, v.validated_at),
              'locked_at', l.locked_at,
              'reopen_note', coalesce(l.reopen_note, ''),
              'validated_on_time', coalesce(
                  v.validated_on_time,
                  CASE WHEN coalesce(l.validated_at, v.validated_at) IS NOT NULL
                       THEN (coalesce(l.validated_at, v.validated_at) AT TIME ZONE 'Asia/Pontianak')::date <= v_deadline
                       ELSE v_today <= v_deadline END
              ),
              'timeliness', CASE
                  WHEN coalesce(l.status, '') = 'locked' THEN 'Terkunci'
                  WHEN coalesce(l.validated_at, v.validated_at) IS NOT NULL AND (coalesce(l.validated_at, v.validated_at) AT TIME ZONE 'Asia/Pontianak')::date <= v_deadline THEN 'Tepat Waktu'
                  WHEN coalesce(l.validated_at, v.validated_at) IS NOT NULL THEN 'Terlambat'
                  WHEN v_today > v_deadline THEN 'Lewat Tenggat'
                  ELSE 'Menunggu Validasi'
              END,
              'quality_record_count', coalesce(qr.cnt, 0),
              'clinical_pathway_count', coalesce(cp.cnt, 0),
              'clinical_death_count', coalesce(cd.cnt, 0),
              'reviewed_at', mr.reviewed_at,
              'reconciliation_audit_count', coalesce(ra.cnt, 0),
              'warning_pending_count', coalesce(rw.cnt, 0),
              'is_retention_unit', (m.id IN (5, 16, 17, 38))
          ) AS item
          FROM public.master_rooms m
          LEFT JOIN aureka_quality.monthly_period_locks l
            ON l.room_id = m.id AND l.report_year = v_year AND l.report_month = v_month
          LEFT JOIN aureka_quality.monthly_report_validations v
            ON v.room_id = m.id AND v.report_year = v_year AND v.report_month = v_month
          LEFT JOIN aureka_quality.quality_monthly_reviews mr
            ON mr.room_id = m.id AND mr.review_year = v_year AND mr.review_month = v_month
          LEFT JOIN LATERAL (
              SELECT count(*)::integer AS cnt
                FROM aureka_quality.quality_records q
               WHERE q.room_id = m.id
                 AND q.archived_at IS NULL
                 AND extract(year FROM q.record_date)::integer = v_year
                 AND extract(month FROM q.record_date)::integer = v_month
          ) qr ON true
          LEFT JOIN LATERAL (
              SELECT count(*)::integer AS cnt
                FROM aureka_quality.clinical_pathway_audits c
               WHERE c.room_id = m.id
                 AND extract(year FROM coalesce(c.admission_date, c.created_at::date))::integer = v_year
                 AND extract(month FROM coalesce(c.admission_date, c.created_at::date))::integer = v_month
          ) cp ON true
          LEFT JOIN LATERAL (
              SELECT count(*)::integer AS cnt
                FROM aureka_quality.clinical_death_audits d
               WHERE d.room_id = m.id
                 AND extract(year FROM d.created_at)::integer = v_year
                 AND extract(month FROM d.created_at)::integer = v_month
          ) cd ON true
          LEFT JOIN LATERAL (
              SELECT count(*)::integer AS cnt
                FROM aureka_quality.quality_reconciliation_audit a
               WHERE a.room_id = m.id AND a.profile_year = v_year
          ) ra ON true
          LEFT JOIN LATERAL (
              SELECT count(*)::integer AS cnt
                FROM aureka_quality.quality_reconciliation_warning_reviews w
               WHERE w.room_id = m.id AND w.profile_year = v_year AND w.review_state <> 'resolved'
          ) rw ON true
         WHERE m.is_active
           AND (v_room_id IS NULL OR m.id = v_room_id)
           AND aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, m.id)
      ) sub;

    -- 4 Retention Units check (R05 Farmasi, R16, R17, R38) with 2027 COALESCE fallback
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'room_id', m.id,
        'room_name', m.name,
        'requested_year', v_year,
        'effective_profile_count', (SELECT count(*) FROM aureka_worksheets.fn_effective_room_profiles(m.id, v_year)),
        'used_fallback', EXISTS(SELECT 1 FROM aureka_worksheets.fn_effective_room_profiles(m.id, v_year) f WHERE f.effective_from_fallback)
    ) ORDER BY m.id), '[]'::jsonb)
      INTO v_retention
      FROM public.master_rooms m
     WHERE m.id IN (5, 16, 17, 38);

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', a.id,
        'room_id', a.room_id,
        'action_type', a.action_type,
        'decision_note', a.decision_note,
        'created_at', a.created_at
    ) ORDER BY a.created_at DESC), '[]'::jsonb)
      INTO v_recent_audit
      FROM (
          SELECT * FROM aureka_quality.quality_reconciliation_audit
           WHERE (v_room_id IS NULL OR room_id = v_room_id)
             AND profile_year = v_year
           ORDER BY created_at DESC
           LIMIT 25
      ) a;

    RETURN jsonb_build_object(
        'status', 200,
        'year', v_year,
        'month', v_month,
        'deadline_date', v_deadline,
        'deadline_day', v_deadline_day,
        'role_code', ctx.role_code,
        'can_validate_pmkp', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'VALIDATOR'),
        'can_lock_period', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'DIREKTUR'),
        'can_reopen', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN'),
        'rows', v_rows,
        'retention_units', v_retention,
        'recent_audit', v_recent_audit
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_monthly_validation_submit(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_year INTEGER := CASE
        WHEN (p_payload->>'year') ~ '^20[2-9][0-9]$' THEN (p_payload->>'year')::integer
        ELSE extract(year FROM now() AT TIME ZONE 'Asia/Pontianak')::integer
    END;
    v_month SMALLINT := CASE
        WHEN (p_payload->>'month') ~ '^(1[0-2]|[1-9])$' THEN (p_payload->>'month')::smallint
        ELSE extract(month FROM now() AT TIME ZONE 'Asia/Pontianak')::smallint
    END;
    v_room_id BIGINT := CASE
        WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint
        ELSE NULL
    END;
    v_action TEXT := lower(btrim(coalesce(p_payload->>'action', '')));
    v_note TEXT := left(btrim(coalesce(p_payload->>'note', '')), 1000);
    v_current_status TEXT := 'open';
    v_next_status TEXT;
    v_deadline_day INTEGER := 5;
    v_deadline DATE;
    v_q_cnt INTEGER := 0;
    v_cp_cnt INTEGER := 0;
    v_cd_cnt INTEGER := 0;
    v_on_time BOOLEAN := true;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    v_room_id := coalesce(v_room_id, ctx.primary_room_id);
    IF v_room_id IS NULL OR NOT EXISTS (SELECT 1 FROM public.master_rooms WHERE id = v_room_id AND is_active) THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Unit kerja wajib dipilih untuk validasi bulanan.');
    END IF;

    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room_id) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_action NOT IN ('submit_unit', 'validate_pmkp', 'lock_period', 'reopen_superadmin') THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Aksi validasi tidak valid.');
    END IF;

    IF v_action = 'validate_pmkp' AND ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'VALIDATOR') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    IF v_action = 'lock_period' AND ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'DIREKTUR') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    IF v_action = 'reopen_superadmin' AND ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    IF v_action = 'reopen_superadmin' AND v_note = '' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Alasan pembukaan kembali periode terkunci wajib diisi.');
    END IF;

    SELECT coalesce(status, 'open') INTO v_current_status
      FROM aureka_quality.monthly_period_locks
     WHERE room_id = v_room_id AND report_year = v_year AND report_month = v_month;

    IF v_current_status = 'locked' AND v_action <> 'reopen_superadmin' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Periode sudah terkunci. Hanya Superadmin yang dapat membuka kembali.');
    END IF;

    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$'
             THEN LEAST(GREATEST((s.value_json#>>'{}')::integer, 1), 28)
             ELSE 5 END, 5
    ) INTO v_deadline_day FROM aureka_auth.system_settings s WHERE s.key = 'logbook_deadline_day';

    v_deadline := (make_date(v_year, v_month::integer, 1) + interval '1 month')::date + (v_deadline_day - 1);
    v_on_time := (now() AT TIME ZONE 'Asia/Pontianak')::date <= v_deadline;

    SELECT count(*)::integer INTO v_q_cnt
      FROM aureka_quality.quality_records
     WHERE room_id = v_room_id AND archived_at IS NULL
       AND extract(year FROM record_date)::integer = v_year
       AND extract(month FROM record_date)::integer = v_month;
    SELECT count(*)::integer INTO v_cp_cnt
      FROM aureka_quality.clinical_pathway_audits
     WHERE room_id = v_room_id
       AND extract(year FROM coalesce(admission_date, created_at::date))::integer = v_year
       AND extract(month FROM coalesce(admission_date, created_at::date))::integer = v_month;
    SELECT count(*)::integer INTO v_cd_cnt
      FROM aureka_quality.clinical_death_audits
     WHERE room_id = v_room_id
       AND extract(year FROM created_at)::integer = v_year
       AND extract(month FROM created_at)::integer = v_month;

    v_next_status := CASE v_action
        WHEN 'submit_unit' THEN 'submitted_unit'
        WHEN 'validate_pmkp' THEN 'validated_pmkp'
        WHEN 'lock_period' THEN 'locked'
        ELSE 'open'
    END;

    INSERT INTO aureka_quality.monthly_period_locks (
        room_id, report_year, report_month, status,
        submitted_by, submitted_at, validated_by, validated_at, locked_by, locked_at, reopen_note, updated_at
    ) VALUES (
        v_room_id, v_year, v_month, v_next_status,
        CASE WHEN v_action = 'submit_unit' THEN ctx.actor_id ELSE NULL END,
        CASE WHEN v_action = 'submit_unit' THEN now() ELSE NULL END,
        CASE WHEN v_action IN ('validate_pmkp', 'lock_period') THEN ctx.actor_id ELSE NULL END,
        CASE WHEN v_action IN ('validate_pmkp', 'lock_period') THEN now() ELSE NULL END,
        CASE WHEN v_action = 'lock_period' THEN ctx.actor_id ELSE NULL END,
        CASE WHEN v_action = 'lock_period' THEN now() ELSE NULL END,
        v_note,
        now()
    )
    ON CONFLICT (room_id, report_year, report_month) DO UPDATE SET
        status = EXCLUDED.status,
        submitted_by = CASE WHEN v_action = 'submit_unit' THEN ctx.actor_id ELSE aureka_quality.monthly_period_locks.submitted_by END,
        submitted_at = CASE WHEN v_action = 'submit_unit' THEN now() ELSE aureka_quality.monthly_period_locks.submitted_at END,
        validated_by = CASE WHEN v_action IN ('validate_pmkp', 'lock_period') THEN ctx.actor_id ELSE aureka_quality.monthly_period_locks.validated_by END,
        validated_at = CASE WHEN v_action IN ('validate_pmkp', 'lock_period') THEN now() ELSE aureka_quality.monthly_period_locks.validated_at END,
        locked_by = CASE WHEN v_action = 'lock_period' THEN ctx.actor_id WHEN v_action = 'reopen_superadmin' THEN NULL ELSE aureka_quality.monthly_period_locks.locked_by END,
        locked_at = CASE WHEN v_action = 'lock_period' THEN now() WHEN v_action = 'reopen_superadmin' THEN NULL ELSE aureka_quality.monthly_period_locks.locked_at END,
        reopen_note = CASE WHEN v_note <> '' THEN v_note ELSE aureka_quality.monthly_period_locks.reopen_note END,
        updated_at = now();

    IF v_action IN ('validate_pmkp', 'lock_period') THEN
        IF EXISTS (
            SELECT 1 FROM aureka_quality.monthly_report_validations
             WHERE room_id = v_room_id AND report_year = v_year AND report_month = v_month
        ) THEN
            UPDATE aureka_quality.monthly_report_validations
               SET quality_record_count = v_q_cnt,
                   clinical_pathway_count = v_cp_cnt,
                   clinical_death_count = v_cd_cnt,
                   total_record_count = v_q_cnt + v_cp_cnt + v_cd_cnt,
                   deadline_date = v_deadline,
                   validated_by = ctx.actor_id,
                   validated_at = now(),
                   validated_on_time = v_on_time
             WHERE room_id = v_room_id AND report_year = v_year AND report_month = v_month;
        ELSE
            INSERT INTO aureka_quality.monthly_report_validations (
                id, room_id, report_year, report_month,
                quality_record_count, clinical_pathway_count, clinical_death_count, total_record_count,
                deadline_date, validated_by, validated_at, validated_on_time
            ) VALUES (
                gen_random_uuid(), v_room_id, v_year, v_month,
                v_q_cnt, v_cp_cnt, v_cd_cnt, v_q_cnt + v_cp_cnt + v_cd_cnt,
                v_deadline, ctx.actor_id, now(), v_on_time
            );
        END IF;
    END IF;

    INSERT INTO aureka_quality.quality_reconciliation_audit (
        id, room_id, profile_year, action_type, decision_note, before_json, after_json, actor_id
    ) VALUES (
        gen_random_uuid(),
        v_room_id,
        v_year,
        v_action,
        coalesce(NULLIF(v_note, ''), 'Transisi status validasi bulanan'),
        jsonb_build_object('status', v_current_status, 'month', v_month),
        jsonb_build_object('status', v_next_status, 'month', v_month, 'validated_on_time', v_on_time, 'total_records', v_q_cnt + v_cp_cnt + v_cd_cnt),
        ctx.actor_id
    );

    RETURN jsonb_build_object(
        'status', 200,
        'room_id', v_room_id,
        'year', v_year,
        'month', v_month,
        'lock_status', v_next_status,
        'validated_on_time', v_on_time,
        'deadline_date', v_deadline,
        'message', 'Status validasi bulanan berhasil diperbarui menjadi ' || v_next_status || '.'
    );
END
$fn$;

-- ============================================================================
-- ENGINE 2: UNIFIED IMPORT CENTER & ALIAS MERGE SDM
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_import_batches_list(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_module TEXT := lower(btrim(coalesce(p_payload->>'module', 'all')));
    v_year INTEGER := CASE
        WHEN (p_payload->>'year') ~ '^20[2-9][0-9]$' THEN (p_payload->>'year')::integer
        WHEN (p_payload->>'profile_year') ~ '^20[2-9][0-9]$' THEN (p_payload->>'profile_year')::integer
        ELSE 2026
    END;
    v_quality_batches JSONB;
    v_realcost_batches JSONB;
    v_mappings JSONB;
    v_receipts JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', b.id,
        'room_id', b.room_id,
        'room_name', coalesce(m.name, 'Unit #' || b.room_id),
        'profile_year', b.profile_year,
        'importer_key', b.importer_key,
        'file_name', b.file_name,
        'file_sha256', left(b.file_sha256, 16),
        'import_mode', b.import_mode,
        'expected_rows', b.expected_rows,
        'error_count', b.error_count,
        'status', b.status,
        'summary', b.summary_json,
        'created_at', b.created_at,
        'committed_at', b.committed_at,
        'errors', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'row', e.source_row, 'field', e.field_key, 'code', e.error_code, 'message', e.message
            ) ORDER BY e.source_row NULLS LAST)
              FROM (SELECT * FROM aureka_quality.quality_import_batch_errors WHERE batch_id = b.id LIMIT 20) e
        ), '[]'::jsonb)
    ) ORDER BY b.created_at DESC), '[]'::jsonb)
      INTO v_quality_batches
      FROM (
          SELECT * FROM aureka_quality.quality_import_batches
           WHERE profile_year = v_year
             AND (v_module IN ('all', 'quality', 'excel') OR importer_key = v_module)
             AND aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, room_id)
           ORDER BY created_at DESC LIMIT 40
      ) b
      LEFT JOIN public.master_rooms m ON m.id = b.room_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', r.id,
        'room_id', r.room_id,
        'fiscal_year', r.fiscal_year,
        'source_filename', r.source_filename,
        'source_sha256', left(coalesce(r.source_sha256, ''), 16),
        'row_count', r.row_count,
        'status', r.status,
        'created_at', r.created_at
    ) ORDER BY r.created_at DESC), '[]'::jsonb)
      INTO v_realcost_batches
      FROM (
          SELECT * FROM aureka_quality.realcost_import_batches
           WHERE fiscal_year = v_year
             AND v_module IN ('all', 'realcost')
           ORDER BY created_at DESC LIMIT 20
      ) r;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', hm.id,
        'room_id', hm.room_id,
        'importer_key', hm.importer_key,
        'source_header', hm.source_header,
        'target_key', hm.target_key,
        'target_label', hm.target_label,
        'mapping_status', hm.mapping_status
    ) ORDER BY hm.updated_at DESC), '[]'::jsonb)
      INTO v_mappings
      FROM (
          SELECT * FROM aureka_quality.quality_excel_header_mappings
           WHERE profile_year = v_year
           ORDER BY updated_at DESC LIMIT 60
      ) hm;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', ur.id,
        'module_key', ur.module_key,
        'profile_year', ur.profile_year,
        'file_sha256', left(ur.file_sha256, 16),
        'expected_rows', ur.expected_rows,
        'inserted_rows', ur.inserted_rows,
        'updated_rows', ur.updated_rows,
        'unchanged_rows', ur.unchanged_rows,
        'created_at', ur.created_at
    ) ORDER BY ur.created_at DESC), '[]'::jsonb)
      INTO v_receipts
      FROM (
          SELECT * FROM aureka_quality.unified_import_receipts
           WHERE profile_year = v_year
           ORDER BY created_at DESC LIMIT 30
      ) ur;

    RETURN jsonb_build_object(
        'status', 200,
        'year', v_year,
        'module', v_module,
        'quality_batches', v_quality_batches,
        'realcost_batches', v_realcost_batches,
        'header_mappings', v_mappings,
        'receipts', v_receipts
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_import_batch_stage_commit(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_module TEXT := lower(btrim(coalesce(p_payload->>'module', 'quality')));
    v_year INTEGER := CASE
        WHEN (p_payload->>'profile_year') ~ '^20[2-9][0-9]$' THEN (p_payload->>'profile_year')::integer
        ELSE 2026
    END;
    v_room_id BIGINT := CASE
        WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint
        ELSE NULL
    END;
    v_file_name TEXT := left(btrim(coalesce(p_payload->>'file_name', 'import.csv')), 200);
    v_file_sha TEXT := lower(btrim(coalesce(p_payload->>'file_sha256', '')));
    v_mode TEXT := CASE WHEN lower(coalesce(p_payload->>'action', 'stage')) = 'commit' THEN 'committed' ELSE 'staged' END;
    v_rows JSONB := CASE WHEN jsonb_typeof(p_payload->'rows') = 'array' THEN p_payload->'rows' ELSE '[]'::jsonb END;
    v_mappings JSONB := CASE WHEN jsonb_typeof(p_payload->'mappings') = 'array' THEN p_payload->'mappings' ELSE '[]'::jsonb END;
    v_errors JSONB := CASE WHEN jsonb_typeof(p_payload->'errors') = 'array' THEN p_payload->'errors' ELSE '[]'::jsonb END;
    v_expected INTEGER := GREATEST(coalesce((p_payload->>'expected_rows')::integer, jsonb_array_length(v_rows)), 0);
    v_existing_id UUID;
    v_batch_id UUID;
    v_err RECORD;
    v_map RECORD;
    v_err_count INTEGER := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    v_room_id := coalesce(v_room_id, ctx.primary_room_id, 1);
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room_id) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_file_sha = '' OR v_file_sha !~ '^[a-f0-9]{64}$' THEN
        v_file_sha := encode(sha256(convert_to(v_module || ':' || v_year || ':' || v_room_id || ':' || v_file_name || ':' || v_rows::text, 'UTF8')), 'hex');
    END IF;

    IF v_module = 'realcost' THEN
        SELECT id INTO v_existing_id
          FROM aureka_quality.realcost_import_batches
         WHERE fiscal_year = v_year AND source_sha256 = v_file_sha
         LIMIT 1;
        IF v_existing_id IS NOT NULL THEN
            RETURN jsonb_build_object(
                'status', 200,
                'idempotent_hit', true,
                'batch_id', v_existing_id,
                'module', 'realcost',
                'message', 'Berkas Realcost dengan SHA-256 yang sama sudah pernah diproses (idempoten).'
            );
        END IF;

        v_batch_id := gen_random_uuid();
        INSERT INTO aureka_quality.realcost_import_batches (
            id, room_id, fiscal_year, source_filename, source_bucket, source_object_path,
            source_sha256, mapping_json, validation_json, status, row_count, created_by
        ) VALUES (
            v_batch_id, v_room_id, v_year, v_file_name, 'import-staging', 'realcost/' || v_year || '/' || v_file_sha,
            v_file_sha, v_mappings, jsonb_build_object('errors', v_errors), v_mode, v_expected, ctx.actor_id
        );

        INSERT INTO aureka_quality.unified_import_receipts (
            id, actor_id, module_key, profile_year, file_sha256, payload_sha256,
            expected_rows, inserted_rows, updated_rows, unchanged_rows
        ) VALUES (
            gen_random_uuid(), ctx.actor_id, 'realcost', v_year, v_file_sha, v_file_sha,
            v_expected, CASE WHEN v_mode = 'committed' THEN v_expected ELSE 0 END, 0, 0
        );

        RETURN jsonb_build_object(
            'status', 200,
            'idempotent_hit', false,
            'batch_id', v_batch_id,
            'file_sha256', v_file_sha,
            'batch_status', v_mode,
            'expected_rows', v_expected,
            'message', 'Batch impor Realcost berhasil disimpan (' || v_mode || ').'
        );
    END IF;

    -- Quality / Excel idempotent check by file_sha256 + room + year
    SELECT id INTO v_existing_id
      FROM aureka_quality.quality_import_batches
     WHERE room_id = v_room_id AND profile_year = v_year AND file_sha256 = v_file_sha
     LIMIT 1;

    IF v_existing_id IS NOT NULL THEN
        IF v_mode = 'committed' THEN
            UPDATE aureka_quality.quality_import_batches
               SET status = 'committed', committed_by = ctx.actor_id, committed_at = now(), updated_at = now()
             WHERE id = v_existing_id AND status <> 'committed';
        END IF;
        RETURN jsonb_build_object(
            'status', 200,
            'idempotent_hit', true,
            'batch_id', v_existing_id,
            'file_sha256', v_file_sha,
            'batch_status', v_mode,
            'message', 'Berkas dengan sidik SHA-256 yang sama sudah terdaftar (aman idempoten, tanpa duplikasi).'
        );
    END IF;

    v_batch_id := gen_random_uuid();
    v_err_count := jsonb_array_length(v_errors);

    INSERT INTO aureka_quality.quality_import_batches (
        id, room_id, profile_year, importer_key, file_name, file_sha256,
        import_mode, data_mode, expected_rows, profile_payload, status,
        summary_json, error_count, created_by, committed_by, committed_at
    ) VALUES (
        v_batch_id, v_room_id, v_year, v_module, v_file_name, v_file_sha,
        'unified_csv_excel', 'append_idempotent', v_expected,
        jsonb_build_object('mappings_count', jsonb_array_length(v_mappings)),
        v_mode,
        jsonb_build_object('expected_rows', v_expected, 'valid_rows', GREATEST(v_expected - v_err_count, 0), 'error_rows', v_err_count),
        v_err_count,
        ctx.actor_id,
        CASE WHEN v_mode = 'committed' THEN ctx.actor_id ELSE NULL END,
        CASE WHEN v_mode = 'committed' THEN now() ELSE NULL END
    );

    -- Persist row errors (bounded to 100)
    FOR v_err IN
        SELECT elem FROM jsonb_array_elements(v_errors) WITH ORDINALITY AS t(elem, ord) WHERE ord <= 100
    LOOP
        INSERT INTO aureka_quality.quality_import_batch_errors (
            id, batch_id, source_sheet, source_row, field_key, error_code, message
        ) VALUES (
            gen_random_uuid(),
            v_batch_id,
            coalesce(v_err.elem->>'sheet', 'Sheet1'),
            CASE WHEN (v_err.elem->>'row') ~ '^[0-9]+$' THEN (v_err.elem->>'row')::integer ELSE NULL END,
            left(coalesce(v_err.elem->>'field', ''), 80),
            left(coalesce(v_err.elem->>'code', 'validation_error'), 60),
            left(coalesce(v_err.elem->>'message', 'Format baris tidak valid'), 300)
        );
    END LOOP;

    -- Save confirmed header mappings (bounded to 50)
    FOR v_map IN
        SELECT elem FROM jsonb_array_elements(v_mappings) WITH ORDINALITY AS t(elem, ord) WHERE ord <= 50
    LOOP
        IF coalesce(btrim(v_map.elem->>'source_header'), '') <> '' AND coalesce(btrim(v_map.elem->>'target_key'), '') <> '' THEN
            INSERT INTO aureka_quality.quality_excel_header_mappings (
                id, room_id, profile_year, importer_key, target_type, target_key, target_label,
                source_header, occurrence, transform_json, mapping_status, created_by, updated_by
            ) VALUES (
                gen_random_uuid(), v_room_id, v_year, v_module,
                coalesce(v_map.elem->>'target_type', 'field'),
                left(v_map.elem->>'target_key', 100),
                left(coalesce(v_map.elem->>'target_label', v_map.elem->>'target_key'), 160),
                left(v_map.elem->>'source_header', 160),
                1, '{}'::jsonb, 'confirmed', ctx.actor_id, ctx.actor_id
            )
            ON CONFLICT DO NOTHING;
        END IF;
    END LOOP;

    INSERT INTO aureka_quality.unified_import_receipts (
        id, actor_id, module_key, profile_year, file_sha256, payload_sha256,
        expected_rows, inserted_rows, updated_rows, unchanged_rows
    ) VALUES (
        gen_random_uuid(), ctx.actor_id, v_module, v_year, v_file_sha, v_file_sha,
        v_expected,
        CASE WHEN v_mode = 'committed' THEN GREATEST(v_expected - v_err_count, 0) ELSE 0 END,
        0, 0
    );

    RETURN jsonb_build_object(
        'status', 200,
        'idempotent_hit', false,
        'batch_id', v_batch_id,
        'file_sha256', v_file_sha,
        'batch_status', v_mode,
        'expected_rows', v_expected,
        'error_count', v_err_count,
        'message', 'Batch impor berhasil dicatat (' || v_mode || ', ' || v_expected || ' baris).'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_staff_alias_candidates(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_clusters JSONB;
    v_directory JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    -- Group active staff_directory records by stripped core name (ignoring titles/degrees/punctuation)
    WITH cleaned AS (
        SELECT
            s.id,
            s.employee_code,
            s.display_name,
            s.normalized_name,
            s.profession_group,
            s.source_unit,
            s.directory_status,
            btrim(regexp_replace(
                regexp_replace(
                    lower(coalesce(s.display_name, s.normalized_name)),
                    '\m(dr|drg|ns|ners|prof|sp\.[a-z]+|sp|s\.kep|s\.farm|apt|s\.tr\.gz|a\.md\.kep|a\.md|m\.kes|mars|s\.km|s\.si|m\.sc|subsp|k)\M',
                    ' ',
                    'g'
                ),
                '[^a-z]+',
                ' ',
                'g'
            )) AS core_key,
            (SELECT count(*)::integer FROM aureka_quality.quality_record_staff_attributions a WHERE a.staff_id = s.id) AS attr_count,
            (SELECT count(*)::integer FROM aureka_quality.oppe_assessments o WHERE o.staff_id = s.id) AS oppe_count
          FROM aureka_quality.staff_directory s
         WHERE s.directory_status <> 'merged_alias'
    ),
    grouped AS (
        SELECT
            c.core_key,
            count(*) AS member_count,
            jsonb_agg(jsonb_build_object(
                'id', c.id,
                'employee_code', c.employee_code,
                'display_name', c.display_name,
                'profession_group', c.profession_group,
                'source_unit', c.source_unit,
                'attr_count', c.attr_count,
                'oppe_count', c.oppe_count
            ) ORDER BY (c.attr_count + c.oppe_count) DESC, length(c.display_name) DESC) AS members
          FROM cleaned c
         WHERE length(c.core_key) >= 4
         GROUP BY c.core_key
        HAVING count(*) > 1
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'core_key', g.core_key,
        'member_count', g.member_count,
        'members', g.members
    ) ORDER BY g.member_count DESC, g.core_key), '[]'::jsonb)
      INTO v_clusters
      FROM grouped g;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'employee_code', s.employee_code,
        'display_name', s.display_name,
        'profession_group', s.profession_group,
        'source_unit', s.source_unit,
        'directory_status', s.directory_status
    ) ORDER BY s.display_name), '[]'::jsonb)
      INTO v_directory
      FROM (
          SELECT * FROM aureka_quality.staff_directory
           WHERE directory_status <> 'merged_alias'
           ORDER BY display_name
           LIMIT 300
      ) s;

    RETURN jsonb_build_object(
        'status', 200,
        'can_merge', ctx.is_admin_or_pmkp,
        'clusters', v_clusters,
        'directory', v_directory
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_staff_alias_merge(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_canonical_txt TEXT := btrim(coalesce(p_payload->>'canonical_staff_id', ''));
    v_canonical_id UUID;
    v_dup_arr JSONB := CASE WHEN jsonb_typeof(p_payload->'duplicate_ids') = 'array' THEN p_payload->'duplicate_ids' ELSE '[]'::jsonb END;
    v_dup_txt TEXT;
    v_dup_id UUID;
    v_moved_attr INTEGER := 0;
    v_moved_entity INTEGER := 0;
    v_moved_oppe INTEGER := 0;
    v_merged_count INTEGER := 0;
    v_rows INTEGER := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN RETURN '{"status":403}'::jsonb; END IF;

    IF v_canonical_txt !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'ID staf kanonik tidak valid.');
    END IF;
    v_canonical_id := v_canonical_txt::uuid;
    IF NOT EXISTS (SELECT 1 FROM aureka_quality.staff_directory WHERE id = v_canonical_id AND directory_status <> 'merged_alias') THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Staf kanonik tidak ditemukan.');
    END IF;

    FOR v_dup_txt IN SELECT jsonb_array_elements_text(v_dup_arr) LOOP
        IF v_dup_txt !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
            CONTINUE;
        END IF;
        v_dup_id := v_dup_txt::uuid;
        IF v_dup_id = v_canonical_id THEN
            CONTINUE;
        END IF;
        IF NOT EXISTS (SELECT 1 FROM aureka_quality.staff_directory WHERE id = v_dup_id) THEN
            CONTINUE;
        END IF;

        -- Re-point quality_record_staff_attributions without breaking uniqueness
        BEGIN
            UPDATE aureka_quality.quality_record_staff_attributions q
               SET staff_id = v_canonical_id, updated_by = ctx.actor_id, updated_at = now()
             WHERE q.staff_id = v_dup_id
               AND NOT EXISTS (
                   SELECT 1 FROM aureka_quality.quality_record_staff_attributions ex
                    WHERE ex.record_id = q.record_id
                      AND ex.staff_id = v_canonical_id
                      AND ex.field_key = q.field_key
                      AND ex.attribution_type = q.attribution_type
               );
            GET DIAGNOSTICS v_rows = ROW_COUNT;
            v_moved_attr := v_moved_attr + v_rows;
        EXCEPTION WHEN unique_violation THEN
            NULL;
        END;

        BEGIN
            UPDATE aureka_quality.staff_entity_attributions e
               SET staff_id = v_canonical_id, updated_by = ctx.actor_id, updated_at = now()
             WHERE e.staff_id = v_dup_id
               AND NOT EXISTS (
                   SELECT 1 FROM aureka_quality.staff_entity_attributions ex
                    WHERE ex.entity_type = e.entity_type
                      AND ex.entity_id = e.entity_id
                      AND ex.staff_id = v_canonical_id
                      AND ex.field_key = e.field_key
               );
            GET DIAGNOSTICS v_rows = ROW_COUNT;
            v_moved_entity := v_moved_entity + v_rows;
        EXCEPTION WHEN unique_violation THEN
            NULL;
        END;

        UPDATE aureka_quality.oppe_assessments
           SET staff_id = v_canonical_id, updated_by = ctx.actor_id, updated_at = now()
         WHERE staff_id = v_dup_id;
        GET DIAGNOSTICS v_rows = ROW_COUNT;
        v_moved_oppe := v_moved_oppe + v_rows;

        -- Preserve record & audit history (never DELETE)
        UPDATE aureka_quality.staff_directory
           SET directory_status = 'merged_alias',
               review_note = left(coalesce(NULLIF(review_note, ''), '') || ' [Merged into ' || v_canonical_id::text || ' at ' || to_char(now(), 'YYYY-MM-DD HH24:MI') || ']', 500),
               updated_by = ctx.actor_id,
               updated_at = now()
         WHERE id = v_dup_id;

        v_merged_count := v_merged_count + 1;
    END LOOP;

    IF v_merged_count = 0 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Pilih minimal satu alias staf duplikat untuk digabung.');
    END IF;

    INSERT INTO aureka_governance.audit_log (
        id, actor_id, actor_name, actor_role, action, object_type, object_id, after_json
    ) VALUES (
        gen_random_uuid(), ctx.actor_id, ctx.full_name, ctx.role_code,
        'staff_alias_merge', 'staff_directory', v_canonical_id::text,
        jsonb_build_object(
            'canonical_staff_id', v_canonical_id,
            'duplicate_ids', v_dup_arr,
            'merged_count', v_merged_count,
            'moved_attributions', v_moved_attr,
            'moved_entities', v_moved_entity,
            'moved_oppe', v_moved_oppe
        )
    );

    RETURN jsonb_build_object(
        'status', 200,
        'canonical_staff_id', v_canonical_id,
        'merged_count', v_merged_count,
        'moved_attributions', v_moved_attr,
        'moved_oppe', v_moved_oppe,
        'message', format('Berhasil menggabungkan %s alias staf (atribusi dipindah: %s, OPPE: %s).', v_merged_count, v_moved_attr, v_moved_oppe)
    );
END
$fn$;

-- ============================================================================
-- ENGINE 3: QR LAPOR IKP ANONIM PER RUANGAN + TRIAGE KPRS
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_ikp_links_list(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_links JSONB;
    v_pending_count INTEGER := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'room_id', m.id,
        'room_code', m.code,
        'room_name', m.name,
        'link_id', l.id,
        'token', l.token,
        'is_active', coalesce(l.is_active, false),
        'created_at', l.created_at,
        'pending_reports', coalesce(pr.cnt, 0)
    ) ORDER BY m.id), '[]'::jsonb)
      INTO v_links
      FROM public.master_rooms m
      LEFT JOIN LATERAL (
          SELECT * FROM aureka_patient_safety.public_report_links x
           WHERE x.room_id = m.id AND x.is_active
           ORDER BY x.created_at DESC LIMIT 1
      ) l ON true
      LEFT JOIN LATERAL (
          SELECT count(*)::integer AS cnt
            FROM aureka_patient_safety.public_incident_reports r
           WHERE r.room_id = m.id AND r.status = 'pending_triage'
      ) pr ON true
     WHERE m.is_active
       AND (v_room_id IS NULL OR m.id = v_room_id)
       AND aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, m.id);

    SELECT count(*)::integer INTO v_pending_count
      FROM aureka_patient_safety.public_incident_reports
     WHERE status = 'pending_triage';

    RETURN jsonb_build_object(
        'status', 200,
        'can_rotate', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'PIC'),
        'can_triage', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP'),
        'pending_triage_total', v_pending_count,
        'rows', v_links
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_ikp_link_rotate(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room_name TEXT;
    v_token TEXT;
    v_link_id BIGINT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    v_room_id := coalesce(v_room_id, ctx.primary_room_id);
    IF v_room_id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Unit ruangan wajib dipilih.');
    END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room_id) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    SELECT name INTO v_room_name FROM public.master_rooms WHERE id = v_room_id AND is_active;
    IF v_room_name IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Ruangan tidak ditemukan.');
    END IF;

    UPDATE aureka_patient_safety.public_report_links
       SET is_active = false
     WHERE room_id = v_room_id AND is_active;

    v_token := lower(replace(gen_random_uuid()::text, '-', ''));
    INSERT INTO aureka_patient_safety.public_report_links (room_id, token, is_active, created_by)
    VALUES (v_room_id, v_token, true, ctx.actor_id)
    RETURNING id INTO v_link_id;

    RETURN jsonb_build_object(
        'status', 200,
        'link_id', v_link_id,
        'room_id', v_room_id,
        'room_name', v_room_name,
        'token', v_token,
        'public_path', '#/lapor-ikp/' || v_token,
        'message', 'Token QR IKP ruangan berhasil diperbarui.'
    );
END
$fn$;

-- PUBLIC (No login required): lookup room info or submit anonymous IKP report via QR token
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_ikp_submit(
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_action TEXT := lower(btrim(coalesce(p_payload->>'action', 'submit')));
    v_token TEXT := btrim(coalesce(p_payload->>'token', ''));
    v_ip_hash TEXT := coalesce(NULLIF(btrim(p_payload->>'ip_hash'), ''), encode(sha256(convert_to('anon:' || v_token, 'UTF8')), 'hex'));
    v_link RECORD;
    v_hits INTEGER := 0;
    v_summary TEXT := left(btrim(coalesce(p_payload->>'summary', '')), 2000);
    v_incident_type TEXT := left(btrim(coalesce(p_payload->>'incident_type', 'KNC')), 80);
    v_incident_date TEXT := left(btrim(coalesce(p_payload->>'incident_date', to_char(now() AT TIME ZONE 'Asia/Pontianak', 'YYYY-MM-DD'))), 20);
    v_incident_time TEXT := left(btrim(coalesce(p_payload->>'incident_time', to_char(now() AT TIME ZONE 'Asia/Pontianak', 'HH24:MI'))), 10);
    v_chronology TEXT := left(btrim(coalesce(p_payload->>'chronology', '')), 3000);
    v_immediate_action TEXT := left(btrim(coalesce(p_payload->>'immediate_action', '')), 1500);
    v_reporter_role TEXT := left(btrim(coalesce(p_payload->>'reporter_role', 'Anonim')), 80);
    v_report_id UUID := gen_random_uuid();
    v_ticket TEXT;
BEGIN
    IF v_token = '' OR length(v_token) > 128 OR v_token !~ '^[A-Za-z0-9_-]+$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Token QR ruangan tidak valid.');
    END IF;

    SELECT l.id, l.room_id, m.name AS room_name
      INTO v_link
      FROM aureka_patient_safety.public_report_links l
      JOIN public.master_rooms m ON m.id = l.room_id AND m.is_active
     WHERE l.token = v_token AND l.is_active
     LIMIT 1;

    IF v_link.id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Tautan QR Lapor IKP tidak ditemukan atau sudah dinonaktifkan.');
    END IF;

    IF v_action = 'lookup' THEN
        RETURN jsonb_build_object(
            'status', 200,
            'valid', true,
            'room_id', v_link.room_id,
            'room_name', v_link.room_name
        );
    END IF;

    -- Rate limit via aureka_private.public_auth_rate_windows (max 10 per 15 min window)
    INSERT INTO aureka_private.public_auth_rate_windows (bucket, subject_hash, window_start, hit_count)
    VALUES ('public_ikp', left(v_ip_hash, 64), now(), 1)
    ON CONFLICT (bucket, subject_hash) DO UPDATE SET
        hit_count = CASE
            WHEN aureka_private.public_auth_rate_windows.window_start <= now() - interval '15 minutes' THEN 1
            ELSE LEAST(aureka_private.public_auth_rate_windows.hit_count + 1, 10000)
        END,
        window_start = CASE
            WHEN aureka_private.public_auth_rate_windows.window_start <= now() - interval '15 minutes' THEN now()
            ELSE aureka_private.public_auth_rate_windows.window_start
        END
    RETURNING hit_count INTO v_hits;

    IF v_hits > 10 THEN
        RETURN jsonb_build_object('status', 429, 'error', 'Batas pengiriman sementara tercapai. Silakan coba lagi beberapa menit kemudian.');
    END IF;

    IF length(v_summary) < 5 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Ringkasan insiden wajib diisi minimal 5 karakter.');
    END IF;

    v_ticket := 'IKP-QR-' || upper(substr(replace(v_report_id::text, '-', ''), 1, 8));

    INSERT INTO aureka_patient_safety.public_incident_reports (
        id, link_id, room_id, payload, status
    ) VALUES (
        v_report_id,
        v_link.id,
        v_link.room_id,
        jsonb_build_object(
            'ticket_code', v_ticket,
            'room_name', v_link.room_name,
            'incident_type', v_incident_type,
            'incident_date', v_incident_date,
            'incident_time', v_incident_time,
            'summary', v_summary,
            'chronology', v_chronology,
            'immediate_action', v_immediate_action,
            'reporter_role', v_reporter_role,
            'anonymous', true
        ),
        'pending_triage'
    );

    RETURN jsonb_build_object(
        'status', 200,
        'ticket_code', v_ticket,
        'room_name', v_link.room_name,
        'triage_status', 'pending_triage',
        'message', 'Laporan IKP anonim diterima dan masuk antrean verifikasi KPRS.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_ikp_triage(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_action TEXT := lower(btrim(coalesce(p_payload->>'action', 'list')));
    v_report_id_txt TEXT := btrim(coalesce(p_payload->>'report_id', ''));
    v_report_id UUID;
    v_decision TEXT := lower(btrim(coalesce(p_payload->>'decision', '')));
    v_note TEXT := left(btrim(coalesce(p_payload->>'note', '')), 1000);
    v_rep RECORD;
    v_inc_id UUID;
    v_inc_code TEXT;
    v_rows JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_action = 'list' AND v_decision = '' THEN
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', r.id,
            'room_id', r.room_id,
            'room_name', coalesce(m.name, r.payload->>'room_name', 'Unit #' || r.room_id),
            'ticket_code', coalesce(r.payload->>'ticket_code', left(r.id::text, 8)),
            'incident_type', coalesce(r.payload->>'incident_type', 'IKP'),
            'incident_date', coalesce(r.payload->>'incident_date', to_char(r.created_at, 'YYYY-MM-DD')),
            'summary', coalesce(r.payload->>'summary', ''),
            'chronology', coalesce(r.payload->>'chronology', ''),
            'immediate_action', coalesce(r.payload->>'immediate_action', ''),
            'reporter_role', coalesce(r.payload->>'reporter_role', 'Anonim'),
            'status', r.status,
            'incident_id', r.incident_id,
            'created_at', r.created_at,
            'processed_at', r.processed_at
        ) ORDER BY (r.status = 'pending_triage') DESC, r.created_at DESC), '[]'::jsonb)
          INTO v_rows
          FROM (
              SELECT * FROM aureka_patient_safety.public_incident_reports
               WHERE aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, room_id)
               ORDER BY created_at DESC LIMIT 80
          ) r
          LEFT JOIN public.master_rooms m ON m.id = r.room_id;

        RETURN jsonb_build_object(
            'status', 200,
            'can_triage', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP'),
            'rows', v_rows
        );
    END IF;

    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    IF v_decision NOT IN ('accept', 'reject') THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Keputusan triage wajib accept atau reject.');
    END IF;
    IF v_report_id_txt !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'ID laporan publik tidak valid.');
    END IF;
    v_report_id := v_report_id_txt::uuid;

    SELECT r.*, m.name AS room_name
      INTO v_rep
      FROM aureka_patient_safety.public_incident_reports r
      LEFT JOIN public.master_rooms m ON m.id = r.room_id
     WHERE r.id = v_report_id;

    IF v_rep.id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Laporan publik tidak ditemukan.');
    END IF;
    IF v_rep.status <> 'pending_triage' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Laporan ini sudah diproses triage sebelumnya.');
    END IF;

    IF v_decision = 'accept' THEN
        v_inc_id := gen_random_uuid();
        v_inc_code := 'IKP-' || to_char(now() AT TIME ZONE 'Asia/Pontianak', 'YYYYMMDD') || '-' || upper(substr(replace(v_inc_id::text, '-', ''), 1, 4));
        INSERT INTO aureka_patient_safety.incidents (
            id, incident_code, incident_date, unit_name, incident_type, summary,
            status, form_data, created_by, submitted_at, room_id
        ) VALUES (
            v_inc_id,
            v_inc_code,
            CASE WHEN pg_input_is_valid(coalesce(v_rep.payload->>'incident_date', ''), 'date')
                 THEN (v_rep.payload->>'incident_date')::date
                 ELSE CURRENT_DATE END,
            coalesce(v_rep.room_name, 'Unit'),
            coalesce(NULLIF(v_rep.payload->>'incident_type', ''), 'KNC'),
            coalesce(NULLIF(v_rep.payload->>'summary', ''), 'Laporan IKP via QR Ruangan'),
            'submitted',
            v_rep.payload || jsonb_build_object('source', 'public_qr_triage', 'triage_note', v_note, 'triaged_by', ctx.full_name),
            ctx.actor_id,
            now(),
            v_rep.room_id
        );

        UPDATE aureka_patient_safety.public_incident_reports
           SET status = 'promoted',
               incident_id = v_inc_code,
               processed_by = ctx.actor_id,
               processed_at = now(),
               payload = payload || jsonb_build_object('triage_note', v_note)
         WHERE id = v_report_id;

        RETURN jsonb_build_object(
            'status', 200,
            'decision', 'accept',
            'incident_code', v_inc_code,
            'message', 'Laporan dipromosikan ke Register IKP dengan kode ' || v_inc_code || '.'
        );
    ELSE
        UPDATE aureka_patient_safety.public_incident_reports
           SET status = 'rejected',
               processed_by = ctx.actor_id,
               processed_at = now(),
               payload = payload || jsonb_build_object('triage_note', v_note)
         WHERE id = v_report_id;

        RETURN jsonb_build_object(
            'status', 200,
            'decision', 'reject',
            'message', 'Laporan publik ditolak pada triage KPRS.'
        );
    END IF;
END
$fn$;

-- ============================================================================
-- ENGINE 4: CLINICAL PATHWAY SOAP-TO-CP MAPPER PERSISTENCE
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_cp_templates_list(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_rows JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'code', t.code,
        'name', t.name,
        'icd10', t.icd10,
        'status', t.status,
        'version', t.version,
        'source_filename', t.source_filename,
        'updated_at', t.updated_at
    ) ORDER BY t.code), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.clinical_pathway_templates t;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_cp_audit_save_mapped(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_id UUID := gen_random_uuid();
    v_anon BOOLEAN := coalesce((p_payload->>'anonymous_mode')::boolean, true);
    v_room_id BIGINT := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 26)
    );
    v_unit_name TEXT;
    v_patient_name TEXT;
    v_mrn TEXT;
    v_template_code TEXT := left(coalesce(NULLIF(btrim(p_payload->>'template_code'), ''), 'CP-EMESYS'), 60);
    v_template_name TEXT := left(coalesce(NULLIF(btrim(p_payload->>'template_name'), ''), 'Clinical Pathway SOAP eMesys'), 200);
    v_dpjp TEXT := left(coalesce(NULLIF(btrim(p_payload->>'dpjp'), ''), 'DPJP Terverifikasi'), 160);
    v_adm DATE := CASE WHEN pg_input_is_valid(coalesce(p_payload->>'admission_date', ''), 'date') THEN (p_payload->>'admission_date')::date ELSE CURRENT_DATE END;
    v_dis DATE := CASE WHEN pg_input_is_valid(coalesce(p_payload->>'discharge_date', ''), 'date') THEN (p_payload->>'discharge_date')::date ELSE NULL END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    v_room_id := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 26)
    );
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room_id) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    SELECT coalesce(name, 'Unit') INTO v_unit_name FROM public.master_rooms WHERE id = v_room_id;

    -- Enforce PII redaction in anonymous mode
    IF v_anon THEN
        v_patient_name := 'Pasien Anonim';
        v_mrn := 'REDACTED-' || upper(substr(replace(v_id::text, '-', ''), 1, 6));
    ELSE
        v_patient_name := left(coalesce(NULLIF(btrim(p_payload->>'patient_name'), ''), 'Pasien Anonim'), 160);
        v_mrn := left(coalesce(NULLIF(btrim(p_payload->>'medical_record_no'), ''), 'REDACTED'), 60);
    END IF;

    INSERT INTO aureka_quality.clinical_pathway_audits (
        id, room_id, template_code, template_name, template_version, template_snapshot,
        patient_name, medical_record_no, sex, admission_date, discharge_date,
        unit_name, dpjp, clinical_data, inclusion_json, answers_json,
        variations_json, calculation_json, status, created_by, updated_by,
        selected_items_json, ppa_names, additional_phases_json
    ) VALUES (
        v_id,
        v_room_id,
        v_template_code,
        v_template_name,
        1,
        coalesce(p_payload->'template_snapshot', jsonb_build_object('source', 'soap_cp_mapper_v1')),
        v_patient_name,
        v_mrn,
        left(coalesce(NULLIF(btrim(p_payload->>'sex'), ''), '-'), 20),
        v_adm,
        v_dis,
        v_unit_name,
        v_dpjp,
        jsonb_build_object(
            'anonymous_mode', v_anon,
            'day_count', coalesce((p_payload->'summary'->>'day_count')::integer, 1),
            'archetype_counts', coalesce(p_payload->'summary'->'archetype_counts', '{}'::jsonb),
            'bagian_a', coalesce(p_payload->'bagian_a', '[]'::jsonb),
            'bagian_b', coalesce(p_payload->'bagian_b', '[]'::jsonb),
            'bagian_c', coalesce(p_payload->'bagian_c', '[]'::jsonb)
        ),
        coalesce(p_payload->'bagian_d'->'inclusion', jsonb_build_object('included', true)),
        coalesce(p_payload->'answers', '{}'::jsonb),
        coalesce(p_payload->'bagian_d'->'variations', '[]'::jsonb),
        coalesce(p_payload->'bagian_d', '{}'::jsonb),
        'submitted',
        ctx.actor_id,
        ctx.actor_id,
        '[]'::jsonb,
        coalesce(p_payload->'ppa_names', '[]'::jsonb),
        '[]'::jsonb
    );

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_id,
        'patient_name', v_patient_name,
        'anonymous_mode', v_anon,
        'message', 'Hasil pemetaan SOAP-to-CP (BAGIAN A–D) berhasil disimpan ke Neon.'
    );
END
$fn$;

-- ============================================================================
-- ENGINE 5: AUTO-CERTIFICATE ENGINE + VERIFIKASI QR PUBLIK
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_certificate_issue(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_event_txt TEXT := btrim(coalesce(p_payload->>'event_id', ''));
    v_part_txt TEXT := btrim(coalesce(p_payload->>'participant_id', ''));
    v_template_key TEXT := left(coalesce(NULLIF(btrim(p_payload->>'template_key'), ''), 'default_diklat'), 80);
    v_recipient_name TEXT := left(btrim(coalesce(p_payload->>'recipient_name', '')), 180);
    v_event_title TEXT := left(btrim(coalesce(p_payload->>'event_title', '')), 200);
    v_skp NUMERIC := CASE WHEN (p_payload->>'credit_points') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'credit_points')::numeric ELSE 2.0 END;
    v_event_id UUID;
    v_part_id UUID;
    v_year INTEGER := extract(year FROM now() AT TIME ZONE 'Asia/Pontianak')::integer;
    v_seq INTEGER;
    v_cert_num TEXT;
    v_verify_code TEXT;
    v_cert_id UUID := gen_random_uuid();
    v_snapshot JSONB;
    v_snap_sha TEXT;
    v_ev RECORD;
    v_pt RECORD;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'MANAGEMENT', 'DIREKTUR') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    -- Resolve or ensure event
    IF v_event_txt ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        SELECT * INTO v_ev FROM aureka_system.education_events WHERE id = v_event_txt::uuid;
        v_event_id := v_ev.id;
    END IF;
    IF v_event_id IS NULL THEN
        IF v_event_title = '' THEN
            SELECT * INTO v_ev FROM aureka_system.education_events ORDER BY created_at DESC LIMIT 1;
            v_event_id := v_ev.id;
        END IF;
        IF v_event_id IS NULL THEN
            IF v_event_title = '' THEN
                RETURN jsonb_build_object('status', 400, 'error', 'Pilih kegiatan Diklat atau isi judul kegiatan.');
            END IF;
            v_event_id := gen_random_uuid();
            INSERT INTO aureka_system.education_events (
                id, event_code, event_type, title, topic, organizer, room_id, start_at,
                venue, instructor_json, learning_objectives, assessment_config, certificate_template, status, created_by
            ) VALUES (
                v_event_id, 'EVT-' || v_year || '-' || upper(substr(replace(v_event_id::text, '-', ''), 1, 5)),
                'iht', v_event_title, v_event_title, 'RSUD Sultan Syarif Mohamad Alkadrie',
                coalesce(ctx.primary_room_id, 1), now(), 'RSUD SSMA',
                '[]'::jsonb, '[]'::jsonb, '{}'::jsonb, jsonb_build_object('template_key', v_template_key),
                'completed', ctx.actor_id
            );
            SELECT * INTO v_ev FROM aureka_system.education_events WHERE id = v_event_id;
        END IF;
    END IF;

    -- Resolve or create participant
    IF v_part_txt ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        SELECT * INTO v_pt FROM aureka_system.education_participants WHERE id = v_part_txt::uuid;
        v_part_id := v_pt.id;
    END IF;
    IF v_part_id IS NULL THEN
        IF v_recipient_name = '' THEN
            RETURN jsonb_build_object('status', 400, 'error', 'Nama peserta penerima sertifikat wajib diisi.');
        END IF;
        v_part_id := gen_random_uuid();
        INSERT INTO aureka_system.education_participants (
            id, event_id, participant_type, full_name, participant_code, institution,
            profession_or_program, room_id, status, created_by, participant_role,
            activity_name, period_label, materials, orientation_notes
        ) VALUES (
            v_part_id, v_event_id, 'staff', v_recipient_name,
            'PST-' || upper(substr(replace(v_part_id::text, '-', ''), 1, 6)),
            'RSUD Sultan Syarif Mohamad Alkadrie',
            left(coalesce(NULLIF(btrim(p_payload->>'profession'), ''), 'Tenaga Kesehatan'), 100),
            coalesce(ctx.primary_room_id, 1),
            'passed', ctx.actor_id, 'Peserta',
            v_ev.title, v_year::text, ARRAY[]::text[], ''
        );
        SELECT * INTO v_pt FROM aureka_system.education_participants WHERE id = v_part_id;
    END IF;

    -- Ensure default template exists
    INSERT INTO aureka_system.education_certificate_templates (template_key, display_label, layout, updated_by)
    VALUES (
        v_template_key,
        'Template Resmi Sertifikat Diklat RSUD SSMA',
        jsonb_build_object('institution', 'RSUD Sultan Syarif Mohamad Alkadrie', 'city', 'Pontianak', 'signatory_title', 'Direktur RSUD SSMA'),
        ctx.actor_id
    )
    ON CONFLICT (template_key) DO NOTHING;

    -- Atomic counter increment per year
    INSERT INTO aureka_system.education_certificate_counters (certificate_year, last_number)
    VALUES (v_year, 1)
    ON CONFLICT (certificate_year) DO UPDATE
      SET last_number = aureka_system.education_certificate_counters.last_number + 1
    RETURNING last_number INTO v_seq;

    v_cert_num := format('445/%s/RSUD-SSMA/DIKLAT/%s', lpad(v_seq::text, 4, '0'), v_year);
    v_verify_code := 'SSMA-' || v_year || '-' || upper(substr(replace(v_cert_id::text, '-', ''), 1, 8));

    v_snapshot := jsonb_build_object(
        'certificate_number', v_cert_num,
        'verification_code', v_verify_code,
        'recipient_name', v_pt.full_name,
        'institution', v_pt.institution,
        'profession', v_pt.profession_or_program,
        'event_title', v_ev.title,
        'organizer', v_ev.organizer,
        'issue_date', to_char(CURRENT_DATE, 'YYYY-MM-DD'),
        'credit_points', v_skp,
        'competency_result', coalesce(NULLIF(btrim(p_payload->>'competency_result'), ''), 'Lulus / Kompeten'),
        'template_key', v_template_key
    );
    v_snap_sha := encode(sha256(convert_to(v_snapshot::text, 'UTF8')), 'hex');

    INSERT INTO aureka_system.education_certificates (
        id, event_id, participant_id, certificate_number, issue_date,
        credit_points, competency_result, bucket_id, verification_code,
        issued_by, render_snapshot, render_snapshot_sha256
    ) VALUES (
        v_cert_id, v_event_id, v_part_id, v_cert_num, CURRENT_DATE,
        v_skp, coalesce(NULLIF(btrim(p_payload->>'competency_result'), ''), 'Lulus / Kompeten'),
        'aureka-certificates', v_verify_code,
        ctx.actor_id, v_snapshot, v_snap_sha
    );

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_cert_id,
        'certificate_number', v_cert_num,
        'verification_code', v_verify_code,
        'verify_path', '#/verify/' || v_verify_code,
        'snapshot', v_snapshot,
        'message', 'Sertifikat berhasil diterbitkan: ' || v_cert_num
    );
END
$fn$;

-- PUBLIC (No login required): verify certificate authenticity with strictly non-sensitive metadata
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_certificate_verify(
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_code TEXT := upper(btrim(coalesce(p_payload->>'verification_code', p_payload->>'code', '')));
    v_rec RECORD;
BEGIN
    IF v_code = '' OR length(v_code) > 80 OR v_code !~ '^[A-Z0-9_-]+$' THEN
        RETURN jsonb_build_object('status', 400, 'valid', false, 'error', 'Format kode verifikasi sertifikat tidak valid.');
    END IF;

    SELECT
        c.certificate_number,
        c.verification_code,
        c.issue_date,
        c.credit_points,
        c.competency_result,
        c.revoked_at,
        c.revoke_reason,
        coalesce(c.render_snapshot->>'recipient_name', p.full_name, 'Peserta') AS recipient_name,
        coalesce(c.render_snapshot->>'event_title', e.title, 'Kegiatan Diklat RSUD SSMA') AS event_title,
        coalesce(c.render_snapshot->>'organizer', e.organizer, 'RSUD Sultan Syarif Mohamad Alkadrie') AS organizer
      INTO v_rec
      FROM aureka_system.education_certificates c
      LEFT JOIN aureka_system.education_participants p ON p.id = c.participant_id
      LEFT JOIN aureka_system.education_events e ON e.id = c.event_id
     WHERE upper(c.verification_code) = v_code
     LIMIT 1;

    IF v_rec.certificate_number IS NULL THEN
        RETURN jsonb_build_object(
            'status', 404,
            'valid', false,
            'verification_status', 'not_found',
            'verification_code', v_code,
            'error', 'Kode sertifikat tidak terdaftar pada sistem RSUD Sultan Syarif Mohamad Alkadrie.'
        );
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'valid', (v_rec.revoked_at IS NULL),
        'verification_status', CASE WHEN v_rec.revoked_at IS NULL THEN 'valid' ELSE 'revoked' END,
        'certificate_number', v_rec.certificate_number,
        'verification_code', v_rec.verification_code,
        'recipient_name', v_rec.recipient_name,
        'event_title', v_rec.event_title,
        'organizer', v_rec.organizer,
        'issue_date', v_rec.issue_date,
        'credit_points', v_rec.credit_points,
        'competency_result', v_rec.competency_result,
        'revoked_at', v_rec.revoked_at,
        'revoke_reason', CASE WHEN v_rec.revoked_at IS NOT NULL THEN coalesce(v_rec.revoke_reason, 'Dicabut oleh penerbit') ELSE NULL END
    );
END
$fn$;

-- ============================================================================
-- ENGINE 6: CONTROLLED DOCUMENT, E-APPROVAL BERJENJANG & R2 GUARD
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_approval_queue_list(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_role_filter TEXT := upper(btrim(coalesce(p_payload->>'role', '')));
    v_doc_queue JSONB;
    v_mitigation_queue JSONB;
    v_signatures JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', r.id,
        'kind', 'document',
        'artifact_id', r.artifact_id,
        'approval_step', r.approval_step,
        'required_role', r.required_role,
        'status', r.status,
        'decision_note', r.decision_note,
        'created_at', r.created_at,
        'decided_at', r.decided_at,
        'document_code', coalesce(cd.document_code, ga.title, left(r.artifact_id::text, 8)),
        'title', coalesce(cd.title, ga.title, 'Dokumen Terkendali')
    ) ORDER BY (r.status = 'pending') DESC, r.created_at DESC), '[]'::jsonb)
      INTO v_doc_queue
      FROM (
          SELECT * FROM aureka_system.document_approval_requests
           WHERE (v_role_filter = '' OR upper(required_role) = v_role_filter)
           ORDER BY created_at DESC LIMIT 60
      ) r
      LEFT JOIN aureka_system.controlled_documents cd ON cd.id = r.artifact_id
      LEFT JOIN aureka_system.generated_artifacts ga ON ga.id = r.artifact_id;

    -- Tiered Mitigation Plans Approval (Kabid -> Direktur -> Dewas)
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', mp.id,
        'kind', 'mitigation_plan',
        'plan_code', mp.plan_code,
        'title', mp.title,
        'owner_name', mp.owner_name,
        'target_date', mp.target_date,
        'status', mp.status,
        'next_stage', CASE
            WHEN mp.kabid_approved_at IS NULL THEN 'KABID'
            WHEN mp.director_approved_at IS NULL THEN 'DIREKTUR'
            WHEN mp.board_acknowledged_at IS NULL THEN 'DEWAN_PENGAWAS'
            ELSE 'SELESAI'
        END,
        'kabid_approved_at', mp.kabid_approved_at,
        'director_approved_at', mp.director_approved_at,
        'board_acknowledged_at', mp.board_acknowledged_at,
        'last_return_note', mp.last_return_note
    ) ORDER BY mp.updated_at DESC), '[]'::jsonb)
      INTO v_mitigation_queue
      FROM (
          SELECT * FROM aureka_risk.mitigation_plans
           ORDER BY updated_at DESC LIMIT 50
      ) mp;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'artifact_id', s.artifact_id,
        'signer_display_name', s.signer_display_name,
        'signer_role', s.signer_role,
        'verification_code', s.verification_code,
        'signed_at', s.signed_at
    ) ORDER BY s.signed_at DESC), '[]'::jsonb)
      INTO v_signatures
      FROM (
          SELECT * FROM aureka_system.document_signatures
           WHERE revoked_at IS NULL
           ORDER BY signed_at DESC LIMIT 30
      ) s;

    RETURN jsonb_build_object(
        'status', 200,
        'actor_role', ctx.role_code,
        'can_decide', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'KABID', 'DIREKTUR', 'DEWAN_PENGAWAS', 'PMKP'),
        'document_requests', v_doc_queue,
        'mitigation_queue', v_mitigation_queue,
        'recent_signatures', v_signatures
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_approval_decide(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_kind TEXT := lower(btrim(coalesce(p_payload->>'kind', 'mitigation_plan')));
    v_id_txt TEXT := btrim(coalesce(p_payload->>'request_id', p_payload->>'id', ''));
    v_id UUID;
    v_decision TEXT := lower(btrim(coalesce(p_payload->>'decision', '')));
    v_note TEXT := left(btrim(coalesce(p_payload->>'note', '')), 1000);
    v_req RECORD;
    v_mp RECORD;
    v_sig_code TEXT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'KABID', 'DIREKTUR', 'DEWAN_PENGAWAS', 'PMKP') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    IF v_decision NOT IN ('approve', 'reject', 'return') THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Keputusan wajib approve, reject, atau return.');
    END IF;
    IF v_id_txt !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'ID permintaan persetujuan tidak valid.');
    END IF;
    v_id := v_id_txt::uuid;

    IF v_kind = 'mitigation_plan' THEN
        SELECT * INTO v_mp FROM aureka_risk.mitigation_plans WHERE id = v_id;
        IF v_mp.id IS NULL THEN
            RETURN jsonb_build_object('status', 404, 'error', 'Rencana mitigasi tidak ditemukan.');
        END IF;

        IF v_decision IN ('reject', 'return') THEN
            UPDATE aureka_risk.mitigation_plans
               SET status = 'returned',
                   last_return_note = coalesce(NULLIF(v_note, ''), 'Dikembalikan untuk revisi oleh ' || ctx.role_code),
                   updated_at = now()
             WHERE id = v_id;
            RETURN jsonb_build_object('status', 200, 'message', 'Rencana mitigasi dikembalikan untuk revisi.');
        END IF;

        -- Tiered progression: Kabid -> Direktur -> Dewas (Admin/Superadmin can advance current stage)
        IF v_mp.kabid_approved_at IS NULL THEN
            IF ctx.role_code NOT IN ('KABID', 'ADMIN', 'SUPER_ADMIN', 'PMKP') THEN
                RETURN jsonb_build_object('status', 403, 'error', 'Tahap ini memerlukan persetujuan Kepala Bidang.');
            END IF;
            UPDATE aureka_risk.mitigation_plans
               SET kabid_approved_by = ctx.actor_id, kabid_approved_at = now(), status = 'kabid_approved', updated_at = now()
             WHERE id = v_id;
            RETURN jsonb_build_object('status', 200, 'stage', 'KABID', 'message', 'Disetujui tahap Kepala Bidang. Menunggu Direktur.');
        ELSIF v_mp.director_approved_at IS NULL THEN
            IF ctx.role_code NOT IN ('DIREKTUR', 'ADMIN', 'SUPER_ADMIN') THEN
                RETURN jsonb_build_object('status', 403, 'error', 'Tahap ini memerlukan pengesahan Direktur.');
            END IF;
            UPDATE aureka_risk.mitigation_plans
               SET director_approved_by = ctx.actor_id, director_approved_at = now(), status = 'director_approved', updated_at = now()
             WHERE id = v_id;
            RETURN jsonb_build_object('status', 200, 'stage', 'DIREKTUR', 'message', 'Disahkan oleh Direktur. Menunggu pengetahuan Dewan Pengawas.');
        ELSE
            IF ctx.role_code NOT IN ('DEWAN_PENGAWAS', 'ADMIN', 'SUPER_ADMIN') THEN
                RETURN jsonb_build_object('status', 403, 'error', 'Tahap akhir memerlukan pengetahuan Dewan Pengawas.');
            END IF;
            UPDATE aureka_risk.mitigation_plans
               SET board_acknowledged_by = ctx.actor_id, board_acknowledged_at = now(), status = 'approved', updated_at = now()
             WHERE id = v_id;
            RETURN jsonb_build_object('status', 200, 'stage', 'DEWAN_PENGAWAS', 'message', 'Rencana mitigasi selesai disahkan berjenjang (Kabid → Direktur → Dewas).');
        END IF;
    END IF;

    -- Document approval request
    SELECT * INTO v_req FROM aureka_system.document_approval_requests WHERE id = v_id;
    IF v_req.id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Permintaan persetujuan dokumen tidak ditemukan.');
    END IF;

    UPDATE aureka_system.document_approval_requests
       SET status = CASE WHEN v_decision = 'approve' THEN 'approved' ELSE 'rejected' END,
           decision_note = v_note,
           decided_by = ctx.actor_id,
           decided_at = now()
     WHERE id = v_id;

    INSERT INTO aureka_system.document_approval_events (
        id, request_id, artifact_id, previous_status, new_status, decision_note, actor_id, actor_role
    ) VALUES (
        gen_random_uuid(), v_req.id, v_req.artifact_id, v_req.status,
        CASE WHEN v_decision = 'approve' THEN 'approved' ELSE 'rejected' END,
        coalesce(NULLIF(v_note, ''), v_decision),
        ctx.actor_id, ctx.role_code
    );

    IF v_decision = 'approve' THEN
        v_sig_code := 'SIG-' || to_char(now(), 'YYYY') || '-' || upper(substr(replace(gen_random_uuid()::text, '-', ''), 1, 8));
        INSERT INTO aureka_system.document_signatures (
            id, artifact_id, signer_user_id, signer_display_name, signer_role,
            signature_type, signed_file_sha256, verification_code
        ) VALUES (
            gen_random_uuid(), v_req.artifact_id, ctx.actor_id, ctx.full_name, ctx.role_code,
            'electronic_approval',
            encode(sha256(convert_to(v_req.artifact_id::text || ':' || ctx.actor_id::text || ':' || now()::text, 'UTF8')), 'hex'),
            v_sig_code
        );
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'decision', v_decision,
        'verification_code', v_sig_code,
        'message', 'Keputusan e-approval dokumen berhasil dicatat.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_spo_expiry_radar(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_days INTEGER := CASE
        WHEN (p_payload->>'days') ~ '^[0-9]+$' THEN LEAST(GREATEST((p_payload->>'days')::integer, 7), 365)
        ELSE 90
    END;
    v_items JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    WITH combined AS (
        SELECT
            cd.id,
            'controlled_document'::text AS source_kind,
            cd.document_code AS doc_number,
            cd.title,
            cd.document_type,
            cd.effective_date,
            cd.review_due_date AS due_date,
            (cd.review_due_date - CURRENT_DATE)::integer AS days_remaining,
            cd.status
          FROM aureka_system.controlled_documents cd
         WHERE cd.review_due_date IS NOT NULL
           AND cd.review_due_date <= CURRENT_DATE + v_days
        UNION ALL
        SELECT
            sp.id,
            'spo'::text AS source_kind,
            coalesce(sp.document_number, 'SPO') AS doc_number,
            sp.title,
            'SPO'::text AS document_type,
            sp.issue_date AS effective_date,
            (sp.issue_date + interval '3 years')::date AS due_date,
            ((sp.issue_date + interval '3 years')::date - CURRENT_DATE)::integer AS days_remaining,
            sp.status
          FROM aureka_quality.standard_operating_procedures sp
         WHERE sp.issue_date IS NOT NULL
           AND (sp.issue_date + interval '3 years')::date <= CURRENT_DATE + v_days
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', c.id,
        'source_kind', c.source_kind,
        'document_number', c.doc_number,
        'title', c.title,
        'document_type', c.document_type,
        'effective_date', c.effective_date,
        'due_date', c.due_date,
        'days_remaining', c.days_remaining,
        'urgency', CASE
            WHEN c.days_remaining < 0 THEN 'expired'
            WHEN c.days_remaining <= 30 THEN 'critical_30d'
            ELSE 'warning_90d'
        END,
        'status', c.status
    ) ORDER BY c.days_remaining ASC), '[]'::jsonb)
      INTO v_items
      FROM combined c;

    RETURN jsonb_build_object(
        'status', 200,
        'window_days', v_days,
        'count', jsonb_array_length(v_items),
        'rows', v_items
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_r2_quota_check_and_reserve(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_op TEXT := lower(btrim(coalesce(p_payload->>'operation', 'status')));
    v_bytes BIGINT := CASE WHEN (p_payload->>'bytes') ~ '^[0-9]+$' THEN (p_payload->>'bytes')::bigint ELSE 0 END;
    v_a BIGINT := 0;
    v_b BIGINT := 0;
    v_guard aureka_r2_quota.account_guard%ROWTYPE;
    v_allowed BOOLEAN := true;
    v_warn BOOLEAN := false;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    -- Refresh monthly window automatically if expired
    UPDATE aureka_r2_quota.account_guard
       SET period_start = date_trunc('month', now()),
           period_end = date_trunc('month', now()) + interval '1 month',
           verified_at = now(),
           class_a = 0,
           class_b = 0
     WHERE singleton AND period_end <= now();

    IF v_op = 'status' THEN
        SELECT * INTO v_guard FROM aureka_r2_quota.account_guard WHERE singleton;
        RETURN jsonb_build_object(
            'status', 200,
            'allowed', coalesce(v_guard.enabled, false),
            'warning', (coalesce(v_guard.reserved_bytes, 0) >= 8000000000 OR coalesce(v_guard.class_a, 0) >= 800000),
            'reserved_bytes', coalesce(v_guard.reserved_bytes, 0),
            'limit_bytes', 9000000000::bigint,
            'class_a', coalesce(v_guard.class_a, 0),
            'limit_class_a', 900000::bigint,
            'class_b', coalesce(v_guard.class_b, 0),
            'limit_class_b', 9000000::bigint,
            'period_start', v_guard.period_start,
            'period_end', v_guard.period_end
        );
    END IF;

    IF v_op = 'put_standard' THEN
        IF v_bytes < 1 OR v_bytes > 52428800 THEN
            RETURN jsonb_build_object('status', 400, 'allowed', false, 'error', 'Ukuran berkas melebihi batas 50 MB per unggahan.');
        END IF;
        v_a := 1;
    ELSIF v_op = 'list' THEN
        v_a := 1; v_bytes := 0;
    ELSIF v_op IN ('get', 'head') THEN
        v_b := 1; v_bytes := 0;
    ELSE
        RETURN jsonb_build_object('status', 400, 'allowed', false, 'error', 'Operasi R2 tidak dikenali.');
    END IF;

    UPDATE aureka_r2_quota.account_guard AS g
       SET reserved_bytes = g.reserved_bytes + v_bytes,
           class_a = g.class_a + v_a,
           class_b = g.class_b + v_b,
           verified_at = now()
     WHERE g.singleton AND g.enabled
       AND g.reserved_bytes <= 9000000000 - v_bytes
       AND g.class_a <= 900000 - v_a
       AND g.class_b <= 9000000 - v_b
     RETURNING g.* INTO v_guard;

    IF NOT FOUND THEN
        SELECT * INTO v_guard FROM aureka_r2_quota.account_guard WHERE singleton;
        RETURN jsonb_build_object(
            'status', 200,
            'allowed', false,
            'warning', true,
            'reserved_bytes', coalesce(v_guard.reserved_bytes, 0),
            'limit_bytes', 9000000000::bigint,
            'error', 'Kuota gratis Cloudflare R2 mencapai ambang batas proteksi.'
        );
    END IF;

    v_warn := (v_guard.reserved_bytes >= 8000000000 OR v_guard.class_a >= 800000 OR v_guard.class_b >= 8000000);
    RETURN jsonb_build_object(
        'status', 200,
        'allowed', v_allowed,
        'warning', v_warn,
        'reserved_bytes', v_guard.reserved_bytes,
        'limit_bytes', 9000000000::bigint,
        'class_a', v_guard.class_a,
        'class_b', v_guard.class_b
    );
END
$fn$;

-- ============================================================================
-- ENGINE 7: NARA AI RAG PUSTAKA RSUD SSMA
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_nara_rag_search(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_query TEXT := left(btrim(coalesce(p_payload->>'query', p_payload->>'question', '')), 500);
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_limit INTEGER := CASE WHEN (p_payload->>'limit') ~ '^[0-9]+$' THEN LEAST(GREATEST((p_payload->>'limit')::integer, 1), 12) ELSE 6 END;
    v_tsq TSQUERY;
    v_hits JSONB;
    v_calls INTEGER := 0;
    v_daily_limit INTEGER := 200;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_query = '' THEN
        RETURN jsonb_build_object('status', 200, 'query', '', 'chunks', '[]'::jsonb);
    END IF;

    BEGIN
        v_tsq := websearch_to_tsquery('indonesian', v_query);
    EXCEPTION WHEN OTHERS THEN
        v_tsq := plainto_tsquery('simple', v_query);
    END;

    SELECT coalesce(calls, 0) INTO v_calls FROM aureka_automation.nara_daily_quota WHERE quota_day = CURRENT_DATE;
    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$' THEN (s.value_json#>>'{}')::integer ELSE 200 END,
        200
    ) INTO v_daily_limit FROM aureka_auth.system_settings s WHERE s.key = 'nara_daily_limit';

    SELECT coalesce(jsonb_agg(item ORDER BY (item->>'rank')::numeric DESC), '[]'::jsonb)
      INTO v_hits
      FROM (
          SELECT jsonb_build_object(
              'chunk_id', kc.id,
              'document_id', kc.document_id,
              'document_code', coalesce(cd.document_code, kc.metadata->>'document_code', 'DOK-RSUD'),
              'document_type', coalesce(cd.document_type, kc.metadata->>'document_type', 'REGULASI'),
              'title', kc.title,
              'snippet', left(kc.content, 480),
              'chunk_no', kc.chunk_no,
              'room_id', kc.room_id,
              'rank', round(coalesce(
                  ts_rank(coalesce(kc.search_vector, to_tsvector('indonesian', kc.title || ' ' || kc.content)), v_tsq),
                  0.1
              )::numeric, 4)
          ) AS item
          FROM aureka_system.knowledge_chunks kc
          JOIN aureka_system.document_embedding_approvals dea
            ON dea.version_id = kc.document_version_id AND dea.revoked_at IS NULL
          LEFT JOIN aureka_system.controlled_documents cd ON cd.id = kc.document_id
         WHERE (v_room_id IS NULL OR kc.room_id IS NULL OR kc.room_id = v_room_id)
           AND (
               coalesce(kc.search_vector, to_tsvector('indonesian', kc.title || ' ' || kc.content)) @@ v_tsq
               OR kc.title ILIKE '%' || v_query || '%'
               OR kc.content ILIKE '%' || v_query || '%'
               OR coalesce(cd.document_code, '') ILIKE '%' || v_query || '%'
           )
         ORDER BY ts_rank(coalesce(kc.search_vector, to_tsvector('indonesian', kc.title || ' ' || kc.content)), v_tsq) DESC,
                  kc.created_at DESC
         LIMIT v_limit
      ) sub;

    RETURN jsonb_build_object(
        'status', 200,
        'query', v_query,
        'daily_calls', coalesce(v_calls, 0),
        'daily_limit', coalesce(v_daily_limit, 200),
        'chunks', v_hits
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_nara_document_index_chunk(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_doc_txt TEXT := btrim(coalesce(p_payload->>'document_id', ''));
    v_ver_txt TEXT := btrim(coalesce(p_payload->>'version_id', ''));
    v_doc_id UUID;
    v_ver_id UUID;
    v_doc RECORD;
    v_chunks JSONB := CASE WHEN jsonb_typeof(p_payload->'chunks') = 'array' THEN p_payload->'chunks' ELSE '[]'::jsonb END;
    v_raw_text TEXT := btrim(coalesce(p_payload->>'content', ''));
    v_chunk RECORD;
    v_idx INTEGER := 0;
    v_sha TEXT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'DIREKTUR') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_doc_txt !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'ID dokumen terkendali tidak valid.');
    END IF;
    v_doc_id := v_doc_txt::uuid;
    SELECT * INTO v_doc FROM aureka_system.controlled_documents WHERE id = v_doc_id;
    IF v_doc.id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Dokumen terkendali tidak ditemukan.');
    END IF;

    IF v_ver_txt ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
        v_ver_id := v_ver_txt::uuid;
    ELSE
        SELECT id INTO v_ver_id
          FROM aureka_system.controlled_document_versions
         WHERE document_id = v_doc_id
         ORDER BY version_no DESC LIMIT 1;
    END IF;

    IF v_ver_id IS NULL THEN
        v_ver_id := gen_random_uuid();
        INSERT INTO aureka_system.controlled_document_versions (
            id, document_id, version_no, bucket_id, object_path, original_filename,
            mime_type, extracted_text, structured_sections, ai_analysis, analysis_status, uploaded_by
        ) VALUES (
            v_ver_id, v_doc_id, coalesce(v_doc.current_version, 1),
            'aureka-controlled-docs', 'docs/' || v_doc.document_code || '/v' || coalesce(v_doc.current_version, 1),
            v_doc.document_code || '.txt', 'text/plain',
            coalesce(NULLIF(v_raw_text, ''), v_doc.title || E'\n' || v_doc.description),
            '{}'::jsonb, '{}'::jsonb, 'completed', ctx.actor_id
        );
    END IF;

    IF jsonb_array_length(v_chunks) = 0 THEN
        v_chunks := jsonb_build_array(jsonb_build_object(
            'title', v_doc.document_code || ' — ' || v_doc.title,
            'content', coalesce(NULLIF(v_raw_text, ''), v_doc.title || '. ' || coalesce(v_doc.description, ''))
        ));
    END IF;

    v_sha := encode(sha256(convert_to(v_doc.document_code || ':' || v_chunks::text, 'UTF8')), 'hex');

    INSERT INTO aureka_system.document_embedding_approvals (
        version_id, content_sha256, model, approved_by, approved_at, revoked_at
    ) VALUES (
        v_ver_id, v_sha, 'pg-fts-indonesian', ctx.actor_id, now(), NULL
    )
    ON CONFLICT (version_id) DO UPDATE SET
        content_sha256 = EXCLUDED.content_sha256,
        approved_by = EXCLUDED.approved_by,
        approved_at = now(),
        revoked_at = NULL;

    DELETE FROM aureka_system.knowledge_chunks WHERE document_version_id = v_ver_id;

    FOR v_chunk IN
        SELECT elem, ord::integer AS chunk_no
          FROM jsonb_array_elements(v_chunks) WITH ORDINALITY AS t(elem, ord)
         WHERE ord <= 50
    LOOP
        v_idx := v_idx + 1;
        INSERT INTO aureka_system.knowledge_chunks (
            id, document_id, document_version_id, chunk_no, title, content,
            search_vector, embedding_model, metadata, room_id
        ) VALUES (
            gen_random_uuid(),
            v_doc_id,
            v_ver_id,
            v_chunk.chunk_no,
            left(coalesce(NULLIF(v_chunk.elem->>'title', ''), v_doc.title), 240),
            left(coalesce(NULLIF(v_chunk.elem->>'content', ''), v_doc.description, v_doc.title), 4000),
            to_tsvector('indonesian', coalesce(v_doc.document_code, '') || ' ' || coalesce(v_chunk.elem->>'title', v_doc.title) || ' ' || coalesce(v_chunk.elem->>'content', '')),
            'pg-fts-indonesian',
            jsonb_build_object('document_code', v_doc.document_code, 'document_type', v_doc.document_type),
            v_doc.owner_room_id
        );
    END LOOP;

    INSERT INTO aureka_system.knowledge_ingestion_jobs (
        id, document_version_id, status, attempts, max_attempts, available_at
    ) VALUES (
        gen_random_uuid(), v_ver_id, 'completed', 1, 3, now()
    );

    RETURN jsonb_build_object(
        'status', 200,
        'document_id', v_doc_id,
        'version_id', v_ver_id,
        'indexed_chunks', v_idx,
        'message', format('Dokumen %s berhasil diindeks ke Pustaka NARA RAG (%s potongan teks).', v_doc.document_code, v_idx)
    );
END
$fn$;

-- Upgrade rpc_nara_chat additively to inject verified RSUD SSMA RAG citations & enforce daily quota
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_nara_chat(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_action TEXT := lower(coalesce(NULLIF(btrim(p_payload->>'action'), ''), 'ask'));
    v_question TEXT := btrim(coalesce(p_payload->>'question', ''));
    v_session_id TEXT := lower(regexp_replace(coalesce(p_payload->>'session_id', ''), '[^a-z0-9]', '', 'g'));
    v_year INTEGER := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_turn_id UUID := gen_random_uuid();
    v_reply TEXT;
    v_sessions JSONB;
    v_messages JSONB;
    v_quota INTEGER := 0;
    v_daily_limit INTEGER := 200;
    v_rec_cnt BIGINT := 0;
    v_ikp_cnt BIGINT := 0;
    v_risk_cnt BIGINT := 0;
    v_spm_cnt BIGINT := 0;
    v_rag JSONB;
    v_rag_chunks JSONB := '[]'::jsonb;
    v_rag_text TEXT := '';
    v_lower TEXT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$' THEN (s.value_json#>>'{}')::integer ELSE 200 END,
        200
    ) INTO v_daily_limit FROM aureka_auth.system_settings s WHERE s.key = 'nara_daily_limit';

    IF v_action = 'history' THEN
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', s.id, 'title', s.title, 'period_scope', s.period_scope, 'updated_at', s.updated_at
        ) ORDER BY s.updated_at DESC), '[]'::jsonb)
          INTO v_sessions
          FROM (SELECT * FROM public.nara_sessions WHERE user_id = ctx.actor_id AND deleting_at IS NULL ORDER BY updated_at DESC LIMIT 30) s;

        IF v_session_id = '' THEN
            SELECT s.id INTO v_session_id FROM public.nara_sessions s WHERE s.user_id = ctx.actor_id AND s.deleting_at IS NULL ORDER BY s.updated_at DESC LIMIT 1;
        END IF;

        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', m.id, 'role', m.role, 'content', m.content, 'engine', m.api_engine_used
        ) ORDER BY m.id ASC), '[]'::jsonb)
          INTO v_messages
          FROM public.nara_messages m
         WHERE m.user_id = ctx.actor_id AND m.session_id = coalesce(v_session_id, '');

        SELECT coalesce(calls, 0) INTO v_quota FROM aureka_automation.nara_daily_quota WHERE quota_day = CURRENT_DATE;

        RETURN jsonb_build_object(
            'status', 200,
            'session_id', v_session_id,
            'sessions', v_sessions,
            'messages', v_messages,
            'daily_calls', coalesce(v_quota, 0),
            'daily_limit', v_daily_limit
        );
    END IF;

    IF v_question = '' OR char_length(v_question) > 4000 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Pertanyaan wajib diisi (1–4000 karakter).');
    END IF;

    -- Privacy guardrail: reject raw patient identifiers / credentials
    v_lower := lower(v_question);
    IF v_question LIKE '%@%' OR v_question ~ '[0-9]{8,}'
       OR v_lower LIKE '%no. rm%' OR v_lower LIKE '%no rm%' OR v_lower LIKE '%nomor rekam medis%'
       OR v_lower LIKE '%nama pasien%' OR v_lower LIKE '%password:%' OR v_lower LIKE '%bearer %' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Demi privasi pasien & keamanan, jangan sertakan No. RM, nama pasien, email, atau kredensial dalam pertanyaan NARA.');
    END IF;

    -- Enforce daily quota
    SELECT coalesce(calls, 0) INTO v_quota FROM aureka_automation.nara_daily_quota WHERE quota_day = CURRENT_DATE;
    IF v_quota >= v_daily_limit THEN
        RETURN jsonb_build_object('status', 429, 'error', format('Kuota harian NARA AI (%s permintaan/hari) telah tercapai.', v_daily_limit));
    END IF;

    IF length(v_session_id) < 8 OR length(v_session_id) > 40 THEN
        v_session_id := 'nara' || substr(replace(gen_random_uuid()::text, '-', ''), 1, 16);
    END IF;

    INSERT INTO public.nara_sessions (user_id, id, title, module_slug, unit_scope, period_scope)
    VALUES (ctx.actor_id, v_session_id, left(v_question, 72), 'nara', coalesce(ctx.primary_room_id::text, 'ALL'), v_year::text)
    ON CONFLICT (user_id, id) DO UPDATE SET updated_at = now();

    INSERT INTO public.nara_messages (user_id, session_id, turn_id, role, content, api_engine_used)
    VALUES (ctx.actor_id, v_session_id, v_turn_id, 'user', v_question, 'user');

    INSERT INTO aureka_automation.nara_daily_quota (quota_day, calls)
    VALUES (CURRENT_DATE, 1)
    ON CONFLICT (quota_day) DO UPDATE SET calls = aureka_automation.nara_daily_quota.calls + 1
    RETURNING calls INTO v_quota;

    -- Step 1: Retrieve verified RSUD SSMA SK/SPO/PPK chunks via RAG
    v_rag := aureka_worksheets.rpc_nara_rag_search(p_hash, jsonb_build_object('query', v_question, 'room_id', v_room_id, 'limit', 5));
    v_rag_chunks := coalesce(v_rag->'chunks', '[]'::jsonb);

    SELECT coalesce(string_agg(
        format('- [%s] %s: %s', c->>'document_code', c->>'title', left(c->>'snippet', 220)),
        E'\n'
    ), '') INTO v_rag_text
      FROM jsonb_array_elements(v_rag_chunks) c;

    -- Step 2: Gather aggregate non-PII hospital telemetry
    SELECT count(*) INTO v_rec_cnt FROM aureka_quality.quality_records WHERE profile_year = v_year AND archived_at IS NULL;
    SELECT count(*) INTO v_ikp_cnt FROM aureka_patient_safety.incidents;
    SELECT count(*) INTO v_risk_cnt FROM aureka_risk.risk_register;
    SELECT count(*) INTO v_spm_cnt FROM aureka_quality.spm_indicators WHERE is_active;

    v_reply := format(
        E'Ringkasan NARA Pustaka RSUD SSMA (Periode %s · Bebas PII Pasien):\n' ||
        E'• Data Agregat Live: %s entri Logbook Mutu, %s laporan IKP, %s item Risk Register, %s indikator SPM aktif.\n',
        v_year, v_rec_cnt, v_ikp_cnt, v_risk_cnt, v_spm_cnt
    );

    IF v_rag_text <> '' THEN
        v_reply := v_reply || E'\nReferensi Dokumen Terverifikasi RSUD SSMA (SK / SPO / PPK):\n' || v_rag_text
            || E'\n\nGunakan nomor dokumen di atas sebagai rujukan resmi tindak lanjut mutu atau PDSA unit.';
    ELSE
        v_reply := v_reply || E'\nBelum ditemukan potongan SK/SPO/PPK terindeks yang cocok langsung untuk kata kunci tersebut. '
            || E'Admin/PMKP dapat mengindeks dokumen resmi melalui menu Tata Kelola → Indeks ke NARA RAG.';
    END IF;

    INSERT INTO public.nara_messages (user_id, session_id, turn_id, role, content, api_engine_used)
    VALUES (ctx.actor_id, v_session_id, v_turn_id, 'assistant', v_reply, 'nara-rag-neon');

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id, 'title', s.title, 'period_scope', s.period_scope, 'updated_at', s.updated_at
    ) ORDER BY s.updated_at DESC), '[]'::jsonb)
      INTO v_sessions
      FROM (SELECT * FROM public.nara_sessions WHERE user_id = ctx.actor_id AND deleting_at IS NULL ORDER BY updated_at DESC LIMIT 30) s;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', m.id, 'role', m.role, 'content', m.content, 'engine', m.api_engine_used
    ) ORDER BY m.id ASC), '[]'::jsonb)
      INTO v_messages
      FROM public.nara_messages m
     WHERE m.user_id = ctx.actor_id AND m.session_id = v_session_id;

    RETURN jsonb_build_object(
        'status', 200,
        'session_id', v_session_id,
        'reply', v_reply,
        'citations', v_rag_chunks,
        'sessions', v_sessions,
        'messages', v_messages,
        'daily_calls', v_quota,
        'daily_limit', v_daily_limit
    );
END
$fn$;

-- ============================================================================
-- ENGINE 8: PORTAL TRANSPARANSI MUTU PUBLIK
-- ============================================================================

-- PUBLIC (No login required): strictly published aggregate snapshots, zero patient PII
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_portal_get(
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_snapshots JSONB;
    v_unit_count INTEGER := 0;
    v_auto_enabled BOOLEAN := false;
BEGIN
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'domain', s.domain,
        'period_label', s.period_label,
        'payload', s.payload,
        'published_at', s.published_at,
        'publication_mode', s.publication_mode
    ) ORDER BY s.published_at DESC NULLS LAST, s.created_at DESC), '[]'::jsonb)
      INTO v_snapshots
      FROM aureka_system.public_portal_snapshots s
     WHERE s.status = 'published' AND s.withdrawn_at IS NULL;

    SELECT count(*)::integer INTO v_unit_count FROM public.master_rooms WHERE is_active;
    SELECT coalesce(enabled, false) INTO v_auto_enabled FROM aureka_system.public_auto_policy WHERE singleton = true;

    RETURN jsonb_build_object(
        'status', 200,
        'hospital_name', 'RSUD Sultan Syarif Mohamad Alkadrie',
        'city', 'Kota Pontianak, Kalimantan Barat',
        'active_units', v_unit_count,
        'auto_policy_enabled', coalesce(v_auto_enabled, false),
        'snapshots', v_snapshots
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_public_portal_publish(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_action TEXT := lower(btrim(coalesce(p_payload->>'action', 'list')));
    v_domain TEXT := lower(btrim(coalesce(p_payload->>'domain', 'inm')));
    v_period TEXT := left(btrim(coalesce(p_payload->>'period', to_char(now() AT TIME ZONE 'Asia/Pontianak', 'YYYY-MM'))), 32);
    v_snap_id UUID;
    v_agg JSONB;
    v_inm_total BIGINT := 0;
    v_inm_num BIGINT := 0;
    v_culture_cnt BIGINT := 0;
    v_all_snaps JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_action = 'list' THEN
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', s.id, 'domain', s.domain, 'period_label', s.period_label,
            'status', s.status, 'payload', s.payload,
            'published_at', s.published_at, 'withdrawn_at', s.withdrawn_at
        ) ORDER BY s.created_at DESC), '[]'::jsonb)
          INTO v_all_snaps
          FROM (SELECT * FROM aureka_system.public_portal_snapshots ORDER BY created_at DESC LIMIT 30) s;

        RETURN jsonb_build_object(
            'status', 200,
            'can_publish', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'DIREKTUR'),
            'rows', v_all_snaps
        );
    END IF;

    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'DIREKTUR') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_action = 'withdraw' THEN
        UPDATE aureka_system.public_portal_snapshots
           SET status = 'withdrawn', withdrawn_at = now()
         WHERE domain = v_domain AND period_label = v_period AND status = 'published';
        RETURN jsonb_build_object('status', 200, 'message', 'Snapshot publik berhasil ditarik (withdrawn).');
    END IF;

    IF v_action <> 'publish' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Aksi wajib list, publish, atau withdraw.');
    END IF;

    -- Build strictly aggregate non-PII payload (suppress cells < 5)
    IF jsonb_typeof(p_payload->'payload') = 'object' AND p_payload->'payload' <> '{}'::jsonb THEN
        v_agg := p_payload->'payload';
    ELSE
        SELECT count(*), count(*) FILTER (WHERE r.answer_code = 1)
          INTO v_inm_total, v_inm_num
          FROM aureka_quality.quality_record_responses r
          JOIN aureka_quality.indicator_profiles p ON p.id = r.indicator_id
         WHERE p.category ILIKE '%INM%' OR p.indicator_type ILIKE '%INM%';

        SELECT count(*) INTO v_culture_cnt FROM aureka_patient_safety.culture_responses;

        v_agg := jsonb_build_object(
            'summary_title', CASE v_domain
                WHEN 'budaya' THEN 'Ringkasan Agregat Budaya Keselamatan Pasien'
                WHEN 'kepuasan' THEN 'Indeks Kepuasan Layanan RSUD SSMA'
                ELSE 'Capaian Agregat Indikator Nasional Mutu (INM)'
            END,
            'inm_observations', CASE WHEN v_inm_total >= 5 THEN v_inm_total ELSE NULL END,
            'inm_compliance_pct', CASE WHEN v_inm_total >= 5 THEN round((v_inm_num::numeric / v_inm_total::numeric) * 100.0, 1) ELSE NULL END,
            'culture_respondents', CASE WHEN v_culture_cnt >= 5 THEN v_culture_cnt ELSE NULL END,
            'suppressed_small_cells', (v_inm_total < 5),
            'note', 'Data agregat resmi bebas identitas pasien untuk transparansi publik.'
        );
    END IF;

    v_snap_id := gen_random_uuid();
    INSERT INTO aureka_system.public_portal_snapshots (
        id, domain, period_label, payload, status, created_by, approved_by, published_at, publication_mode
    ) VALUES (
        v_snap_id, v_domain, v_period, v_agg, 'published', ctx.actor_id, ctx.actor_id, now(), 'manual_approved'
    );

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_snap_id,
        'domain', v_domain,
        'period_label', v_period,
        'message', 'Snapshot transparansi mutu publik berhasil diterbitkan.'
    );
END
$fn$;

-- ============================================================================
-- ENGINE 9: SETTINGS 3-ZONA CASCADING RESOLUTION, DELEGASI PLT/CUTI & ROLLBACK
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_effective(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_roles TEXT[];
    v_delegations JSONB;
    v_effective JSONB;
    v_audit JSONB;
    v_version BIGINT := 1;
    v_maint BOOLEAN := false;
    v_maint_msg TEXT := '';
    v_users JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    -- Active delegations for current user (as delegate or delegator)
    SELECT array_agg(DISTINCT r) INTO v_roles
      FROM (
          SELECT ctx.role_code AS r
          UNION
          SELECT d.role_code AS r
            FROM aureka_auth.user_delegations d
           WHERE d.delegate_user_id = ctx.actor_id
             AND d.revoked_at IS NULL
             AND now() BETWEEN d.starts_at AND d.ends_at
      ) roles;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', d.id,
        'delegator_user_id', d.delegator_user_id,
        'delegator_name', coalesce(p1.full_name, d.delegator_user_id::text),
        'delegate_user_id', d.delegate_user_id,
        'delegate_name', coalesce(p2.full_name, d.delegate_user_id::text),
        'room_id', d.room_id,
        'room_name', coalesce(m.name, 'Semua Unit'),
        'role_code', d.role_code,
        'reason', d.reason,
        'starts_at', d.starts_at,
        'ends_at', d.ends_at,
        'revoked_at', d.revoked_at,
        'is_active_now', (d.revoked_at IS NULL AND now() BETWEEN d.starts_at AND d.ends_at)
    ) ORDER BY d.created_at DESC), '[]'::jsonb)
      INTO v_delegations
      FROM aureka_auth.user_delegations d
      LEFT JOIN aureka_system.user_profiles p1 ON p1.user_id = d.delegator_user_id
      LEFT JOIN aureka_system.user_profiles p2 ON p2.user_id = d.delegate_user_id
      LEFT JOIN public.master_rooms m ON m.id = d.room_id
     WHERE ctx.is_admin_or_pmkp
        OR d.delegator_user_id = ctx.actor_id
        OR d.delegate_user_id = ctx.actor_id;

    -- Cascading resolution: System Default -> Role Policy (* then explicit roles: union-for-access on editable vs strictest on hidden/locked) -> User Preference + Floor/Ceiling clamp
    WITH resolved AS (
        SELECT
            ss.key,
            ss.category,
            ss.value_json AS system_value,
            ss.version,
            ss.updated_at,
            -- Effective policy: role-specific overrides '*' (for multi-role: union-for-access if admin/pmkp explicit editable, else strictest)
            coalesce(
                (SELECT rp.control_mode
                   FROM aureka_auth.role_setting_policies rp
                  WHERE rp.setting_key = ss.key
                    AND rp.role_code = ANY(v_roles)
                  ORDER BY CASE rp.control_mode WHEN 'editable' THEN 1 WHEN 'locked' THEN 2 ELSE 3 END
                  LIMIT 1),
                (SELECT rp.control_mode
                   FROM aureka_auth.role_setting_policies rp
                  WHERE rp.setting_key = ss.key AND rp.role_code = '*'
                  LIMIT 1),
                CASE WHEN ss.category = 'personal' THEN 'editable' ELSE 'locked' END
            ) AS control_mode,
            coalesce(
                (SELECT rp.floor_value FROM aureka_auth.role_setting_policies rp WHERE rp.setting_key = ss.key AND rp.role_code = ANY(v_roles) AND rp.floor_value IS NOT NULL LIMIT 1),
                (SELECT rp.floor_value FROM aureka_auth.role_setting_policies rp WHERE rp.setting_key = ss.key AND rp.role_code = '*' LIMIT 1)
            ) AS floor_value,
            coalesce(
                (SELECT rp.ceiling_value FROM aureka_auth.role_setting_policies rp WHERE rp.setting_key = ss.key AND rp.role_code = ANY(v_roles) AND rp.ceiling_value IS NOT NULL LIMIT 1),
                (SELECT rp.ceiling_value FROM aureka_auth.role_setting_policies rp WHERE rp.setting_key = ss.key AND rp.role_code = '*' LIMIT 1)
            ) AS ceiling_value,
            up.value_json AS user_value
          FROM aureka_auth.system_settings ss
          LEFT JOIN aureka_auth.user_preferences up
            ON up.user_id = ctx.actor_id AND up.setting_key = ss.key
    ),
    clamped AS (
        SELECT
            r.*,
            CASE
                WHEN r.user_value IS NOT NULL AND (r.category = 'personal' OR (r.category = 'policy_governed' AND r.control_mode = 'editable')) THEN
                    CASE
                        WHEN jsonb_typeof(r.user_value) = 'number'
                             AND r.floor_value IS NOT NULL AND jsonb_typeof(r.floor_value) = 'number'
                             AND (r.user_value#>>'{}')::numeric < (r.floor_value#>>'{}')::numeric
                        THEN r.floor_value
                        WHEN jsonb_typeof(r.user_value) = 'number'
                             AND r.ceiling_value IS NOT NULL AND jsonb_typeof(r.ceiling_value) = 'number'
                             AND (r.user_value#>>'{}')::numeric > (r.ceiling_value#>>'{}')::numeric
                        THEN r.ceiling_value
                        ELSE r.user_value
                    END
                ELSE r.system_value
            END AS effective_value
          FROM resolved r
         WHERE r.control_mode <> 'hidden' OR ctx.role_code IN ('ADMIN', 'SUPER_ADMIN')
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'key', c.key,
        'category', c.category,
        'control_mode', c.control_mode,
        'system_value', c.system_value,
        'user_value', c.user_value,
        'effective_value', c.effective_value,
        'floor_value', c.floor_value,
        'ceiling_value', c.ceiling_value,
        'version', c.version,
        'updated_at', c.updated_at
    ) ORDER BY c.category, c.key), '[]'::jsonb)
      INTO v_effective
      FROM clamped c;

    SELECT coalesce(max(version), 1) + coalesce((SELECT count(*) FROM aureka_auth.system_settings_audit), 0)
      INTO v_version
      FROM aureka_auth.system_settings;

    SELECT coalesce((value_json#>>'{}')::boolean, false) INTO v_maint
      FROM aureka_auth.system_settings WHERE key = 'maintenance_mode';
    SELECT coalesce(value_json#>>'{}', '') INTO v_maint_msg
      FROM aureka_auth.system_settings WHERE key = 'maintenance_message';

    IF ctx.is_admin_or_pmkp THEN
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', a.id,
            'setting_key', a.setting_key,
            'before_json', a.before_json,
            'after_json', a.after_json,
            'change_reason', a.change_reason,
            'version', a.version,
            'actor_name', coalesce(p.full_name, 'System'),
            'created_at', a.created_at
        ) ORDER BY a.id DESC), '[]'::jsonb)
          INTO v_audit
          FROM (SELECT * FROM aureka_auth.system_settings_audit ORDER BY id DESC LIMIT 30) a
          LEFT JOIN aureka_system.user_profiles p ON p.user_id = a.actor_id;

        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'user_id', u.user_id,
            'full_name', u.full_name,
            'role_code', coalesce(r.code, 'PIC')
        ) ORDER BY u.full_name), '[]'::jsonb)
          INTO v_users
          FROM (SELECT * FROM aureka_system.user_profiles WHERE is_active ORDER BY full_name LIMIT 150) u
          LEFT JOIN aureka_system.app_roles r ON r.id = u.role_id;
    ELSE
        v_audit := '[]'::jsonb;
        v_users := '[]'::jsonb;
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'settings_version', v_version,
        'actor_role', ctx.role_code,
        'effective_roles', to_jsonb(v_roles),
        'can_edit_quality', ctx.is_admin_or_pmkp,
        'can_edit_infra', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN'),
        'maintenance_mode', v_maint,
        'maintenance_message', v_maint_msg,
        'maintenance_bypass', ctx.role_code IN ('ADMIN', 'SUPER_ADMIN'),
        'settings', v_effective,
        'delegations', v_delegations,
        'audit_history', v_audit,
        'delegatable_users', v_users
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_preferences_save(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_key TEXT := btrim(coalesce(p_payload->>'key', ''));
    v_val JSONB := p_payload->'value';
    v_ss RECORD;
    v_mode TEXT;
    v_ver BIGINT := 1;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_key = '' OR v_val IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Kunci dan nilai preferensi wajib diisi.');
    END IF;

    SELECT * INTO v_ss FROM aureka_auth.system_settings WHERE key = v_key;
    IF v_ss.key IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Kunci preferensi tidak ditemukan.');
    END IF;

    SELECT coalesce(
        (SELECT control_mode FROM aureka_auth.role_setting_policies WHERE setting_key = v_key AND role_code = ctx.role_code LIMIT 1),
        (SELECT control_mode FROM aureka_auth.role_setting_policies WHERE setting_key = v_key AND role_code = '*' LIMIT 1),
        CASE WHEN v_ss.category = 'personal' THEN 'editable' ELSE 'locked' END
    ) INTO v_mode;

    IF v_ss.category NOT IN ('personal', 'policy_governed') OR v_mode <> 'editable' THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Pengaturan ini dikunci oleh kebijakan peran (locked/hidden).');
    END IF;

    INSERT INTO aureka_auth.user_preferences (user_id, setting_key, value_json, updated_at)
    VALUES (ctx.actor_id, v_key, v_val, now())
    ON CONFLICT (user_id, setting_key) DO UPDATE SET
        value_json = EXCLUDED.value_json,
        updated_at = now();

    SELECT coalesce(max(version), 1) + coalesce((SELECT count(*) FROM aureka_auth.system_settings_audit), 0)
      INTO v_ver FROM aureka_auth.system_settings;

    RETURN jsonb_build_object(
        'status', 200,
        'settings_version', v_ver,
        'key', v_key,
        'value', v_val,
        'message', 'Preferensi akun berhasil disimpan.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_update_system(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_key TEXT := btrim(coalesce(p_payload->>'key', ''));
    v_val JSONB := p_payload->'value';
    v_reason TEXT := left(btrim(coalesce(p_payload->>'reason', p_payload->>'change_reason', '')), 500);
    v_cat TEXT := coalesce(NULLIF(btrim(p_payload->>'category'), ''), 'admin_quality');
    v_prev RECORD;
    v_new_ver BIGINT;
    v_global_ver BIGINT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN RETURN '{"status":403}'::jsonb; END IF;

    IF v_key = '' OR v_val IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Kunci dan nilai pengaturan wajib diisi.');
    END IF;
    IF length(v_reason) < 3 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Alasan perubahan (change_reason) wajib diisi minimal 3 karakter untuk jejak audit.');
    END IF;

    SELECT * INTO v_prev FROM aureka_auth.system_settings WHERE key = v_key;
    IF v_prev.key IS NOT NULL THEN
        v_cat := v_prev.category;
    END IF;

    IF v_cat = 'admin_infra' AND ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN') THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Hanya Superadmin/Admin yang dapat mengubah pengaturan infrastruktur atau Maintenance Mode.');
    END IF;

    v_new_ver := coalesce(v_prev.version, 0) + 1;

    INSERT INTO aureka_auth.system_settings (key, value_json, category, version, updated_by, updated_at)
    VALUES (v_key, v_val, v_cat, v_new_ver, ctx.actor_id, now())
    ON CONFLICT (key) DO UPDATE SET
        value_json = EXCLUDED.value_json,
        version = v_new_ver,
        updated_by = ctx.actor_id,
        updated_at = now();

    INSERT INTO aureka_auth.system_settings_audit (
        setting_key, before_json, after_json, change_reason, version, actor_id
    ) VALUES (
        v_key, v_prev.value_json, v_val, v_reason, v_new_ver, ctx.actor_id
    );

    SELECT coalesce(max(version), 1) + coalesce((SELECT count(*) FROM aureka_auth.system_settings_audit), 0)
      INTO v_global_ver FROM aureka_auth.system_settings;

    RETURN jsonb_build_object(
        'status', 200,
        'key', v_key,
        'value', v_val,
        'version', v_new_ver,
        'settings_version', v_global_ver,
        'message', 'Pengaturan sistem berhasil diperbarui dan dicatat pada audit log.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_rollback(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_audit_id BIGINT := CASE WHEN (p_payload->>'audit_id') ~ '^[0-9]+$' THEN (p_payload->>'audit_id')::bigint ELSE NULL END;
    v_reason TEXT := left(btrim(coalesce(p_payload->>'reason', '1-click rollback konfigurasi')), 500);
    v_aud RECORD;
    v_cur RECORD;
    v_new_ver BIGINT;
    v_global_ver BIGINT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP') THEN RETURN '{"status":403}'::jsonb; END IF;
    IF v_audit_id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'audit_id wajib diisi untuk rollback.');
    END IF;

    SELECT * INTO v_aud FROM aureka_auth.system_settings_audit WHERE id = v_audit_id;
    IF v_aud.id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Entri audit tidak ditemukan.');
    END IF;
    IF v_aud.before_json IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Entri audit ini tidak memiliki nilai sebelumnya untuk di-rollback.');
    END IF;

    SELECT * INTO v_cur FROM aureka_auth.system_settings WHERE key = v_aud.setting_key;
    IF v_cur.category = 'admin_infra' AND ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN') THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    v_new_ver := coalesce(v_cur.version, 1) + 1;
    UPDATE aureka_auth.system_settings
       SET value_json = v_aud.before_json,
           version = v_new_ver,
           updated_by = ctx.actor_id,
           updated_at = now()
     WHERE key = v_aud.setting_key;

    INSERT INTO aureka_auth.system_settings_audit (
        setting_key, before_json, after_json, change_reason, version, actor_id
    ) VALUES (
        v_aud.setting_key, v_cur.value_json, v_aud.before_json,
        'Rollback #' || v_audit_id || ': ' || v_reason, v_new_ver, ctx.actor_id
    );

    SELECT coalesce(max(version), 1) + coalesce((SELECT count(*) FROM aureka_auth.system_settings_audit), 0)
      INTO v_global_ver FROM aureka_auth.system_settings;

    RETURN jsonb_build_object(
        'status', 200,
        'key', v_aud.setting_key,
        'restored_value', v_aud.before_json,
        'version', v_new_ver,
        'settings_version', v_global_ver,
        'message', 'Konfigurasi ' || v_aud.setting_key || ' berhasil di-rollback ke nilai sebelumnya.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_delegation_manage(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_action TEXT := lower(btrim(coalesce(p_payload->>'action', 'list')));
    v_del_id BIGINT;
    v_delegate_txt TEXT := btrim(coalesce(p_payload->>'delegate_user_id', ''));
    v_delegator_txt TEXT := btrim(coalesce(p_payload->>'delegator_user_id', ''));
    v_role TEXT := upper(btrim(coalesce(p_payload->>'role_code', 'PMKP')));
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_reason TEXT := left(btrim(coalesce(p_payload->>'reason', '')), 500);
    v_starts TIMESTAMPTZ := CASE WHEN pg_input_is_valid(coalesce(p_payload->>'starts_at', ''), 'timestamptz') THEN (p_payload->>'starts_at')::timestamptz ELSE now() END;
    v_ends TIMESTAMPTZ := CASE WHEN pg_input_is_valid(coalesce(p_payload->>'ends_at', ''), 'timestamptz') THEN (p_payload->>'ends_at')::timestamptz ELSE now() + interval '7 days' END;
    v_global_ver BIGINT := 1;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp AND ctx.role_code <> 'DIREKTUR' THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    IF v_action = 'revoke' THEN
        IF (p_payload->>'id') !~ '^[0-9]+$' THEN
            RETURN jsonb_build_object('status', 400, 'error', 'ID delegasi tidak valid.');
        END IF;
        v_del_id := (p_payload->>'id')::bigint;
        UPDATE aureka_auth.user_delegations
           SET revoked_at = now()
         WHERE id = v_del_id AND revoked_at IS NULL;
        SELECT coalesce(max(version), 1) + coalesce((SELECT count(*) FROM aureka_auth.system_settings_audit), 0)
          INTO v_global_ver FROM aureka_auth.system_settings;
        RETURN jsonb_build_object('status', 200, 'settings_version', v_global_ver, 'message', 'Delegasi Plt/Cuti berhasil dicabut.');
    END IF;

    IF v_action = 'create' THEN
        IF v_delegate_txt !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN
            RETURN jsonb_build_object('status', 400, 'error', 'Penerima delegasi (delegate_user_id) wajib dipilih.');
        END IF;
        IF length(v_reason) < 3 THEN
            RETURN jsonb_build_object('status', 400, 'error', 'Alasan delegasi (Plt/Cuti/Dinas) wajib diisi.');
        END IF;
        IF v_ends <= v_starts THEN
            RETURN jsonb_build_object('status', 400, 'error', 'Tanggal selesai delegasi harus setelah tanggal mulai.');
        END IF;
        INSERT INTO aureka_auth.user_delegations (
            delegator_user_id, delegate_user_id, room_id, role_code, reason, starts_at, ends_at, created_by
        ) VALUES (
            CASE WHEN v_delegator_txt ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' THEN v_delegator_txt::uuid ELSE ctx.actor_id END,
            v_delegate_txt::uuid,
            v_room_id,
            v_role,
            v_reason,
            v_starts,
            v_ends,
            ctx.actor_id
        )
        RETURNING id INTO v_del_id;

        SELECT coalesce(max(version), 1) + coalesce((SELECT count(*) FROM aureka_auth.system_settings_audit), 0)
          INTO v_global_ver FROM aureka_auth.system_settings;

        RETURN jsonb_build_object(
            'status', 200,
            'id', v_del_id,
            'settings_version', v_global_ver,
            'message', 'Delegasi Plt/Cuti berhasil dibuat.'
        );
    END IF;

    RETURN aureka_worksheets.rpc_settings_effective(p_hash, p_payload);
END
$fn$;

-- ============================================================================
-- ENGINE 10: ANALITIK HSOPSC 12 DIMENSI (SUPRESI ANONIMITAS n < 5)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_safety_culture_hsopsc(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_period TEXT := left(btrim(coalesce(p_payload->>'period', '2026')), 16);
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_min_n INTEGER := 5;
    v_total INTEGER := 0;
    v_suppressed BOOLEAN := false;
    v_dims JSONB;
    v_overall_e1 NUMERIC;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF NOT ctx.can_read_all THEN
        v_room_id := coalesce(v_room_id, ctx.primary_room_id);
        IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room_id) THEN
            RETURN '{"status":403}'::jsonb;
        END IF;
    END IF;

    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$' THEN GREATEST((s.value_json#>>'{}')::integer, 5) ELSE 5 END,
        5
    ) INTO v_min_n FROM aureka_auth.system_settings s WHERE s.key = 'hsopsc_min_respondents';

    SELECT count(*)::integer INTO v_total
      FROM aureka_patient_safety.culture_responses cr
     WHERE (v_period = '' OR v_period = 'all' OR cr.survey_period = v_period)
       AND (v_room_id IS NULL OR cr.respondent_room_id = v_room_id);

    v_suppressed := (v_total < v_min_n);

    WITH dim_def(dim_no, code, label, items, reverse_items) AS (
        VALUES
            (1,  'D01', 'Dukungan Manajemen untuk Keselamatan Pasien', ARRAY['B1','B4','F1','F8','F9'], ARRAY[]::text[]),
            (2,  'D02', 'Ekspektasi & Apresiasi Pimpinan Unit', ARRAY['B2','B3','B1_AHRQ','B2_AHRQ'], ARRAY[]::text[]),
            (3,  'D03', 'Ketenagaan, Beban Kerja & Sarana Aman', ARRAY['B5','B6','B7','B8','A2','A5','A7','A14'], ARRAY['A5','A7','A14']),
            (4,  'D04', 'Kerja Sama Tim di Dalam Unit', ARRAY['B9','B12','A1','A3','A4','A11'], ARRAY[]::text[]),
            (5,  'D05', 'Keamanan Psikologis & Keterbukaan Komunikasi', ARRAY['B10','B11','B13','C2_AHRQ','C4_AHRQ','C6_AHRQ'], ARRAY[]::text[]),
            (6,  'D06', 'Umpan Balik & Pelaporan Insiden', ARRAY['B14','B15','C1_AHRQ','C3_AHRQ','C5_AHRQ'], ARRAY[]::text[]),
            (7,  'D07', 'Handoff & Transisi Antar Unit', ARRAY['B16','B17','F3','F5','F7','F11'], ARRAY['B17','F3','F5','F7','F11']),
            (8,  'D08', 'Respon Non-Punitif terhadap Kesalahan', ARRAY['B18','A8','A12','A16'], ARRAY['A8','A12','A16']),
            (9,  'D09', 'Pembelajaran Organisasi & Perbaikan Berkelanjutan', ARRAY['B19','B20','A6','A9','A13'], ARRAY[]::text[]),
            (10, 'D10', 'Keterlibatan Pasien & Keluarga', ARRAY['B21','B22','B23'], ARRAY[]::text[]),
            (11, 'D11', 'Perlindungan Staf & Pencegahan Kekerasan Kerja', ARRAY['B24','B25'], ARRAY[]::text[]),
            (12, 'D12', 'Kesejahteraan Staf, Beban Kognitif & Budaya Kerja', ARRAY['C1','C2','C4','C5','C6','C7','C8','C9'], ARRAY['C4','C5','C6'])
    ),
    scored AS (
        SELECT
            d.dim_no,
            d.code,
            d.label,
            count(val_num) AS valid_answers,
            count(*) FILTER (
                WHERE (NOT (k = ANY(d.reverse_items)) AND val_num >= 4)
                   OR ((k = ANY(d.reverse_items)) AND val_num <= 2)
            ) AS positive_answers
          FROM dim_def d
          LEFT JOIN aureka_patient_safety.culture_responses cr
            ON (v_period = '' OR v_period = 'all' OR cr.survey_period = v_period)
           AND (v_room_id IS NULL OR cr.respondent_room_id = v_room_id)
          LEFT JOIN LATERAL (
              SELECT
                  item_key AS k,
                  CASE
                      WHEN (cr.answers->>item_key) ~ '^[1-5](\.0+)?$' THEN (cr.answers->>item_key)::numeric
                      ELSE NULL
                  END AS val_num
                FROM unnest(d.items) AS item_key
          ) ans ON ans.val_num IS NOT NULL
         GROUP BY d.dim_no, d.code, d.label
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'dim_no', s.dim_no,
        'code', s.code,
        'label', s.label,
        'positive_pct', CASE
            WHEN v_suppressed OR s.valid_answers = 0 THEN NULL
            ELSE round((s.positive_answers::numeric / s.valid_answers::numeric) * 100.0, 1)
        END,
        'tier', CASE
            WHEN v_suppressed OR s.valid_answers = 0 THEN 'suppressed'
            WHEN (s.positive_answers::numeric / s.valid_answers::numeric) * 100.0 >= 75.0 THEN 'strength'
            WHEN (s.positive_answers::numeric / s.valid_answers::numeric) * 100.0 >= 50.0 THEN 'developing'
            ELSE 'needs_improvement'
        END
    ) ORDER BY s.dim_no), '[]'::jsonb)
      INTO v_dims
      FROM scored s;

    IF NOT v_suppressed THEN
        SELECT round(avg((cr.answers->>'E1')::numeric), 2)
          INTO v_overall_e1
          FROM aureka_patient_safety.culture_responses cr
         WHERE (v_period = '' OR v_period = 'all' OR cr.survey_period = v_period)
           AND (v_room_id IS NULL OR cr.respondent_room_id = v_room_id)
           AND (cr.answers->>'E1') ~ '^[1-5](\.0+)?$';
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'period', v_period,
        'room_id', v_room_id,
        'min_respondents', v_min_n,
        'respondent_count', CASE WHEN v_suppressed THEN NULL ELSE v_total END,
        'actual_count_below_threshold', v_suppressed,
        'suppressed', v_suppressed,
        'suppression_notice', CASE
            WHEN v_suppressed THEN format('Skor dimensi HSOPSC disupresi karena jumlah responden kurang dari ambang anonimitas (n < %s).', v_min_n)
            ELSE NULL
        END,
        'mean_safety_grade', v_overall_e1,
        'dimensions', v_dims
    );
END
$fn$;

-- ============================================================================
-- LEAST-PRIVILEGE GRANTS (REVOKE PUBLIC, GRANT EXECUTE TO aureka_worksheet_runtime)
-- ============================================================================
DO $$
DECLARE
    fn TEXT;
    fns TEXT[] := ARRAY[
        'aureka_worksheets.rpc_monthly_validation_status(text, jsonb)',
        'aureka_worksheets.rpc_monthly_validation_submit(text, jsonb)',
        'aureka_worksheets.rpc_import_batches_list(text, jsonb)',
        'aureka_worksheets.rpc_import_batch_stage_commit(text, jsonb)',
        'aureka_worksheets.rpc_staff_alias_candidates(text, jsonb)',
        'aureka_worksheets.rpc_staff_alias_merge(text, jsonb)',
        'aureka_worksheets.rpc_public_ikp_links_list(text, jsonb)',
        'aureka_worksheets.rpc_public_ikp_link_rotate(text, jsonb)',
        'aureka_worksheets.rpc_public_ikp_submit(jsonb)',
        'aureka_worksheets.rpc_public_ikp_triage(text, jsonb)',
        'aureka_worksheets.rpc_cp_templates_list(text, jsonb)',
        'aureka_worksheets.rpc_cp_audit_save_mapped(text, jsonb)',
        'aureka_worksheets.rpc_certificate_issue(text, jsonb)',
        'aureka_worksheets.rpc_public_certificate_verify(jsonb)',
        'aureka_worksheets.rpc_approval_queue_list(text, jsonb)',
        'aureka_worksheets.rpc_approval_decide(text, jsonb)',
        'aureka_worksheets.rpc_spo_expiry_radar(text, jsonb)',
        'aureka_worksheets.rpc_r2_quota_check_and_reserve(text, jsonb)',
        'aureka_worksheets.rpc_nara_rag_search(text, jsonb)',
        'aureka_worksheets.rpc_nara_document_index_chunk(text, jsonb)',
        'aureka_worksheets.rpc_nara_chat(text, jsonb)',
        'aureka_worksheets.rpc_public_portal_get(jsonb)',
        'aureka_worksheets.rpc_public_portal_publish(text, jsonb)',
        'aureka_worksheets.rpc_settings_effective(text, jsonb)',
        'aureka_worksheets.rpc_settings_preferences_save(text, jsonb)',
        'aureka_worksheets.rpc_settings_update_system(text, jsonb)',
        'aureka_worksheets.rpc_settings_rollback(text, jsonb)',
        'aureka_worksheets.rpc_settings_delegation_manage(text, jsonb)',
        'aureka_worksheets.rpc_safety_culture_hsopsc(text, jsonb)'
    ];
BEGIN
    FOREACH fn IN ARRAY fns LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END
$$;

REVOKE ALL ON FUNCTION aureka_worksheets.fn_effective_room_profiles(bigint, integer) FROM PUBLIC;
