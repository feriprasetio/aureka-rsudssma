-- AUREKA RSUD SSMA — Connected Workspaces Canonical Normalizers & Scoped Neon RPCs
-- Strictly additive & idempotent: CREATE OR REPLACE FUNCTION, CREATE INDEX IF NOT EXISTS.
-- NO DROP TABLE, NO DROP COLUMN, NO TRUNCATE, NO destructive schema changes.
-- Follows db/neon/patient_register_rpc.sql security model:
--   SECURITY DEFINER + SET search_path = pg_catalog + aureka_worksheets.identity_for(p_hash)
--   REVOKE ALL FROM PUBLIC; GRANT EXECUTE TO aureka_worksheet_runtime.

-- ============================================================================
-- 0. ADDITIVE PERFORMANCE INDEXES (IF NOT EXISTS)
-- ============================================================================
CREATE INDEX IF NOT EXISTS idx_quality_records_year_room_date_active
    ON aureka_quality.quality_records (profile_year, room_id, record_date DESC)
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_quality_record_responses_ind_rec
    ON aureka_quality.quality_record_responses (indicator_id, record_id);

-- ============================================================================
-- 1. CANONICAL NORMALIZATION HELPERS (5 FUNCTIONS + BUCKET/RISK HELPERS)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_quality.fn_norm_rm(
    p_core_data jsonb,
    p_subject_json jsonb DEFAULT '{}'::jsonb
) RETURNS text
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_raw text;
    v_clean text;
BEGIN
    v_raw := coalesce(
        NULLIF(btrim(p_core_data->'form_fields'->>'No. Rekam Medis'), ''),
        NULLIF(btrim(p_core_data->'form_fields'->>'No. RM'), ''),
        NULLIF(btrim(p_core_data->'form_fields'->>'No RM'), ''),
        NULLIF(btrim(p_core_data->>'No. Rekam Medis'), ''),
        NULLIF(btrim(p_core_data->>'No. RM'), ''),
        NULLIF(btrim(p_core_data->>'No RM'), ''),
        NULLIF(btrim(p_core_data->>'mrn'), ''),
        NULLIF(btrim(p_subject_json->>'No. Rekam Medis'), ''),
        NULLIF(btrim(p_subject_json->>'No. RM'), ''),
        NULLIF(btrim(p_subject_json->>'No RM'), ''),
        NULLIF(btrim(p_subject_json->>'mrn'), '')
    );
    IF v_raw IS NULL THEN
        RETURN NULL;
    END IF;
    v_clean := regexp_replace(v_raw, '\.0+$', '');
    v_clean := upper(regexp_replace(v_clean, '[\s\-\./_]+', '', 'g'));
    IF v_clean = '' THEN
        RETURN NULL;
    END IF;
    IF v_clean ~ '^0+$' THEN
        RETURN '0';
    END IF;
    RETURN regexp_replace(v_clean, '^0+([0-9])', '\1');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_quality.fn_norm_los(
    p_core_data jsonb
) RETURNS numeric
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_raw text;
    v_in text;
    v_out text;
    d_in date;
    d_out date;
    v_num numeric;
BEGIN
    v_raw := coalesce(
        NULLIF(btrim(p_core_data->'form_fields'->>'Lenght of Stay'), ''),
        NULLIF(btrim(p_core_data->'form_fields'->>'Length of Stay'), ''),
        NULLIF(btrim(p_core_data->'form_fields'->>'LOS'), ''),
        NULLIF(btrim(p_core_data->>'Lenght of Stay'), ''),
        NULLIF(btrim(p_core_data->>'Length of Stay'), ''),
        NULLIF(btrim(p_core_data->>'los'), '')
    );
    IF v_raw IS NOT NULL THEN
        v_raw := replace(regexp_replace(v_raw, '[^0-9\.,]', '', 'g'), ',', '.');
        IF v_raw ~ '^[0-9]+(\.[0-9]+)?$' THEN
            v_num := v_raw::numeric;
            IF v_num BETWEEN 0 AND 365 THEN
                RETURN v_num;
            END IF;
        END IF;
    END IF;

    v_in := coalesce(
        NULLIF(btrim(p_core_data->'form_fields'->>'Tanggal Masuk'), ''),
        NULLIF(btrim(p_core_data->>'Tanggal Masuk'), '')
    );
    v_out := coalesce(
        NULLIF(btrim(p_core_data->'form_fields'->>'Tanggal Keluar'), ''),
        NULLIF(btrim(p_core_data->'form_fields'->>'Tanggal Pulang'), ''),
        NULLIF(btrim(p_core_data->>'Tanggal Keluar'), '')
    );
    IF v_in ~ '^\d{4}-\d{2}-\d{2}' AND v_out ~ '^\d{4}-\d{2}-\d{2}' THEN
        BEGIN
            d_in := substr(v_in, 1, 10)::date;
            d_out := substr(v_out, 1, 10)::date;
            IF (d_out - d_in) BETWEEN 0 AND 365 THEN
                RETURN (d_out - d_in)::numeric;
            END IF;
        EXCEPTION WHEN OTHERS THEN
            RETURN NULL;
        END;
    END IF;
    RETURN NULL;
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_quality.fn_extract_staff_roles(
    p_room_id bigint,
    p_core_data jsonb
) RETURNS TABLE(role_field text, raw_name text)
LANGUAGE sql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
    WITH keys(k) AS (
        VALUES
            ('DPJP'),
            ('Dpjp'),
            ('Dokter Umum'),
            ('Nama Dokter'),
            ('Dokter'),
            ('Dokter Pengirim'),
            ('Dokter Pengirim (Umum)'),
            ('Dokter Pengirim (Umum)2'),
            ('Nama Dokter yang Diundang'),
            ('Perawat Penerima'),
            ('Perawat'),
            ('Bidan Penerima'),
            ('Nutrisionis'),
            ('Analis Penerima'),
            ('Radiografer Penerima'),
            ('Nama Terapis'),
            ('Nama MPP'),
            ('Petugas IT'),
            ('Nama Supir'),
            ('CI/Penanggung Jawab')
    ),
    extracted AS (
        SELECT
            keys.k AS role_field,
            btrim(coalesce(
                NULLIF(btrim(p_core_data->'form_fields'->>keys.k), ''),
                NULLIF(btrim(p_core_data->>keys.k), '')
            )) AS raw_name
          FROM keys
    )
    SELECT e.role_field, e.raw_name
      FROM extracted e
     WHERE e.raw_name IS NOT NULL
       AND length(e.raw_name) >= 2
       AND lower(e.raw_name) NOT IN ('-', '—', 'n/a', 'na', 'tidak ada', 'kosong', 'belum ada')
       AND p_room_id IS NOT NULL
$fn$;

CREATE OR REPLACE FUNCTION aureka_quality.fn_is_mortality_record(
    p_room_id bigint,
    p_core_data jsonb,
    p_responses jsonb DEFAULT '{}'::jsonb
) RETURNS boolean
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_status text;
    v_resp jsonb;
    v_code text;
BEGIN
    v_status := coalesce(
        p_core_data->'form_fields'->>'Status Pulang',
        p_core_data->'form_fields'->>'Cara Pulang',
        p_core_data->>'Status Pulang',
        p_core_data->>'discharge_status',
        ''
    );
    IF v_status ILIKE '%Meninggal%' THEN
        RETURN true;
    END IF;

    v_resp := CASE
        WHEN p_responses IS NOT NULL AND jsonb_typeof(p_responses) = 'object' AND p_responses <> '{}'::jsonb
            THEN p_responses
        ELSE coalesce(p_core_data->'indicator_values', '{}'::jsonb)
    END;

    IF jsonb_typeof(v_resp) = 'object' THEN
        IF p_room_id = 6 AND v_resp ? '6.1' THEN
            v_code := coalesce(v_resp->'6.1'->>'code', v_resp->>'6.1', '');
            IF v_code IN ('2', '3') OR v_code ILIKE '%Meninggal%' OR v_code ILIKE '%(Code 3)%' THEN
                RETURN true;
            END IF;
        END IF;
        IF p_room_id = 20 AND v_resp ? '20.6' THEN
            v_code := coalesce(v_resp->'20.6'->>'code', v_resp->>'20.6', '');
            IF v_code IN ('2', '3') OR v_code ILIKE '%Meninggal%' OR v_code ILIKE '%(Code 3)%' THEN
                RETURN true;
            END IF;
        END IF;
        IF p_room_id = 26 AND v_resp ? '26.11' THEN
            v_code := coalesce(v_resp->'26.11'->>'code', v_resp->>'26.11', '');
            IF v_code IN ('2', '3') OR v_code ILIKE '%Meninggal%' OR v_code ILIKE '%(Code 3)%' THEN
                RETURN true;
            END IF;
        END IF;
    END IF;
    RETURN false;
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_quality.fn_indicator_domain(
    p_indicator_type text,
    p_category text,
    p_title text
) RETURNS text
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    t text := coalesce(p_indicator_type, '');
    c text := coalesce(p_category, '');
    ti text := coalesce(p_title, '');
BEGIN
    IF t ILIKE '%Audit Medis%' THEN
        RETURN 'AUDIT_MEDIS';
    ELSIF t ILIKE '%Keselamatan Pasien%' OR c ILIKE '%SKP%'
       OR ti ILIKE '%identifikasi pasien%' OR ti ILIKE '%pasien jatuh%'
       OR ti ILIKE '%high alert%' OR ti ILIKE '%tepat lokasi%'
       OR ti ILIKE '%komunikasi pra-rujukan%' THEN
        RETURN 'SKP';
    ELSIF t ILIKE '%OPPE%' THEN
        RETURN 'OPPE';
    ELSIF t ILIKE '%Pendidikan%' OR ti ILIKE '%mahasiswa%' OR ti ILIKE '%orientasi%' OR ti ILIKE '%pertemuan ilmiah%' THEN
        RETURN 'DIKLAT_MAHASISWA';
    ELSIF t ILIKE '%Manajemen Risiko%' THEN
        RETURN 'MANAJEMEN_RISIKO';
    ELSIF c ILIKE '%INM%' OR t ILIKE '%INM%' THEN
        RETURN 'INM';
    ELSIF c ILIKE '%IMP-RS%' OR t ILIKE '%IMP-RS%' THEN
        RETURN 'IMP-RS';
    ELSIF c ILIKE '%IMP-Unit%' OR t ILIKE '%IMP-Unit%' THEN
        RETURN 'IMP-Unit';
    ELSE
        RETURN 'SPM_DERIVED';
    END IF;
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_quality.fn_indicator_bucket(
    p_indicator_type text,
    p_category text
) RETURNS text
LANGUAGE sql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
    SELECT CASE
        WHEN coalesce(p_category, '') ILIKE '%INM%' OR coalesce(p_indicator_type, '') ILIKE '%INM%' THEN 'INM'
        WHEN coalesce(p_category, '') ILIKE '%IMP-RS%' OR coalesce(p_indicator_type, '') ILIKE '%IMP-RS%' THEN 'IMP-RS'
        ELSE 'IMP-Unit'
    END
$fn$;

CREATE OR REPLACE FUNCTION aureka_risk.fn_calc_risk_score(
    p_likelihood integer,
    p_impact integer
) RETURNS smallint
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    m smallint[][] := ARRAY[
        ARRAY[1, 3, 6, 12, 20],
        ARRAY[2, 7, 11, 15, 21],
        ARRAY[4, 9, 13, 18, 22],
        ARRAY[5, 10, 16, 19, 24],
        ARRAY[8, 14, 17, 23, 25]
    ];
    l int := LEAST(GREATEST(coalesce(p_likelihood, 3), 1), 5);
    i int := LEAST(GREATEST(coalesce(p_impact, 3), 1), 5);
BEGIN
    RETURN m[l][i];
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_risk.fn_calc_risk_level(
    p_score integer
) RETURNS text
LANGUAGE sql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
    SELECT CASE
        WHEN coalesce(p_score, 0) >= 20 THEN 'Sangat Tinggi'
        WHEN coalesce(p_score, 0) >= 15 THEN 'Tinggi'
        WHEN coalesce(p_score, 0) >= 10 THEN 'Sedang'
        WHEN coalesce(p_score, 0) >= 5 THEN 'Rendah'
        ELSE 'Sangat Rendah'
    END
$fn$;

-- ============================================================================
-- 2. INTERNAL SESSION & SCOPE HELPER FOR CONNECTED WORKSPACES
-- ============================================================================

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
        (r.code IN ('ADMIN', 'PMKP', 'SUPER_ADMIN', 'DIREKTUR', 'MANAGEMENT', 'KABID', 'DEWAN_PENGAWAS')) AS can_read_all,
        (r.code IN ('ADMIN', 'PMKP', 'SUPER_ADMIN')) AS is_admin_or_pmkp
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_auth.auth_users u ON u.id = i.uid
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active
     WHERE p_hash IS NOT NULL AND p_hash ~ '^[0-9a-f]{64}$'
     LIMIT 1
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets._room_allowed(
    p_actor uuid,
    p_primary_room bigint,
    p_can_read_all boolean,
    p_requested_room bigint
) RETURNS boolean
LANGUAGE sql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
    SELECT
        p_can_read_all
        OR p_requested_room IS NULL
        OR p_requested_room = p_primary_room
        OR EXISTS (
            SELECT 1
              FROM aureka_system.user_room_assignments a
             WHERE a.user_id = p_actor
               AND a.room_id = p_requested_room
               AND a.is_active
        )
$fn$;

-- Helper to resolve a room_id from either integer room_id or unit_name text.
CREATE OR REPLACE FUNCTION aureka_worksheets._resolve_room_id(
    p_room_id bigint,
    p_unit_name text,
    p_fallback bigint DEFAULT 1
) RETURNS bigint
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_id bigint;
BEGIN
    IF p_room_id IS NOT NULL AND p_room_id BETWEEN 1 AND 38 THEN
        RETURN p_room_id;
    END IF;
    IF p_unit_name IS NOT NULL AND btrim(p_unit_name) <> '' THEN
        SELECT m.id INTO v_id
          FROM public.master_rooms m
         WHERE lower(m.name) = lower(btrim(p_unit_name))
            OR m.name ILIKE '%' || btrim(p_unit_name) || '%'
         ORDER BY (lower(m.name) = lower(btrim(p_unit_name))) DESC, m.id
         LIMIT 1;
        IF v_id IS NOT NULL THEN
            RETURN v_id;
        END IF;
    END IF;
    RETURN coalesce(NULLIF(p_fallback, 0), 1);
END
$fn$;

-- ============================================================================
-- 3. DASHBOARD & 7 DOMAIN OVERVIEWS + MONITORING (3 TABS)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_dashboard_overview(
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
    v_domain text := coalesce(NULLIF(btrim(p_payload->>'domain'), ''), 'exec');
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room bigint;
    v_kpis jsonb := '[]'::jsonb;
    v_priorities jsonb := '[]'::jsonb;
    v_meta jsonb := '{}'::jsonb;

    -- Shared live counts
    v_total_records bigint := 0;
    v_units_reporting bigint := 0;
    v_inm_avg numeric := NULL;
    v_inm_met bigint := 0;
    v_inm_total bigint := 0;
    v_imprs_total bigint := 0;
    v_impu_total bigint := 0;
    v_ikp_open bigint := 0;
    v_ikp_total bigint := 0;
    v_risk_high bigint := 0;
    v_risk_total bigint := 0;
    v_rtl_overdue bigint := 0;
    v_rtl_active bigint := 0;
    v_cp_count bigint := 0;
    v_cp_avg numeric := NULL;
    v_ppk_count bigint := 0;
    v_audit_medis_total bigint := 0;
    v_audit_medis_reviewed bigint := 0;
    v_mort_total bigint := 0;
    v_mort_audited bigint := 0;
    v_oppe_count bigint := 0;
    v_fppe_count bigint := 0;
    v_spm_total bigint := 0;
    v_spm_measured bigint := 0;
    v_staff_count bigint := 0;
    v_pic_assigned bigint := 0;
    v_iht_count bigint := 0;
    v_ext_count bigint := 0;
    v_student_count bigint := 0;
    v_cert_count bigint := 0;
    v_sk_count bigint := 0;
    v_spo_count bigint := 0;
    v_spo_review bigint := 0;
    v_rec_active bigint := 0;
    v_eval_count bigint := 0;
    v_mit_pending bigint := 0;
    v_meeting_count bigint := 0;
    v_culture_count bigint := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF v_req_room IS NOT NULL AND v_req_room NOT BETWEEN 1 AND 38 THEN
        RETURN '{"status":400}'::jsonb;
    END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    -- Fast core quality metrics
    SELECT count(*), count(DISTINCT q.room_id)
      INTO v_total_records, v_units_reporting
      FROM aureka_quality.quality_records q
     WHERE q.profile_year = v_year
       AND q.archived_at IS NULL
       AND (v_room IS NULL OR q.room_id = v_room);

    -- Indicator profile & INM live aggregation
    WITH prof_stats AS (
        SELECT
            p.id,
            p.code,
            p.title,
            p.room_id,
            aureka_quality.fn_indicator_bucket(p.indicator_type, p.category) AS bucket,
            p.target_operator,
            p.target_value,
            (p.target_operator IN ('<=', '<') OR (p.target_operator = '=' AND coalesce(p.target_value, 100) <= 5)) AS lower_better,
            count(r.id) FILTER (WHERE r.response_code = 1) AS c1,
            count(r.id) FILTER (WHERE r.response_code = 3) AS c3,
            count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
          FROM aureka_quality.indicator_profiles p
          LEFT JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
          LEFT JOIN aureka_quality.quality_records q ON q.id = r.record_id AND q.archived_at IS NULL
         WHERE p.profile_year = v_year
           AND p.is_active
           AND (v_room IS NULL OR p.room_id = v_room)
         GROUP BY p.id
    ),
    scored AS (
        SELECT
            *,
            CASE WHEN den > 0 THEN round(((CASE WHEN lower_better THEN c3 ELSE c1 END)::numeric / den::numeric) * 100, 2) ELSE NULL END AS rate
          FROM prof_stats
    ),
    evaluated AS (
        SELECT
            *,
            CASE
                WHEN rate IS NULL THEN 'empty'
                WHEN lower_better AND rate <= coalesce(target_value, 0) + 0.001 THEN 'ok'
                WHEN NOT lower_better AND rate + 0.001 >= coalesce(target_value, 100) THEN 'ok'
                ELSE 'warn'
            END AS st
          FROM scored
    )
    SELECT
        count(*) FILTER (WHERE bucket = 'INM'),
        count(*) FILTER (WHERE bucket = 'INM' AND st = 'ok'),
        round(avg(rate) FILTER (WHERE bucket = 'INM' AND rate IS NOT NULL AND NOT lower_better), 1),
        count(*) FILTER (WHERE bucket = 'IMP-RS'),
        count(*) FILTER (WHERE bucket = 'IMP-Unit')
      INTO v_inm_total, v_inm_met, v_inm_avg, v_imprs_total, v_impu_total
      FROM evaluated;

    SELECT count(*), count(*) FILTER (WHERE status <> 'closed')
      INTO v_ikp_total, v_ikp_open
      FROM aureka_patient_safety.incidents
     WHERE (v_room IS NULL OR room_id = v_room OR room_id IS NULL);

    SELECT count(*), count(*) FILTER (WHERE risk_level IN ('Tinggi', 'Sangat Tinggi'))
      INTO v_risk_total, v_risk_high
      FROM aureka_risk.risk_register
     WHERE (v_room IS NULL OR unit_id = v_room OR unit_id IS NULL);

    SELECT count(*) FILTER (WHERE status IN ('terbuka', 'berjalan')),
           count(*) FILTER (WHERE status IN ('terbuka', 'berjalan') AND due_date < CURRENT_DATE)
      INTO v_rtl_active, v_rtl_overdue
      FROM aureka_governance.actions
     WHERE (v_room IS NULL OR assigned_room_id = v_room OR assigned_room_id IS NULL);

    IF v_domain = 'exec' THEN
        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'Capaian INM', 'value', coalesce(v_inm_avg::text || '%', v_inm_met::text || '/' || v_inm_total::text), 'sub', format('%s dari %s indikator tercapai', v_inm_met, v_inm_total), 'tone', CASE WHEN v_inm_avg >= 85 THEN 'ok' ELSE 'warn' END),
            jsonb_build_object('label', 'Kepatuhan Lapor Unit', 'value', format('%s / 38', v_units_reporting), 'sub', format('%s entri logbook tahun %s', v_total_records, v_year), 'tone', CASE WHEN v_units_reporting >= 30 THEN 'ok' ELSE 'default' END),
            jsonb_build_object('label', 'Total Episode Tercatat', 'value', v_total_records::text, 'sub', format('Periode %s aktif', v_year), 'tone', 'default'),
            jsonb_build_object('label', 'Insiden IKP Aktif', 'value', v_ikp_open::text, 'sub', format('%s total laporan IKP', v_ikp_total), 'tone', CASE WHEN v_ikp_open > 0 THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('label', 'Risiko Tinggi / Ekstrem', 'value', v_risk_high::text, 'sub', format('%s total risk register', v_risk_total), 'tone', CASE WHEN v_risk_high > 0 THEN 'bad' ELSE 'ok' END),
            jsonb_build_object('label', 'RTL Overdue', 'value', v_rtl_overdue::text, 'sub', format('%s tindak lanjut aktif', v_rtl_active), 'tone', CASE WHEN v_rtl_overdue > 0 THEN 'bad' ELSE 'ok' END)
        );
        SELECT coalesce(jsonb_agg(item), '[]'::jsonb) INTO v_priorities FROM (
            SELECT jsonb_build_object(
                'domain', 'Indikator Mutu',
                'title', format('%s · %s', p.code, p.title),
                'unit', coalesce(m.name, p.unit_name),
                'metric', format('%s%% (Target %s)', round(((CASE WHEN (p.target_operator IN ('<=','<') OR (p.target_operator='=' AND coalesce(p.target_value,100)<=5)) THEN count(r.id) FILTER (WHERE r.response_code=3) ELSE count(r.id) FILTER (WHERE r.response_code=1) END)::numeric / NULLIF(count(r.id) FILTER (WHERE r.response_code IN (1,2,3)),0)) * 100, 1), coalesce(p.target_text, '100%')),
                'slug', 'quality',
                'tone', 'warn'
            ) AS item
              FROM aureka_quality.indicator_profiles p
              JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
              LEFT JOIN public.master_rooms m ON m.id = p.room_id
             WHERE p.profile_year = v_year AND p.is_active
               AND (v_room IS NULL OR p.room_id = v_room)
             GROUP BY p.id, m.name
            HAVING count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) >= 5
               AND (
                   (p.target_operator NOT IN ('<=','<') AND ((count(r.id) FILTER (WHERE r.response_code=1))::numeric / NULLIF(count(r.id) FILTER (WHERE r.response_code IN (1,2,3)),0)) * 100 < coalesce(p.target_value, 100))
                   OR (p.target_operator IN ('<=','<') AND ((count(r.id) FILTER (WHERE r.response_code=3))::numeric / NULLIF(count(r.id) FILTER (WHERE r.response_code IN (1,2,3)),0)) * 100 > coalesce(p.target_value, 0))
               )
             ORDER BY count(r.id) DESC
             LIMIT 10
        ) t;
    ELSIF v_domain = 'clinical' THEN
        SELECT count(*), round(avg(CASE WHEN (calculation_json->>'compliance_pct') ~ '^[0-9]+(\.[0-9]+)?$' THEN (calculation_json->>'compliance_pct')::numeric ELSE NULL END), 1)
          INTO v_cp_count, v_cp_avg
          FROM aureka_quality.clinical_pathway_audits
         WHERE (v_room IS NULL OR room_id = v_room);
        SELECT count(*) INTO v_ppk_count FROM aureka_quality.ppk_documents WHERE status = 'ACTIVE';
        SELECT count(DISTINCT q.id) INTO v_audit_medis_total
          FROM aureka_quality.quality_records q
          JOIN aureka_quality.quality_record_responses r ON r.record_id = q.id
          JOIN aureka_quality.indicator_profiles p ON p.id = r.indicator_id
         WHERE q.profile_year = v_year AND q.archived_at IS NULL
           AND coalesce(p.indicator_type,'') ILIKE '%Audit Medis%'
           AND (v_room IS NULL OR q.room_id = v_room);
        SELECT count(*) INTO v_audit_medis_reviewed FROM aureka_quality.audit_medis;
        SELECT count(*) INTO v_mort_total
          FROM aureka_quality.quality_records q
         WHERE q.profile_year = v_year AND q.archived_at IS NULL
           AND (v_room IS NULL OR q.room_id = v_room)
           AND aureka_quality.fn_is_mortality_record(q.room_id, q.core_data, '{}'::jsonb);
        SELECT count(*) INTO v_mort_audited
          FROM aureka_quality.clinical_death_audits
         WHERE audit_type = 'death' AND (v_room IS NULL OR room_id = v_room);
        SELECT count(*) INTO v_oppe_count FROM aureka_quality.oppe_assessments WHERE period_year = v_year AND (v_room IS NULL OR room_id = v_room);
        SELECT count(*) INTO v_fppe_count FROM aureka_quality.oppe_fppe_evaluations WHERE (v_room IS NULL OR room_id = v_room);

        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'Kepatuhan Clinical Pathway', 'value', coalesce(v_cp_avg::text || '%', '—'), 'sub', format('%s evaluasi CP tersimpan', v_cp_count), 'tone', CASE WHEN coalesce(v_cp_avg, 0) >= 80 THEN 'ok' ELSE 'default' END),
            jsonb_build_object('label', 'PPK Aktif', 'value', v_ppk_count::text, 'sub', 'Pustaka Panduan Praktik Klinis', 'tone', 'default'),
            jsonb_build_object('label', 'Audit Medis Belum Telaah', 'value', GREATEST(v_audit_medis_total - v_audit_medis_reviewed, 0)::text, 'sub', format('%s kasus dari 55 indikator · %s ditelaah', v_audit_medis_total, v_audit_medis_reviewed), 'tone', CASE WHEN v_audit_medis_total > v_audit_medis_reviewed THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('label', 'Mortalitas Belum Audit', 'value', GREATEST(v_mort_total - v_mort_audited, 0)::text, 'sub', format('%s kasus meninggal · %s diaudit', v_mort_total, v_mort_audited), 'tone', CASE WHEN v_mort_total > v_mort_audited THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('label', 'Cakupan OPPE / FPPE', 'value', format('%s / %s', v_oppe_count, v_fppe_count), 'sub', format('Evaluasi periode %s', v_year), 'tone', 'default')
        );
        SELECT coalesce(jsonb_agg(item), '[]'::jsonb) INTO v_priorities FROM (
            SELECT jsonb_build_object(
                'domain', 'Audit Medis',
                'title', regexp_replace(p.indicator_type, '^\(?IMP-Unit\)?\s*Audit Medis\s*', '', 'i'),
                'unit', coalesce(m.name, p.unit_name),
                'metric', format('%s kasus tercatat', count(DISTINCT r.record_id)),
                'slug', 'clinical-death',
                'tone', 'default'
            ) AS item
              FROM aureka_quality.indicator_profiles p
              JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
              LEFT JOIN public.master_rooms m ON m.id = p.room_id
             WHERE p.profile_year = v_year AND coalesce(p.indicator_type,'') ILIKE '%Audit Medis%'
               AND (v_room IS NULL OR p.room_id = v_room)
             GROUP BY p.indicator_type, m.name, p.unit_name
             ORDER BY count(DISTINCT r.record_id) DESC
             LIMIT 8
        ) t;
    ELSIF v_domain = 'pmkp' THEN
        SELECT count(*) INTO v_meeting_count FROM aureka_system.pmkp_meetings;
        SELECT count(*) INTO v_culture_count FROM aureka_patient_safety.culture_responses WHERE survey_period = v_year::text;
        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'Indikator INM', 'value', format('%s / %s', v_inm_met, v_inm_total), 'sub', coalesce('Rata-rata ' || v_inm_avg::text || '%', 'Periode ' || v_year::text), 'tone', CASE WHEN v_inm_met > 0 THEN 'ok' ELSE 'default' END),
            jsonb_build_object('label', 'IMP-RS & IMP-Unit', 'value', format('%s · %s', v_imprs_total, v_impu_total), 'sub', 'Profil indikator aktif', 'tone', 'default'),
            jsonb_build_object('label', 'Insiden IKP Terbuka', 'value', v_ikp_open::text, 'sub', format('%s total insiden · %s survei SBK', v_ikp_total, v_culture_count), 'tone', CASE WHEN v_ikp_open > 0 THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('label', 'Risiko Tinggi / Ekstrem', 'value', v_risk_high::text, 'sub', format('%s total register risiko', v_risk_total), 'tone', CASE WHEN v_risk_high > 0 THEN 'bad' ELSE 'ok' END),
            jsonb_build_object('label', 'Agenda PMKP', 'value', v_meeting_count::text, 'sub', 'Rapat & kegiatan sekretariat', 'tone', 'default')
        );
        v_priorities := jsonb_build_array(
            jsonb_build_object('domain', 'Indikator Mutu', 'title', 'Pantau Capaian INM, IMP-RS, dan IMP-Unit', 'unit', 'Semua Unit', 'metric', format('%s entri logbook', v_total_records), 'slug', 'quality', 'tone', 'ok'),
            jsonb_build_object('domain', 'Keselamatan Pasien', 'title', 'Tindak Lanjut & Investigasi RCA Insiden IKP', 'unit', 'Komite PMKP', 'metric', format('%s IKP terbuka', v_ikp_open), 'slug', 'safety', 'tone', CASE WHEN v_ikp_open > 0 THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('domain', 'Manajemen Risiko', 'title', 'Pembaruan Risk Register & Mitigasi RTP', 'unit', 'Komite PMKP', 'metric', format('%s risiko tercatat', v_risk_total), 'slug', 'risk', 'tone', 'default'),
            jsonb_build_object('domain', 'Sekretariat', 'title', 'Agenda Rapat, Notulensi & Korespondensi PMKP', 'unit', 'Sekretariat PMKP', 'metric', format('%s agenda', v_meeting_count), 'slug', 'secretariat', 'tone', 'default')
        );
    ELSIF v_domain = 'ops' THEN
        SELECT count(*) INTO v_spm_total FROM aureka_quality.spm_indicators WHERE is_active;
        SELECT count(DISTINCT indicator_id) INTO v_spm_measured FROM aureka_quality.spm_monthly_measurements WHERE profile_year = v_year;
        SELECT count(*) INTO v_staff_count FROM aureka_quality.staff_directory WHERE directory_status <> 'inactive';
        SELECT count(DISTINCT room_id) INTO v_pic_assigned FROM aureka_system.user_room_assignments WHERE is_active;
        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'Indikator SPM Aktif', 'value', v_spm_total::text, 'sub', format('%s terukur manual · auto-derive aktif', v_spm_measured), 'tone', 'default'),
            jsonb_build_object('label', 'Total SDM Terdaftar', 'value', v_staff_count::text, 'sub', 'Direktori SDM + deteksi logbook 26 unit', 'tone', 'default'),
            jsonb_build_object('label', 'Cakupan PIC 38 Unit', 'value', format('%s / 38', v_pic_assigned), 'sub', 'Unit dengan penugasan aktif', 'tone', CASE WHEN v_pic_assigned >= 30 THEN 'ok' ELSE 'warn' END),
            jsonb_build_object('label', 'Unit Aktif Melapor', 'value', format('%s / 38', v_units_reporting), 'sub', format('Periode %s', v_year), 'tone', 'ok')
        );
        v_priorities := jsonb_build_array(
            jsonb_build_object('domain', 'SPM', 'title', 'Evaluasi Standar Pelayanan Minimal Bulanan', 'unit', '38 Unit', 'metric', format('%s indikator SPM', v_spm_total), 'slug', 'spm', 'tone', 'default'),
            jsonb_build_object('domain', 'SDM', 'title', 'Pemutakhiran Direktori SDM & Penugasan PIC Unit', 'unit', 'Kepegawaian & PMKP', 'metric', format('%s SDM aktif', v_staff_count), 'slug', 'staff', 'tone', 'default')
        );
    ELSIF v_domain = 'diklat' THEN
        SELECT count(*) FILTER (WHERE event_type = 'in_house_training'),
               count(*) FILTER (WHERE event_type = 'pelatihan_lainnya')
          INTO v_iht_count, v_ext_count
          FROM aureka_system.education_events;
        SELECT count(*) INTO v_student_count
          FROM aureka_quality.quality_records q
         WHERE q.profile_year = v_year AND q.room_id = 30 AND q.archived_at IS NULL
           AND NULLIF(btrim(coalesce(q.core_data->'form_fields'->>'Nama Mahasiswa', '')), '') IS NOT NULL;
        v_student_count := v_student_count + (SELECT count(*) FROM aureka_system.education_participants WHERE participant_type = 'student');
        SELECT count(*) INTO v_cert_count FROM aureka_system.education_certificates WHERE revoked_at IS NULL;
        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'In-House Training (IHT)', 'value', v_iht_count::text, 'sub', 'Kegiatan pengembangan profesi internal', 'tone', 'default'),
            jsonb_build_object('label', 'Pelatihan Eksternal', 'value', v_ext_count::text, 'sub', 'Workshop, seminar & penelitian', 'tone', 'default'),
            jsonb_build_object('label', 'Peserta Didik Aktif', 'value', v_student_count::text, 'sub', 'Gabungan Timkordik R30 & register', 'tone', 'ok'),
            jsonb_build_object('label', 'Sertifikat Terbit', 'value', v_cert_count::text, 'sub', 'Register sertifikat terverifikasi', 'tone', 'default')
        );
        v_priorities := jsonb_build_array(
            jsonb_build_object('domain', 'Peserta Didik', 'title', 'Sinkronisasi Data Mahasiswa Praktik R30 Timkordik', 'unit', 'Timkordik (R30)', 'metric', format('%s peserta didik', v_student_count), 'slug', 'training-orientation', 'tone', 'ok'),
            jsonb_build_object('domain', 'Pengembangan Profesi', 'title', 'Kelola IHT & Pertemuan Ilmiah Komite Medik (R15)', 'unit', 'Diklat & Komite Medik', 'metric', format('%s kegiatan', v_iht_count + v_ext_count), 'slug', 'training-iht', 'tone', 'default')
        );
    ELSIF v_domain = 'gov' THEN
        SELECT count(*) INTO v_sk_count FROM aureka_system.controlled_documents WHERE document_type = 'SK';
        SELECT count(*), count(*) FILTER (WHERE status IN ('draft', 'pending_review'))
          INTO v_spo_count, v_spo_review
          FROM aureka_quality.standard_operating_procedures;
        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'Surat Keputusan (SK)', 'value', v_sk_count::text, 'sub', 'Dokumen SK Direktur terkendali', 'tone', 'default'),
            jsonb_build_object('label', 'Dokumen SPO Terkendali', 'value', v_spo_count::text, 'sub', format('%s perlu tinjau ulang', v_spo_review), 'tone', CASE WHEN v_spo_review > 0 THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('label', 'Profil Indikator Mutu', 'value', (v_inm_total + v_imprs_total + v_impu_total)::text, 'sub', format('Katalog aktif periode %s', v_year), 'tone', 'ok'),
            jsonb_build_object('label', 'Profil Risiko RS', 'value', v_risk_total::text, 'sub', format('%s risiko tinggi/ekstrem', v_risk_high), 'tone', CASE WHEN v_risk_high > 0 THEN 'warn' ELSE 'default' END)
        );
        v_priorities := jsonb_build_array(
            jsonb_build_object('domain', 'Regulasi SK', 'title', 'Direktori Surat Keputusan Direktur RSUD SSMA', 'unit', 'Tata Kelola', 'metric', format('%s SK tercatat', v_sk_count), 'slug', 'regulasi-sk', 'tone', 'default'),
            jsonb_build_object('domain', 'Dokumen SPO', 'title', 'Pengendalian & Revisi Standar Prosedur Operasional', 'unit', 'Semua Unit', 'metric', format('%s SPO aktif', v_spo_count), 'slug', 'regulasi-spo', 'tone', 'default'),
            jsonb_build_object('domain', 'Profil', 'title', 'Katalog Definisi Operasional Indikator Mutu & Profil RS', 'unit', 'RSUD SSMA', 'metric', format('%s profil', v_inm_total + v_imprs_total + v_impu_total), 'slug', 'regulasi-profil', 'tone', 'ok')
        );
    ELSE
        -- exec-board (Direksi & Dewas)
        SELECT count(*) INTO v_rec_active FROM aureka_governance.recommendations WHERE status = 'aktif';
        SELECT count(*) INTO v_eval_count FROM aureka_governance.action_evaluations;
        SELECT count(*) INTO v_mit_pending FROM aureka_risk.mitigation_plans WHERE status IN ('pending_kabid', 'pending_director', 'pending_board');
        v_kpis := jsonb_build_array(
            jsonb_build_object('label', 'Disposisi Aktif', 'value', v_rec_active::text, 'sub', 'Rekomendasi Direktur & Dewas', 'tone', 'default'),
            jsonb_build_object('label', 'RTL Berjalan', 'value', v_rtl_active::text, 'sub', format('%s melewati tenggat', v_rtl_overdue), 'tone', CASE WHEN v_rtl_overdue > 0 THEN 'warn' ELSE 'ok' END),
            jsonb_build_object('label', 'Evaluasi RTL Tercatat', 'value', v_eval_count::text, 'sub', 'Verifikasi efektivitas tindak lanjut', 'tone', 'ok'),
            jsonb_build_object('label', 'Mitigasi Menunggu Persetujuan', 'value', v_mit_pending::text, 'sub', 'Alur Kabid → Direktur → Dewas', 'tone', CASE WHEN v_mit_pending > 0 THEN 'warn' ELSE 'ok' END)
        );
        SELECT coalesce(jsonb_agg(item), '[]'::jsonb) INTO v_priorities FROM (
            SELECT jsonb_build_object(
                'domain', 'Disposisi',
                'title', coalesce(code || ' · ', '') || title,
                'unit', issued_by_level,
                'metric', format('Prioritas %s · %s', priority, status),
                'slug', 'executive-disposisi',
                'tone', CASE WHEN priority = 'tinggi' THEN 'warn' ELSE 'default' END
            ) AS item
              FROM aureka_governance.recommendations
             ORDER BY created_at DESC
             LIMIT 6
        ) t;
    END IF;

    v_meta := jsonb_build_object(
        'domain', v_domain,
        'profile_year', v_year,
        'room_id', v_room,
        'units_reporting', v_units_reporting,
        'total_records', v_total_records
    );

    RETURN jsonb_build_object(
        'status', 200,
        'meta', v_meta,
        'kpis', v_kpis,
        'priorities', v_priorities
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_dashboard_monitoring(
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
    v_tab text := coalesce(NULLIF(btrim(p_payload->>'tab'), ''), 'capaian-rs');
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room bigint;
    v_data jsonb := '{}'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_req_room IS NOT NULL AND v_req_room NOT BETWEEN 1 AND 38 THEN RETURN '{"status":400}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    IF v_tab = 'capaian-rs' THEN
        WITH resp_monthly AS (
            SELECT
                aureka_quality.fn_indicator_bucket(p.indicator_type, p.category) AS bucket,
                EXTRACT(MONTH FROM coalesce(q.record_date, q.period_start, q.created_at::date))::integer AS m,
                count(r.id) FILTER (WHERE r.response_code = 1) AS c1,
                count(r.id) FILTER (WHERE r.response_code = 3) AS c3,
                count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
              FROM aureka_quality.indicator_profiles p
              JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
              JOIN aureka_quality.quality_records q ON q.id = r.record_id AND q.archived_at IS NULL
             WHERE p.profile_year = v_year AND p.is_active
               AND (v_room IS NULL OR p.room_id = v_room)
             GROUP BY 1, 2
        ),
        ind_summary AS (
            SELECT
                p.code,
                p.title,
                coalesce(rm.name, p.unit_name) AS room_name,
                aureka_quality.fn_indicator_bucket(p.indicator_type, p.category) AS bucket,
                coalesce(p.target_text, '') AS target_text,
                p.target_operator,
                p.target_value,
                (p.target_operator IN ('<=', '<') OR (p.target_operator = '=' AND coalesce(p.target_value, 100) <= 5)) AS lower_better,
                count(r.id) FILTER (WHERE r.response_code = 1) AS c1,
                count(r.id) FILTER (WHERE r.response_code = 3) AS c3,
                count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
              FROM aureka_quality.indicator_profiles p
              LEFT JOIN public.master_rooms rm ON rm.id = p.room_id
              LEFT JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
              LEFT JOIN aureka_quality.quality_records q ON q.id = r.record_id AND q.archived_at IS NULL
             WHERE p.profile_year = v_year AND p.is_active
               AND (v_room IS NULL OR p.room_id = v_room)
             GROUP BY p.id, rm.name
        ),
        ind_eval AS (
            SELECT
                *,
                CASE WHEN lower_better THEN c3 ELSE c1 END AS num,
                CASE WHEN den > 0 THEN round(((CASE WHEN lower_better THEN c3 ELSE c1 END)::numeric / den::numeric) * 100, 1) ELSE NULL END AS rate
              FROM ind_summary
        )
        SELECT jsonb_build_object(
            'monthly', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'bucket', bucket, 'month', m, 'c1', c1, 'c3', c3, 'den', den,
                    'rate', CASE WHEN den > 0 THEN round((c1::numeric / den::numeric) * 100, 1) ELSE NULL END
                ) ORDER BY bucket, m) FROM resp_monthly
            ), '[]'::jsonb),
            'bucket_summary', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'bucket', bs.bucket,
                    'total', bs.total,
                    'with_data', bs.with_data,
                    'met', bs.met,
                    'avg_rate', bs.avg_rate
                ) ORDER BY bs.bucket)
                  FROM (
                      SELECT
                          bucket,
                          count(*) AS total,
                          count(*) FILTER (WHERE den > 0) AS with_data,
                          count(*) FILTER (WHERE den > 0 AND ((lower_better AND rate <= coalesce(target_value,0)+0.001) OR (NOT lower_better AND rate + 0.001 >= coalesce(target_value,100)))) AS met,
                          round(avg(rate) FILTER (WHERE rate IS NOT NULL AND NOT lower_better), 1) AS avg_rate
                        FROM ind_eval
                       GROUP BY bucket
                  ) bs
            ), '[]'::jsonb),
            'below_target', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'code', code, 'title', title, 'room_name', room_name, 'bucket', bucket,
                    'target_text', target_text, 'num', num, 'den', den, 'rate', rate
                ) ORDER BY rate ASC NULLS LAST, den DESC)
                  FROM (
                      SELECT * FROM ind_eval
                       WHERE den > 0
                         AND ((lower_better AND rate > coalesce(target_value,0) + 0.001)
                           OR (NOT lower_better AND rate + 0.001 < coalesce(target_value,100)))
                       ORDER BY den DESC
                       LIMIT 20
                  ) sub
            ), '[]'::jsonb)
        ) INTO v_data;

    ELSIF v_tab = 'laporan-presentasi' THEN
        WITH q_monthly AS (
            SELECT
                EXTRACT(QUARTER FROM coalesce(q.record_date, q.period_start, q.created_at::date))::integer AS quarter,
                count(*) AS records,
                count(DISTINCT q.room_id) AS active_units
              FROM aureka_quality.quality_records q
             WHERE q.profile_year = v_year AND q.archived_at IS NULL
               AND (v_room IS NULL OR q.room_id = v_room)
             GROUP BY 1
        )
        SELECT jsonb_build_object(
            'quarters', coalesce((
                SELECT jsonb_agg(jsonb_build_object('quarter', 'TW ' || quarter::text, 'records', records, 'active_units', active_units) ORDER BY quarter)
                  FROM q_monthly
            ), '[]'::jsonb),
            'domain_recap', jsonb_build_array(
                jsonb_build_object('pillar', 'Indikator Mutu (PMKP)', 'total', (SELECT count(*) FROM aureka_quality.indicator_profiles WHERE profile_year = v_year AND is_active), 'observations', (SELECT count(*) FROM aureka_quality.quality_records WHERE profile_year = v_year AND archived_at IS NULL), 'status', 'Live Neon'),
                jsonb_build_object('pillar', 'Keselamatan Pasien (IKP)', 'total', (SELECT count(*) FROM aureka_patient_safety.incidents), 'observations', (SELECT count(*) FROM aureka_patient_safety.investigations), 'status', 'Live Neon'),
                jsonb_build_object('pillar', 'Manajemen Risiko', 'total', (SELECT count(*) FROM aureka_risk.risk_register), 'observations', (SELECT count(*) FROM aureka_risk.mitigation_plans), 'status', 'Live Neon'),
                jsonb_build_object('pillar', 'Standar Pelayanan Minimal (SPM)', 'total', (SELECT count(*) FROM aureka_quality.spm_indicators WHERE is_active), 'observations', (SELECT count(*) FROM aureka_quality.spm_monthly_measurements WHERE profile_year = v_year), 'status', 'Live Neon')
            ),
            'snapshots', coalesce((
                SELECT jsonb_agg(jsonb_build_object('id', id, 'domain', domain, 'period_label', period_label, 'status', status, 'published_at', published_at) ORDER BY created_at DESC)
                  FROM (SELECT * FROM aureka_system.public_portal_snapshots ORDER BY created_at DESC LIMIT 10) s
            ), '[]'::jsonb)
        ) INTO v_data;

    ELSE
        -- kinerja-unit (all 38 master_rooms)
        WITH unit_recs AS (
            SELECT room_id, count(*) AS total_entries, max(record_date) AS latest_date
              FROM aureka_quality.quality_records
             WHERE profile_year = v_year AND archived_at IS NULL
             GROUP BY room_id
        ),
        unit_inds AS (
            SELECT
                p.room_id,
                count(DISTINCT p.id) AS total_indicators,
                count(DISTINCT p.id) FILTER (WHERE sub.met) AS met_indicators
              FROM aureka_quality.indicator_profiles p
              LEFT JOIN LATERAL (
                  SELECT
                      CASE
                          WHEN count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) = 0 THEN false
                          WHEN (p.target_operator IN ('<=','<') OR (p.target_operator='=' AND coalesce(p.target_value,100)<=5))
                              THEN ((count(r.id) FILTER (WHERE r.response_code=3))::numeric / NULLIF(count(r.id) FILTER (WHERE r.response_code IN (1,2,3)),0)) * 100 <= coalesce(p.target_value, 0) + 0.001
                          ELSE ((count(r.id) FILTER (WHERE r.response_code=1))::numeric / NULLIF(count(r.id) FILTER (WHERE r.response_code IN (1,2,3)),0)) * 100 + 0.001 >= coalesce(p.target_value, 100)
                      END AS met
                    FROM aureka_quality.quality_record_responses r
                   WHERE r.indicator_id = p.id
              ) sub ON true
             WHERE p.profile_year = v_year AND p.is_active
             GROUP BY p.room_id
        ),
        unit_pics AS (
            SELECT a.room_id, string_agg(DISTINCT coalesce(u.full_name, u.email), ', ') AS pic_names
              FROM aureka_system.user_room_assignments a
              JOIN aureka_system.user_profiles u ON u.user_id = a.user_id
             WHERE a.is_active
             GROUP BY a.room_id
        ),
        unit_vals AS (
            SELECT room_id,
                   bool_or(validated_on_time) AS any_on_time,
                   count(*) AS val_count
              FROM aureka_quality.monthly_report_validations
             WHERE report_year = v_year
             GROUP BY room_id
        )
        SELECT jsonb_build_object(
            'units', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'room_id', m.id,
                    'code', m.code,
                    'name', m.name,
                    'pic', coalesce(up.pic_names, '—'),
                    'total_entries', coalesce(ur.total_entries, 0),
                    'latest_date', ur.latest_date,
                    'total_indicators', coalesce(ui.total_indicators, 0),
                    'met_indicators', coalesce(ui.met_indicators, 0),
                    'validation_status', CASE
                        WHEN coalesce(uv.val_count, 0) > 0 AND uv.any_on_time THEN 'Tepat Waktu'
                        WHEN coalesce(uv.val_count, 0) > 0 THEN 'Terlambat'
                        WHEN coalesce(ur.total_entries, 0) > 0 THEN 'Data Aktif'
                        ELSE 'Belum Lapor'
                    END
                ) ORDER BY m.sort_order, m.id)
                  FROM public.master_rooms m
                  LEFT JOIN unit_recs ur ON ur.room_id = m.id
                  LEFT JOIN unit_inds ui ON ui.room_id = m.id
                  LEFT JOIN unit_pics up ON up.room_id = m.id
                  LEFT JOIN unit_vals uv ON uv.room_id = m.id
                 WHERE m.is_active AND (v_room IS NULL OR m.id = v_room)
            ), '[]'::jsonb)
        ) INTO v_data;
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'tab', v_tab,
        'profile_year', v_year,
        'room_id', v_room,
        'data', v_data
    );
END
$fn$;

-- ============================================================================
-- 4. INDIKATOR MUTU — LIVE CAPAIAN INDIKATOR (INM | IMPRS | IMPU)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_quality_achievements(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_month integer := CASE WHEN (p_payload->>'month') ~ '^[0-9]+$' THEN (p_payload->>'month')::integer ELSE NULL END;
    v_subtab text := lower(coalesce(NULLIF(btrim(p_payload->>'subtab'), ''), 'inm'));
    v_room bigint;
    v_target_bucket text;
    v_rows jsonb;
    v_summary jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_req_room IS NOT NULL AND v_req_room NOT BETWEEN 1 AND 38 THEN RETURN '{"status":400}'::jsonb; END IF;
    IF v_month IS NOT NULL AND v_month NOT BETWEEN 1 AND 12 THEN RETURN '{"status":400}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    v_target_bucket := CASE v_subtab
        WHEN 'inm' THEN 'INM'
        WHEN 'imprs' THEN 'IMP-RS'
        WHEN 'imp-rs' THEN 'IMP-RS'
        WHEN 'impu' THEN 'IMP-Unit'
        WHEN 'imp-unit' THEN 'IMP-Unit'
        ELSE NULL
    END;

    WITH profs AS (
        SELECT
            p.id,
            p.code,
            p.title,
            p.room_id,
            coalesce(m.name, p.unit_name) AS room_name,
            aureka_quality.fn_indicator_bucket(p.indicator_type, p.category) AS bucket,
            aureka_quality.fn_indicator_domain(p.indicator_type, p.category, p.title) AS domain,
            coalesce(p.indicator_type, '') AS indicator_type,
            coalesce(p.target_text, '') AS target_text,
            p.target_operator,
            p.target_value,
            (p.target_operator IN ('<=', '<') OR (p.target_operator = '=' AND coalesce(p.target_value, 100) <= 5)) AS lower_better
          FROM aureka_quality.indicator_profiles p
          LEFT JOIN public.master_rooms m ON m.id = p.room_id
         WHERE p.profile_year = v_year
           AND p.is_active
           AND (v_room IS NULL OR p.room_id = v_room)
           AND (v_target_bucket IS NULL OR aureka_quality.fn_indicator_bucket(p.indicator_type, p.category) = v_target_bucket)
    ),
    agg AS (
        SELECT
            pr.id,
            count(r.id) FILTER (WHERE r.response_code = 1) AS c1,
            count(r.id) FILTER (WHERE r.response_code = 2) AS c2,
            count(r.id) FILTER (WHERE r.response_code = 3) AS c3,
            count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
          FROM profs pr
          LEFT JOIN aureka_quality.quality_record_responses r ON r.indicator_id = pr.id
          LEFT JOIN aureka_quality.quality_records q ON q.id = r.record_id
         WHERE q.id IS NULL
            OR (q.archived_at IS NULL AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(q.record_date, q.period_start, q.created_at::date))::integer = v_month))
         GROUP BY pr.id
    ),
    scored AS (
        SELECT
            pr.*,
            coalesce(a.c1, 0) AS c1,
            coalesce(a.c2, 0) AS c2,
            coalesce(a.c3, 0) AS c3,
            coalesce(a.den, 0) AS den,
            CASE WHEN pr.lower_better THEN coalesce(a.c3, 0) ELSE coalesce(a.c1, 0) END AS num,
            CASE WHEN coalesce(a.den, 0) > 0
                 THEN round(((CASE WHEN pr.lower_better THEN coalesce(a.c3, 0) ELSE coalesce(a.c1, 0) END)::numeric / a.den::numeric) * 100, 1)
                 ELSE NULL END AS rate
          FROM profs pr
          LEFT JOIN agg a ON a.id = pr.id
    ),
    final_rows AS (
        SELECT
            *,
            CASE
                WHEN den = 0 THEN 'empty'
                WHEN lower_better AND rate <= coalesce(target_value, 0) + 0.001 THEN 'ok'
                WHEN NOT lower_better AND rate + 0.001 >= coalesce(target_value, 100) THEN 'ok'
                WHEN lower_better AND rate <= coalesce(target_value, 0) + 5.0 THEN 'warn'
                WHEN NOT lower_better AND rate + 10.0 >= coalesce(target_value, 100) THEN 'warn'
                ELSE 'bad'
            END AS status_kind,
            CASE
                WHEN den = 0 THEN 'Belum Ada Data'
                WHEN (lower_better AND rate <= coalesce(target_value, 0) + 0.001)
                  OR (NOT lower_better AND rate + 0.001 >= coalesce(target_value, 100)) THEN 'Tercapai'
                ELSE 'Perlu Perhatian'
            END AS status_label
          FROM scored
    )
    SELECT
        jsonb_build_object(
            'total', count(*),
            'met', count(*) FILTER (WHERE status_kind = 'ok'),
            'attention', count(*) FILTER (WHERE status_kind IN ('warn', 'bad')),
            'empty', count(*) FILTER (WHERE status_kind = 'empty'),
            'avg_rate', round(avg(rate) FILTER (WHERE rate IS NOT NULL AND NOT lower_better), 1)
        ),
        coalesce(jsonb_agg(jsonb_build_object(
            'id', id,
            'code', code,
            'title', title,
            'room_id', room_id,
            'room_name', room_name,
            'bucket', bucket,
            'domain', domain,
            'indicator_type', indicator_type,
            'target_text', target_text,
            'num', num,
            'den', den,
            'rate', rate,
            'status_kind', status_kind,
            'status_label', status_label
        ) ORDER BY room_id, code), '[]'::jsonb)
      INTO v_summary, v_rows
      FROM final_rows;

    RETURN jsonb_build_object(
        'status', 200,
        'subtab', v_subtab,
        'bucket', coalesce(v_target_bucket, 'ALL'),
        'profile_year', v_year,
        'room_id', v_room,
        'month', v_month,
        'summary', v_summary,
        'rows', v_rows
    );
END
$fn$;

-- ============================================================================
-- 5. NARA AI — GROUNDED LIVE CHAT + PERSISTENT SESSIONS/MESSAGES
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_nara_chat(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_action text := lower(coalesce(NULLIF(btrim(p_payload->>'action'), ''), 'ask'));
    v_question text := btrim(coalesce(p_payload->>'question', ''));
    v_session_id text := lower(regexp_replace(coalesce(p_payload->>'session_id', ''), '[^a-z0-9]', '', 'g'));
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_turn_id uuid := gen_random_uuid();
    v_reply text;
    v_sessions jsonb;
    v_messages jsonb;
    v_quota integer := 0;
    v_rec_cnt bigint := 0;
    v_ikp_cnt bigint := 0;
    v_risk_cnt bigint := 0;
    v_spm_cnt bigint := 0;
    v_kb_hits text := '';
    v_lower text;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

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
            'daily_calls', coalesce(v_quota, 0)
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

    -- Gather live hospital aggregate context (zero patient PII)
    SELECT count(*) INTO v_rec_cnt FROM aureka_quality.quality_records WHERE profile_year = v_year AND archived_at IS NULL;
    SELECT count(*) INTO v_ikp_cnt FROM aureka_patient_safety.incidents;
    SELECT count(*) INTO v_risk_cnt FROM aureka_risk.risk_register;
    SELECT count(*) INTO v_spm_cnt FROM aureka_quality.spm_indicators WHERE is_active;

    SELECT coalesce(string_agg('- **' || title || '**: ' || left(content, 240), E'\n'), '')
      INTO v_kb_hits
      FROM (
          SELECT title, content
            FROM aureka_system.knowledge_chunks
           WHERE content ILIKE '%' || left(regexp_replace(v_question, '[^a-zA-Z0-9 ]', '', 'g'), 30) || '%'
           LIMIT 3
      ) k;

    v_reply := format(
        E'### Analisis NARA AI · RSUD SSMA (Periode %s)\n\nBerdasarkan data agregat langsung AUREKA Neon saat ini:\n\n| Domain | Ringkasan Data Aktif |\n| --- | --- |\n| Logbook Indikator Mutu | %s entri tercatat pada 38 unit |\n| Insiden Keselamatan Pasien (IKP) | %s laporan terdaftar |\n| Manajemen Risiko | %s risiko dalam Risk Register |\n| Indikator SPM | %s indikator SPM aktif |\n\n',
        v_year, v_rec_cnt, v_ikp_cnt, v_risk_cnt, v_spm_cnt
    );

    IF v_lower ~ '(inm|imprs|impu|mutu|indikator|capaian|kepatuhan)' THEN
        v_reply := v_reply || E'**Rekomendasi Mutu (PMKP):**\n1. Evaluasi indikator dengan capaian di bawah target pada menu *Indikator Mutu → Capaian Indikator (INM / IMPRS / IMPU)*.\n2. Lakukan siklus **PDSA** pada unit dengan tren kepatuhan menurun dan catat tindak lanjutnya di menu *Tindak Lanjut (RTL)*.\n3. Validasi kelengkapan entri logbook sebelum tanggal 10 setiap bulan pada *Monitoring → Kinerja Unit*.';
    ELSIF v_lower ~ '(ikp|insiden|rca|keselamatan|skp|jatuh|sentinel)' THEN
        v_reply := v_reply || E'**Rekomendasi Keselamatan Pasien (IKP/RCA):**\n1. Prioritaskan investigasi RCA untuk insiden grading Kuning dan Merah di menu *Keselamatan Pasien → Investigasi (RCA)*.\n2. Pantau sinyal kepatuhan 6 Sasaran Keselamatan Pasien (SKP) dari logbook indikator secara berkala.\n3. Pastikan pelaporan bersifat non-punitif dan ditautkan ke mitigasi risiko serta FMEA reaktif.';
    ELSIF v_lower ~ '(risiko|risk|fmea|mitigasi|rtp)' THEN
        v_reply := v_reply || E'**Rekomendasi Manajemen Risiko:**\n1. Tinjau risiko skor Tinggi (15–19) dan Sangat Tinggi (20–25) pada matriks 5×5 di *Manajemen Risiko → Risk Register*.\n2. Tautkan indikator mutu merah dan temuan SPI melalui tab *Konektor Risiko*.\n3. Susun Rencana Tindak Pengendalian (RTP) untuk persetujuan berjenjang Kabid → Direktur → Dewas.';
    ELSIF v_lower ~ '(cp|pathway|ppk|audit|mortalitas|oppe|fppe|klinis|dpjp)' THEN
        v_reply := v_reply || E'**Rekomendasi Kinerja Klinis:**\n1. Telaah kasus *Audit Medis* (55 indikator prioritas) dan *Audit Mortalitas* otomatis pada menu *Kinerja Klinis → Audit Medis*.\n2. Evaluasi kepatuhan Clinical Pathway menggunakan parser SOAP terintegrasi lalu simpan ke Neon.\n3. Sinkronkan observasi DPJP/PPA dari logbook ke evaluasi triwulanan *OPPE/FPPE*.';
    ELSE
        v_reply := v_reply || E'**Langkah Lanjut yang Disarankan:**\n- Tanyakan topik spesifik seperti *capaian INM*, *analisis IKP/RCA*, *prioritas risiko*, *audit medis/mortalitas*, *SPM*, atau *siklus PDSA* untuk rekomendasi operasional terarah.';
    END IF;

    IF v_kb_hits <> '' THEN
        v_reply := v_reply || E'\n\n**Referensi Pustaka Internal:**\n' || v_kb_hits;
    END IF;

    INSERT INTO public.nara_messages (user_id, session_id, turn_id, role, content, api_engine_used)
    VALUES (ctx.actor_id, v_session_id, v_turn_id, 'assistant', v_reply, 'aureka-neon-grounded');

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', m.id, 'role', m.role, 'content', m.content, 'engine', m.api_engine_used
    ) ORDER BY m.id ASC), '[]'::jsonb)
      INTO v_messages
      FROM public.nara_messages m
     WHERE m.user_id = ctx.actor_id AND m.session_id = v_session_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id, 'title', s.title, 'period_scope', s.period_scope, 'updated_at', s.updated_at
    ) ORDER BY s.updated_at DESC), '[]'::jsonb)
      INTO v_sessions
      FROM (SELECT * FROM public.nara_sessions WHERE user_id = ctx.actor_id AND deleting_at IS NULL ORDER BY updated_at DESC LIMIT 30) s;

    RETURN jsonb_build_object(
        'status', 200,
        'session_id', v_session_id,
        'reply', v_reply,
        'engine', 'aureka-neon-grounded',
        'daily_calls', v_quota,
        'sessions', v_sessions,
        'messages', v_messages
    );
END
$fn$;

-- ============================================================================
-- 6. KINERJA KLINIS — CLINICAL PATHWAY, PPK, AUDIT MEDIS/KLINIS/MORTALITAS, OPPE, FPPE
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_pathways_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room bigint;
    v_rows jsonb;
    v_summary jsonb;
    v_candidates jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', a.id,
        'room_id', a.room_id,
        'unit_name', coalesce(NULLIF(a.unit_name, ''), m.name, 'Unit ' || a.room_id::text),
        'template_code', a.template_code,
        'template_name', a.template_name,
        'patient_name', a.patient_name,
        'medical_record_no', a.medical_record_no,
        'dpjp', a.dpjp,
        'admission_date', a.admission_date,
        'discharge_date', a.discharge_date,
        'compliance_pct', CASE WHEN (a.calculation_json->>'compliance_pct') ~ '^[0-9]+(\.[0-9]+)?$' THEN (a.calculation_json->>'compliance_pct')::numeric ELSE NULL END,
        'status', a.status,
        'created_at', a.created_at
    ) ORDER BY a.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM (
          SELECT * FROM aureka_quality.clinical_pathway_audits
           WHERE (v_room IS NULL OR room_id = v_room)
           ORDER BY created_at DESC LIMIT 100
      ) a
      LEFT JOIN public.master_rooms m ON m.id = a.room_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'template_code', template_code,
        'template_name', template_name,
        'count', cnt,
        'avg_compliance', avg_c
    ) ORDER BY cnt DESC), '[]'::jsonb)
      INTO v_summary
      FROM (
          SELECT template_code, max(template_name) AS template_name, count(*) AS cnt,
                 round(avg(CASE WHEN (calculation_json->>'compliance_pct') ~ '^[0-9]+(\.[0-9]+)?$' THEN (calculation_json->>'compliance_pct')::numeric ELSE NULL END), 1) AS avg_c
            FROM aureka_quality.clinical_pathway_audits
           WHERE (v_room IS NULL OR room_id = v_room)
           GROUP BY template_code
      ) s;

    -- Candidate episodes from inpatient logbook for patient picker
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'record_id', q.id,
        'room_id', q.room_id,
        'room_name', coalesce(m.name, 'Unit ' || q.room_id::text),
        'record_date', q.record_date,
        'mrn', coalesce(aureka_quality.fn_norm_rm(q.core_data, q.subject_json), ''),
        'patient_name', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''), 'Pasien'),
        'diagnosis', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa Tegak'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa'), ''), ''),
        'dpjp', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'DPJP'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Dokter'), ''), ''),
        'los', aureka_quality.fn_norm_los(q.core_data)
    ) ORDER BY q.record_date DESC NULLS LAST), '[]'::jsonb)
      INTO v_candidates
      FROM (
          SELECT * FROM aureka_quality.quality_records
           WHERE profile_year = v_year AND archived_at IS NULL
             AND room_id IN (14, 18, 19, 20, 22, 23, 24, 25, 26, 27, 37)
             AND (v_room IS NULL OR room_id = v_room)
             AND NULLIF(btrim(coalesce(core_data->'form_fields'->>'Nama Pasien', '')), '') IS NOT NULL
           ORDER BY record_date DESC NULLS LAST, created_at DESC
           LIMIT 60
      ) q
      LEFT JOIN public.master_rooms m ON m.id = q.room_id;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows, 'summary', v_summary, 'candidates', v_candidates);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_pathways_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_room bigint;
    v_unit_name text;
    v_tcode text := coalesce(NULLIF(btrim(p_payload->>'template_code'), ''), 'CP-UMUM');
    v_tname text := coalesce(NULLIF(btrim(p_payload->>'template_name'), ''), 'Clinical Pathway RSUD SSMA');
    v_patient text := btrim(coalesce(p_payload->>'patient_name', ''));
    v_mrn text := btrim(coalesce(p_payload->>'medical_record_no', ''));
    v_dpjp text := btrim(coalesce(p_payload->>'dpjp', ''));
    v_status text := CASE WHEN (p_payload->>'status') IN ('draft','submitted','validated','archived') THEN p_payload->>'status' ELSE 'submitted' END;
    v_src_id uuid := CASE WHEN (p_payload->>'source_quality_record_id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'source_quality_record_id')::uuid ELSE NULL END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_patient = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama pasien wajib diisi.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 25)
    );
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    SELECT coalesce(name, 'Unit ' || v_room::text) INTO v_unit_name FROM public.master_rooms WHERE id = v_room;

    INSERT INTO aureka_quality.clinical_pathway_audits (
        room_id, template_code, template_name, template_version, template_snapshot,
        patient_name, medical_record_no, unit_name, dpjp,
        admission_date, discharge_date, clinical_data, answers_json, calculation_json,
        status, created_by, updated_by, source_quality_record_id
    ) VALUES (
        v_room, v_tcode, v_tname, 1,
        coalesce(p_payload->'template_snapshot', jsonb_build_object('code', v_tcode, 'name', v_tname)),
        v_patient, v_mrn, v_unit_name, v_dpjp,
        CASE WHEN (p_payload->>'admission_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'admission_date')::date ELSE CURRENT_DATE END,
        CASE WHEN (p_payload->>'discharge_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'discharge_date')::date ELSE NULL END,
        coalesce(p_payload->'clinical_data', '{}'::jsonb),
        coalesce(p_payload->'answers_json', '{}'::jsonb),
        coalesce(p_payload->'calculation_json', jsonb_build_object('compliance_pct', CASE WHEN (p_payload->>'compliance_pct') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'compliance_pct')::numeric ELSE 0 END)),
        v_status, ctx.actor_id, ctx.actor_id, v_src_id
    )
    RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Evaluasi Clinical Pathway berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_ppk_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    WITH icd_counts AS (
        SELECT upper(btrim(coalesce(
            NULLIF(btrim(core_data->'form_fields'->>'Kode ICD-10'), ''),
            NULLIF(btrim(core_data->'form_fields'->>'ICD-10'), ''),
            NULLIF(btrim(core_data->>'icd10'), '')
        ))) AS icd10,
        count(*) AS cnt
          FROM aureka_quality.quality_records
         WHERE profile_year = v_year AND archived_at IS NULL
         GROUP BY 1
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', d.id,
        'code', d.code,
        'title', d.title,
        'specialty', coalesce(d.specialty, 'Umum'),
        'icd10_codes', coalesce(d.icd10_codes, ARRAY[]::text[]),
        'version', d.version,
        'effective_date', d.effective_date,
        'status', d.status,
        'summary', coalesce(d.summary, ''),
        'related_cases', coalesce((
            SELECT sum(ic.cnt) FROM icd_counts ic
             WHERE ic.icd10 IS NOT NULL AND ic.icd10 <> ''
               AND EXISTS (SELECT 1 FROM unnest(coalesce(d.icd10_codes, ARRAY[]::text[])) c WHERE ic.icd10 LIKE upper(btrim(c)) || '%')
        ), 0)
    ) ORDER BY d.updated_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.ppk_documents d;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_ppk_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_code text := coalesce(NULLIF(btrim(p_payload->>'code'), ''), 'PPK-' || to_char(now(), 'YYYY') || '-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,6)));
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_icd text[];
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_title = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul PPK wajib diisi.'); END IF;

    IF jsonb_typeof(p_payload->'icd10_codes') = 'array' THEN
        SELECT array_agg(upper(btrim(v))) INTO v_icd FROM jsonb_array_elements_text(p_payload->'icd10_codes') v WHERE btrim(v) <> '';
    ELSIF NULLIF(btrim(coalesce(p_payload->>'icd10_codes', '')), '') IS NOT NULL THEN
        SELECT array_agg(upper(btrim(v))) INTO v_icd FROM unnest(string_to_array(p_payload->>'icd10_codes', ',')) v WHERE btrim(v) <> '';
    END IF;

    INSERT INTO aureka_quality.ppk_documents (code, title, specialty, icd10_codes, version, effective_date, status, summary, created_by)
    VALUES (
        v_code,
        v_title,
        NULLIF(btrim(coalesce(p_payload->>'specialty', '')), ''),
        coalesce(v_icd, ARRAY[]::text[]),
        coalesce(NULLIF(btrim(p_payload->>'version'), ''), '1.0'),
        CASE WHEN (p_payload->>'effective_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'effective_date')::date ELSE CURRENT_DATE END,
        coalesce(NULLIF(btrim(p_payload->>'status'), ''), 'ACTIVE'),
        NULLIF(btrim(coalesce(p_payload->>'summary', '')), ''),
        ctx.actor_id
    )
    RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'code', v_code, 'message', 'Panduan Praktik Klinis berhasil disimpan.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_audits_list(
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
    v_type text := lower(coalesce(NULLIF(btrim(p_payload->>'type'), ''), 'medical'));
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_search text := btrim(coalesce(p_payload->>'search', ''));
    v_limit integer := CASE WHEN (p_payload->>'limit') ~ '^[0-9]+$' THEN LEAST(GREATEST((p_payload->>'limit')::integer, 1), 150) ELSE 60 END;
    v_room bigint;
    v_rows jsonb := '[]'::jsonb;
    v_summary jsonb := '{}'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    IF v_type = 'medical' THEN
        WITH am_cases AS (
            SELECT
                q.id AS quality_record_id,
                q.room_id,
                coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
                coalesce(q.record_date, q.period_start, q.created_at::date) AS record_date,
                coalesce(aureka_quality.fn_norm_rm(q.core_data, q.subject_json), '—') AS mrn,
                coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''), 'Pasien') AS patient_name,
                coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'DPJP'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Dokter'), ''), '—') AS dpjp,
                min(regexp_replace(p.indicator_type, '^\(?IMP-Unit\)?\s*Audit Medis\s*', '', 'i')) AS topic,
                count(r.id) FILTER (WHERE r.response_code = 1) AS compliant_cnt,
                count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS total_criteria,
                am.id AS audit_id,
                coalesce(am.status_telaah, 'BELUM_DITELAAH') AS status_telaah,
                coalesce(am.catatan_komite_medik, '') AS catatan_komite_medik,
                coalesce(am.rekomendasi, '') AS rekomendasi,
                coalesce(am.hasil_audit, '') AS hasil_audit
              FROM aureka_quality.quality_records q
              JOIN aureka_quality.quality_record_responses r ON r.record_id = q.id
              JOIN aureka_quality.indicator_profiles p ON p.id = r.indicator_id
              LEFT JOIN public.master_rooms m ON m.id = q.room_id
              LEFT JOIN aureka_quality.audit_medis am ON am.quality_record_id = q.id
             WHERE q.profile_year = v_year
               AND q.archived_at IS NULL
               AND coalesce(p.indicator_type, '') ILIKE '%Audit Medis%'
               AND (v_room IS NULL OR q.room_id = v_room)
             GROUP BY q.id, m.name, am.id
        ),
        filtered AS (
            SELECT * FROM am_cases
             WHERE v_search = ''
                OR mrn ILIKE '%' || v_search || '%'
                OR patient_name ILIKE '%' || v_search || '%'
                OR dpjp ILIKE '%' || v_search || '%'
                OR topic ILIKE '%' || v_search || '%'
                OR room_name ILIKE '%' || v_search || '%'
        )
        SELECT
            jsonb_build_object(
                'total', (SELECT count(*) FROM filtered),
                'reviewed', (SELECT count(*) FROM filtered WHERE status_telaah <> 'BELUM_DITELAAH'),
                'pending', (SELECT count(*) FROM filtered WHERE status_telaah = 'BELUM_DITELAAH')
            ),
            coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'quality_record_id', f.quality_record_id,
                    'audit_id', f.audit_id,
                    'room_id', f.room_id,
                    'room_name', f.room_name,
                    'record_date', f.record_date,
                    'mrn', f.mrn,
                    'patient_name', f.patient_name,
                    'dpjp', f.dpjp,
                    'topic', f.topic,
                    'compliant_cnt', f.compliant_cnt,
                    'total_criteria', f.total_criteria,
                    'compliance_pct', CASE WHEN f.total_criteria > 0 THEN round((f.compliant_cnt::numeric / f.total_criteria::numeric)*100, 1) ELSE NULL END,
                    'status_telaah', f.status_telaah,
                    'catatan_komite_medik', f.catatan_komite_medik,
                    'rekomendasi', f.rekomendasi,
                    'hasil_audit', f.hasil_audit
                ) ORDER BY f.record_date DESC NULLS LAST)
                  FROM (SELECT * FROM filtered ORDER BY record_date DESC NULLS LAST LIMIT v_limit) f
            ), '[]'::jsonb)
          INTO v_summary, v_rows;

    ELSIF v_type = 'death' THEN
        WITH mort AS (
            SELECT
                q.id AS source_record_id,
                q.room_id,
                coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
                coalesce(q.record_date, q.period_start, q.created_at::date) AS record_date,
                coalesce(aureka_quality.fn_norm_rm(q.core_data, q.subject_json), '—') AS mrn,
                coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''), 'Pasien') AS patient_name,
                coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa Tegak'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa'), ''), '—') AS diagnosis,
                coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'DPJP'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Dokter'), ''), '—') AS dpjp,
                aureka_quality.fn_norm_los(q.core_data) AS los,
                cda.id AS audit_id,
                coalesce(cda.status, 'belum_ditelaah') AS audit_status,
                cda.avoidability_score,
                cda.overall_care_score,
                cda.contribution_to_outcome,
                cda.care_issue_identified,
                coalesce(cda.review_json->>'notes', '') AS review_notes
              FROM aureka_quality.quality_records q
              LEFT JOIN public.master_rooms m ON m.id = q.room_id
              LEFT JOIN aureka_quality.clinical_death_audits cda
                ON cda.source_record_id = q.id AND cda.audit_type = 'death'
             WHERE q.profile_year = v_year
               AND q.archived_at IS NULL
               AND (v_room IS NULL OR q.room_id = v_room)
               AND aureka_quality.fn_is_mortality_record(q.room_id, q.core_data, '{}'::jsonb)
        ),
        filtered AS (
            SELECT * FROM mort
             WHERE v_search = ''
                OR mrn ILIKE '%' || v_search || '%'
                OR patient_name ILIKE '%' || v_search || '%'
                OR diagnosis ILIKE '%' || v_search || '%'
                OR dpjp ILIKE '%' || v_search || '%'
                OR room_name ILIKE '%' || v_search || '%'
        )
        SELECT
            jsonb_build_object(
                'total', (SELECT count(*) FROM filtered),
                'audited', (SELECT count(*) FROM filtered WHERE audit_status <> 'belum_ditelaah'),
                'pending', (SELECT count(*) FROM filtered WHERE audit_status = 'belum_ditelaah')
            ),
            coalesce((
                SELECT jsonb_agg(to_jsonb(f.*) ORDER BY f.record_date DESC NULLS LAST)
                  FROM (SELECT * FROM filtered ORDER BY record_date DESC NULLS LAST LIMIT v_limit) f
            ), '[]'::jsonb)
          INTO v_summary, v_rows;
    ELSE
        -- clinical audit register
        SELECT
            jsonb_build_object(
                'total', count(*),
                'validated', count(*) FILTER (WHERE status = 'validated'),
                'draft', count(*) FILTER (WHERE status <> 'validated')
            ),
            coalesce(jsonb_agg(jsonb_build_object(
                'id', a.id,
                'room_id', a.room_id,
                'room_name', coalesce(m.name, 'Unit ' || a.room_id::text),
                'review_period', a.review_period,
                'topic', coalesce(a.episode_snapshot->>'topic', a.source_subject_key),
                'overall_care_score', a.overall_care_score,
                'care_issue_identified', coalesce(a.care_issue_identified, 'uncertain'),
                'status', a.status,
                'notes', coalesce(a.review_json->>'notes', ''),
                'created_at', a.created_at
            ) ORDER BY a.created_at DESC), '[]'::jsonb)
          INTO v_summary, v_rows
          FROM aureka_quality.clinical_death_audits a
          LEFT JOIN public.master_rooms m ON m.id = a.room_id
         WHERE a.audit_type = 'clinical'
           AND (v_room IS NULL OR a.room_id = v_room);
    END IF;

    RETURN jsonb_build_object('status', 200, 'type', v_type, 'summary', v_summary, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_audits_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_type text := lower(coalesce(NULLIF(btrim(p_payload->>'type'), ''), 'clinical'));
    v_id uuid;
    v_room bigint;
    v_qr_id uuid := CASE WHEN (p_payload->>'quality_record_id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'quality_record_id')::uuid
                         WHEN (p_payload->>'source_record_id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'source_record_id')::uuid
                         ELSE NULL END;
    v_year text := CASE WHEN (p_payload->>'review_period') ~ '^[0-9]{4}$' THEN p_payload->>'review_period' ELSE to_char(CURRENT_DATE, 'YYYY') END;
    v_care int2 := CASE WHEN (p_payload->>'overall_care_score') ~ '^[1-5]$' THEN (p_payload->>'overall_care_score')::smallint ELSE 3 END;
    v_avoid int2 := CASE WHEN (p_payload->>'avoidability_score') ~ '^[1-6]$' THEN (p_payload->>'avoidability_score')::smallint ELSE NULL END;
    v_issue text := CASE WHEN (p_payload->>'care_issue_identified') IN ('yes','no','uncertain') THEN p_payload->>'care_issue_identified' ELSE 'uncertain' END;
    v_contrib text := CASE WHEN (p_payload->>'contribution_to_outcome') IN ('yes','no','uncertain','not_applicable') THEN p_payload->>'contribution_to_outcome' ELSE 'not_applicable' END;
    v_status text := CASE WHEN (p_payload->>'status') IN ('draft','submitted','validated','reopened','archived') THEN p_payload->>'status' ELSE 'submitted' END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_type = 'medical' THEN
        IF v_qr_id IS NULL THEN
            -- Fallback: pick latest audit medis record if opened from generic header modal
            SELECT q.id INTO v_qr_id
              FROM aureka_quality.quality_records q
              JOIN aureka_quality.quality_record_responses r ON r.record_id = q.id
              JOIN aureka_quality.indicator_profiles p ON p.id = r.indicator_id
             WHERE q.archived_at IS NULL AND coalesce(p.indicator_type,'') ILIKE '%Audit Medis%'
             ORDER BY q.record_date DESC NULLS LAST LIMIT 1;
        END IF;
        IF v_qr_id IS NULL THEN
            RETURN jsonb_build_object('status', 400, 'error', 'Pilih kasus Audit Medis yang akan ditelaah.');
        END IF;

        SELECT id INTO v_id FROM aureka_quality.audit_medis WHERE quality_record_id = v_qr_id LIMIT 1;
        IF v_id IS NOT NULL THEN
            UPDATE aureka_quality.audit_medis
               SET status_telaah = coalesce(NULLIF(btrim(p_payload->>'status_telaah'), ''), 'TERTELAAH'),
                   catatan_komite_medik = NULLIF(btrim(coalesce(p_payload->>'catatan_komite_medik', p_payload->>'notes', '')), ''),
                   rekomendasi = NULLIF(btrim(coalesce(p_payload->>'rekomendasi', '')), ''),
                   hasil_audit = NULLIF(btrim(coalesce(p_payload->>'hasil_audit', '')), ''),
                   reviewed_by = ctx.actor_id,
                   reviewed_at = now(),
                   updated_at = now()
             WHERE id = v_id;
        ELSE
            INSERT INTO aureka_quality.audit_medis (
                quality_record_id, status_telaah, catatan_komite_medik, rekomendasi, hasil_audit, reviewed_by, reviewed_at
            ) VALUES (
                v_qr_id,
                coalesce(NULLIF(btrim(p_payload->>'status_telaah'), ''), 'TERTELAAH'),
                NULLIF(btrim(coalesce(p_payload->>'catatan_komite_medik', p_payload->>'notes', '')), ''),
                NULLIF(btrim(coalesce(p_payload->>'rekomendasi', '')), ''),
                NULLIF(btrim(coalesce(p_payload->>'hasil_audit', '')), ''),
                ctx.actor_id, now()
            ) RETURNING id INTO v_id;
        END IF;

        -- Optional escalation to governance RTL
        IF lower(coalesce(p_payload->>'escalate_rtl', '')) = 'true'
           AND length(btrim(coalesce(p_payload->>'rekomendasi', ''))) >= 5 THEN
            INSERT INTO aureka_governance.actions (title, description, responsible_level, status, created_by)
            VALUES (left('RTL Audit Medis: ' || btrim(p_payload->>'rekomendasi'), 200),
                    coalesce(p_payload->>'catatan_komite_medik', ''), 'UNIT', 'terbuka', ctx.actor_id);
        END IF;

        RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Telaah Audit Medis berhasil disimpan ke Neon.');
    END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 14)
    );
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    INSERT INTO aureka_quality.clinical_death_audits (
        room_id, source_record_id, source_subject_key, audit_type, review_period,
        episode_snapshot, review_json, overall_care_score, care_issue_identified,
        contribution_to_outcome, avoidability_score, status, created_by, updated_by
    ) VALUES (
        v_room,
        v_qr_id,
        coalesce(NULLIF(btrim(p_payload->>'topic'), ''), NULLIF(btrim(p_payload->>'title'), ''), 'AUDIT-' || substr(replace(gen_random_uuid()::text,'-',''),1,8)),
        CASE WHEN v_type = 'death' THEN 'death' ELSE 'clinical' END,
        v_year,
        jsonb_build_object('topic', coalesce(p_payload->>'topic', p_payload->>'title', ''), 'mrn', coalesce(p_payload->>'mrn', '')),
        jsonb_build_object('notes', coalesce(p_payload->>'notes', ''), 'recommendation', coalesce(p_payload->>'rekomendasi', '')),
        v_care, v_issue, v_contrib, v_avoid, v_status, ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Telaah audit klinis/mortalitas berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_oppe_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room bigint;
    v_saved jsonb;
    v_derived jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', o.id,
        'room_id', o.room_id,
        'room_name', coalesce(m.name, 'Unit ' || o.room_id::text),
        'staff_name', o.staff_name,
        'profession', o.profession,
        'period_year', o.period_year,
        'period_quarter', o.period_quarter,
        'source_records_count', o.source_records_count,
        'clinical_score', CASE WHEN (o.score_json->>'clinical_score') ~ '^[0-9]+(\.[0-9]+)?$' THEN (o.score_json->>'clinical_score')::numeric ELSE NULL END,
        'behavior_score', CASE WHEN (o.score_json->>'behavior_score') ~ '^[0-9]+(\.[0-9]+)?$' THEN (o.score_json->>'behavior_score')::numeric ELSE NULL END,
        'status', o.status,
        'assessment_notes', o.assessment_notes
    ) ORDER BY o.updated_at DESC), '[]'::jsonb)
      INTO v_saved
      FROM aureka_quality.oppe_assessments o
      LEFT JOIN public.master_rooms m ON m.id = o.room_id
     WHERE o.period_year = v_year AND (v_room IS NULL OR o.room_id = v_room);

    -- Auto-derived staff clinical observation counts from logbook across 26 units
    WITH extracted AS (
        SELECT
            q.room_id,
            coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
            sr.role_field,
            sr.raw_name
          FROM (
              SELECT id, room_id, core_data
                FROM aureka_quality.quality_records
               WHERE profile_year = v_year AND archived_at IS NULL
                 AND (v_room IS NULL OR room_id = v_room)
               ORDER BY record_date DESC NULLS LAST
               LIMIT 10000
          ) q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
          CROSS JOIN LATERAL aureka_quality.fn_extract_staff_roles(q.room_id, q.core_data) sr
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'staff_name', raw_name,
        'role_field', role_field,
        'room_id', room_id,
        'room_name', room_name,
        'observations', cnt
    ) ORDER BY cnt DESC), '[]'::jsonb)
      INTO v_derived
      FROM (
          SELECT raw_name, min(role_field) AS role_field, min(room_id) AS room_id, min(room_name) AS room_name, count(*) AS cnt
            FROM extracted
           GROUP BY raw_name
           ORDER BY count(*) DESC
           LIMIT 80
      ) g;

    RETURN jsonb_build_object('status', 200, 'rows', v_saved, 'derived_staff', v_derived);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_oppe_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_room bigint;
    v_name text := btrim(coalesce(p_payload->>'staff_name', p_payload->>'title', ''));
    v_prof text := coalesce(NULLIF(btrim(p_payload->>'profession'), ''), 'Dokter / PPA');
    v_year integer := CASE WHEN (p_payload->>'period_year') ~ '^20[2-3][0-9]$' THEN (p_payload->>'period_year')::integer ELSE 2026 END;
    v_q int2 := CASE WHEN (p_payload->>'period_quarter') ~ '^[1-4]$' THEN (p_payload->>'period_quarter')::smallint ELSE 1 END;
    v_clin numeric := CASE WHEN (p_payload->>'clinical_score') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'clinical_score')::numeric ELSE 85 END;
    v_beh numeric := CASE WHEN (p_payload->>'behavior_score') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'behavior_score')::numeric ELSE 90 END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_name = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama staf medis/PPA wajib diisi.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 15)
    );
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_room) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    INSERT INTO aureka_quality.oppe_assessments (
        room_id, staff_key, staff_name, profession, period_year, period_quarter,
        status, score_json, source_records_count, evaluator_name, assessment_notes, development_plan,
        created_by, updated_by
    ) VALUES (
        v_room, lower(regexp_replace(v_name, '\s+', '_', 'g')), v_name, v_prof, v_year, v_q,
        CASE WHEN (p_payload->>'status') IN ('draft','submitted','validated') THEN p_payload->>'status' ELSE 'submitted' END,
        jsonb_build_object('clinical_score', v_clin, 'behavior_score', v_beh),
        CASE WHEN (p_payload->>'source_records_count') ~ '^[0-9]+$' THEN GREATEST((p_payload->>'source_records_count')::integer, 0) ELSE 0 END,
        ctx.full_name,
        coalesce(p_payload->>'assessment_notes', p_payload->>'notes', ''),
        coalesce(p_payload->>'development_plan', ''),
        ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Evaluasi OPPE berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_fppe_list(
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
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room bigint;
    v_rows jsonb;
    v_triggers jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', f.id,
        'room_id', f.room_id,
        'room_name', coalesce(m.name, f.unit_snapshot),
        'staff_name', f.staff_name_snapshot,
        'profession', f.profession_snapshot,
        'evaluation_type', f.evaluation_type,
        'trigger_reason', f.trigger_reason,
        'period_start', f.period_start,
        'period_end', f.period_end,
        'status', f.status,
        'review_note', f.review_note
    ) ORDER BY f.updated_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.oppe_fppe_evaluations f
      LEFT JOIN public.master_rooms m ON m.id = f.room_id
     WHERE (v_room IS NULL OR f.room_id = v_room);

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'staff_name', o.staff_name,
        'reason', format('Skor klinis OPPE %s (< 75) periode %s Q%s', round(CASE WHEN (o.score_json->>'clinical_score') ~ '^[0-9]+(\.[0-9]+)?$' THEN (o.score_json->>'clinical_score')::numeric ELSE 0 END), o.period_year, o.period_quarter),
        'room_id', o.room_id
    )), '[]'::jsonb)
      INTO v_triggers
      FROM aureka_quality.oppe_assessments o
     WHERE (CASE WHEN (o.score_json->>'clinical_score') ~ '^[0-9]+(\.[0-9]+)?$' THEN (o.score_json->>'clinical_score')::numeric ELSE 100 END) < 75
       AND (v_room IS NULL OR o.room_id = v_room);

    RETURN jsonb_build_object('status', 200, 'rows', v_rows, 'triggers', v_triggers);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_clinical_fppe_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_staff_id uuid;
    v_room bigint;
    v_room_name text;
    v_name text := btrim(coalesce(p_payload->>'staff_name', p_payload->>'title', ''));
    v_prof text := coalesce(NULLIF(btrim(p_payload->>'profession'), ''), 'Tenaga Medis / PPA');
    v_emp_code text;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_name = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama staf wajib diisi untuk FPPE.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 15)
    );
    SELECT coalesce(name, 'Unit ' || v_room::text) INTO v_room_name FROM public.master_rooms WHERE id = v_room;

    SELECT id, employee_code INTO v_staff_id, v_emp_code
      FROM aureka_quality.staff_directory
     WHERE lower(display_name) = lower(v_name)
     LIMIT 1;
    IF v_staff_id IS NULL THEN
        v_emp_code := 'SDM-' || upper(substr(replace(gen_random_uuid()::text, '-', ''), 1, 8));
        INSERT INTO aureka_quality.staff_directory (employee_code, display_name, normalized_name, profession_group, source_unit, directory_status, created_by, updated_by)
        VALUES (v_emp_code, v_name, lower(v_name), v_prof, v_room_name, 'available', ctx.actor_id, ctx.actor_id)
        RETURNING id INTO v_staff_id;
    END IF;

    INSERT INTO aureka_quality.oppe_fppe_evaluations (
        room_id, staff_id, staff_code_snapshot, staff_name_snapshot, profession_snapshot, unit_snapshot,
        evaluation_type, trigger_reason, period_start, period_end, status, review_note, created_by, updated_by
    ) VALUES (
        v_room, v_staff_id, v_emp_code, v_name, v_prof, v_room_name,
        CASE WHEN (p_payload->>'evaluation_type') = 'initial' THEN 'initial' ELSE 'triggered' END,
        coalesce(NULLIF(btrim(p_payload->>'trigger_reason'), ''), 'Evaluasi kinerja terfokus'),
        CASE WHEN (p_payload->>'period_start') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'period_start')::date ELSE CURRENT_DATE END,
        CASE WHEN (p_payload->>'period_end') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'period_end')::date ELSE CURRENT_DATE + 90 END,
        CASE WHEN (p_payload->>'status') IN ('draft','submitted','validated') THEN p_payload->>'status' ELSE 'submitted' END,
        coalesce(p_payload->>'review_note', p_payload->>'notes', ''),
        ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Evaluasi FPPE berhasil disimpan ke Neon.');
END
$fn$;

-- ============================================================================
-- 7. PMKP — SEKRETARIAT, SAFETY (SKP SIGNALS + RCA + FMEA), RISK (3 TABS)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_secretariat_meetings_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', m.id,
        'meeting_code', m.meeting_code,
        'title', m.title,
        'meeting_type', m.meeting_type,
        'meeting_date', m.meeting_date,
        'location', m.location,
        'organizer', m.organizer,
        'agenda', m.agenda,
        'status', m.status,
        'attendee_count', (SELECT count(*) FROM aureka_system.pmkp_meeting_attendance a WHERE a.meeting_id = m.id),
        'has_minutes', EXISTS(SELECT 1 FROM aureka_system.pmkp_meeting_minutes mn WHERE mn.meeting_id = m.id)
    ) ORDER BY m.meeting_date DESC, m.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_system.pmkp_meetings m;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_secretariat_meetings_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_reg_no bigint;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_title = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul agenda rapat wajib diisi.'); END IF;

    SELECT coalesce(max(register_no), 0) + 1 INTO v_reg_no FROM aureka_system.pmkp_meetings;

    INSERT INTO aureka_system.pmkp_meetings (
        title, meeting_type, meeting_date, location, organizer, agenda, status, created_by, register_no
    ) VALUES (
        v_title,
        coalesce(NULLIF(btrim(p_payload->>'meeting_type'), ''), 'Rapat Komite'),
        CASE WHEN (p_payload->>'meeting_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'meeting_date')::date ELSE CURRENT_DATE END,
        coalesce(NULLIF(btrim(p_payload->>'location'), ''), NULLIF(btrim(p_payload->>'unit_name'), ''), 'Ruang Rapat PMKP'),
        coalesce(NULLIF(btrim(p_payload->>'organizer'), ''), ctx.full_name),
        coalesce(p_payload->>'agenda', p_payload->>'notes', ''),
        CASE WHEN (p_payload->>'status') IN ('planned','invited','in_progress','completed','cancelled') THEN p_payload->>'status' ELSE 'planned' END,
        ctx.actor_id, v_reg_no
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Agenda rapat PMKP berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_secretariat_correspondence_list(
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
    v_docs jsonb;
    v_inv jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', d.id,
        'document_number', coalesce(d.document_number, '—'),
        'document_date', d.document_date,
        'document_type', d.document_type,
        'title', d.title,
        'meeting_title', coalesce(m.title, 'Korespondensi PMKP'),
        'status', d.extraction_status,
        'notes', coalesce(d.extracted_text, '')
    ) ORDER BY coalesce(d.document_date, d.uploaded_at::date) DESC), '[]'::jsonb)
      INTO v_docs
      FROM aureka_system.pmkp_meeting_documents d
      LEFT JOIN aureka_system.pmkp_meetings m ON m.id = d.meeting_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', i.id,
        'invitee_name', i.invitee_name,
        'delivery_status', i.delivery_status,
        'response_status', i.response_status,
        'meeting_title', coalesce(m.title, '')
    ) ORDER BY i.created_at DESC), '[]'::jsonb)
      INTO v_inv
      FROM (SELECT * FROM aureka_system.pmkp_meeting_invitees ORDER BY created_at DESC LIMIT 50) i
      LEFT JOIN aureka_system.pmkp_meetings m ON m.id = i.meeting_id;

    RETURN jsonb_build_object('status', 200, 'rows', v_docs, 'invitees', v_inv);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_secretariat_correspondence_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_meeting_id uuid;
    v_reg_no bigint;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_dtype text := CASE WHEN (p_payload->>'document_type') IN ('undangan','materi','absensi','notulensi','gambar','lampiran','lainnya')
                         THEN p_payload->>'document_type' ELSE 'undangan' END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_title = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Perihal surat/dokumen wajib diisi.'); END IF;

    SELECT id INTO v_meeting_id FROM aureka_system.pmkp_meetings ORDER BY created_at DESC LIMIT 1;
    IF v_meeting_id IS NULL THEN
        SELECT coalesce(max(register_no), 0) + 1 INTO v_reg_no FROM aureka_system.pmkp_meetings;
        INSERT INTO aureka_system.pmkp_meetings (title, meeting_type, meeting_date, location, organizer, status, created_by, register_no)
        VALUES ('Register Korespondensi PMKP', 'Korespondensi', CURRENT_DATE, 'Sekretariat PMKP', ctx.full_name, 'planned', ctx.actor_id, v_reg_no)
        RETURNING id INTO v_meeting_id;
    END IF;

    INSERT INTO aureka_system.pmkp_meeting_documents (
        meeting_id, document_type, title, document_title, document_number, document_date,
        bucket_id, object_path, source_mode, extraction_status, extracted_text, uploaded_by
    ) VALUES (
        v_meeting_id, v_dtype, v_title, v_title,
        coalesce(NULLIF(btrim(p_payload->>'document_number'), ''), 'PMKP/' || to_char(CURRENT_DATE, 'YYYY/MM') || '/' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,4))),
        CASE WHEN (p_payload->>'document_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'document_date')::date ELSE CURRENT_DATE END,
        NULL, NULL, 'data_only', 'metadata_only',
        coalesce(p_payload->>'notes', ''),
        ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Surat/korespondensi PMKP berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_safety_skp_signals(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_signals jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'code', p.code,
        'room_id', p.room_id,
        'room_name', coalesce(m.name, p.unit_name),
        'title', p.title,
        'target_text', coalesce(p.target_text, ''),
        'compliant', c1,
        'non_compliant', c2 + c3,
        'total', den,
        'rate', CASE WHEN den > 0 THEN round((c1::numeric / den::numeric) * 100, 1) ELSE NULL END
    ) ORDER BY p.room_id, p.code), '[]'::jsonb)
      INTO v_signals
      FROM (
          SELECT
              p.code, p.room_id, p.unit_name, p.title, p.target_text,
              count(r.id) FILTER (WHERE r.response_code = 1) AS c1,
              count(r.id) FILTER (WHERE r.response_code = 2) AS c2,
              count(r.id) FILTER (WHERE r.response_code = 3) AS c3,
              count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
            FROM aureka_quality.indicator_profiles p
            LEFT JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
           WHERE p.profile_year = v_year AND p.is_active
             AND (
                 coalesce(p.indicator_type, '') ILIKE '%Keselamatan Pasien%'
                 OR p.code IN ('4.4', '5.3', '12.3', '14.3', '14.5', '14.6', '29.1', '29.2', '33.3')
             )
           GROUP BY p.id
      ) p
      LEFT JOIN public.master_rooms m ON m.id = p.room_id;

    RETURN jsonb_build_object('status', 200, 'profile_year', v_year, 'signals', v_signals);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_safety_investigations_list(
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
    v_incidents jsonb;
    v_investigations jsonb;
    v_fmea jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', inc.id,
        'incident_code', inc.incident_code,
        'incident_date', inc.incident_date,
        'unit_name', inc.unit_name,
        'incident_type', inc.incident_type,
        'summary', inc.summary,
        'status', inc.status
    ) ORDER BY inc.created_at DESC), '[]'::jsonb)
      INTO v_incidents
      FROM (SELECT * FROM aureka_patient_safety.incidents ORDER BY created_at DESC LIMIT 100) inc;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', inv.id,
        'investigation_code', inv.investigation_code,
        'incident_id', inv.incident_id,
        'incident_code', inc.incident_code,
        'unit_name', inc.unit_name,
        'status', inv.status,
        'form_data', inv.form_data,
        'completed_at', inv.completed_at,
        'updated_at', inv.updated_at
    ) ORDER BY inv.updated_at DESC), '[]'::jsonb)
      INTO v_investigations
      FROM aureka_patient_safety.investigations inv
      JOIN aureka_patient_safety.incidents inc ON inc.id = inv.incident_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', f.id,
        'fmea_code', f.fmea_code,
        'unit_name', f.unit_name,
        'failure_mode', f.failure_mode,
        'severity', f.severity,
        'occurrence', f.occurrence,
        'detection', f.detection,
        'rpn', f.rpn,
        'priority', f.priority,
        'action_plan', f.action_plan,
        'source_incident_id', f.source_incident_id,
        'incident_code', f.incident_code_snapshot,
        'status', f.status
    ) ORDER BY f.rpn DESC, f.created_at DESC), '[]'::jsonb)
      INTO v_fmea
      FROM aureka_risk.fmea_analyses f
     WHERE f.analysis_type = 'reactive';

    RETURN jsonb_build_object('status', 200, 'incidents', v_incidents, 'investigations', v_investigations, 'fmea', v_fmea);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_safety_investigations_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_inc_id uuid;
    v_inc_code text := btrim(coalesce(p_payload->>'incident_code', ''));
    v_status text := CASE WHEN (p_payload->>'status') IN ('draft','active','action_planned','closed') THEN p_payload->>'status' ELSE 'active' END;
    v_form jsonb := CASE WHEN jsonb_typeof(p_payload->'form_data') = 'object' THEN p_payload->'form_data'
                         ELSE jsonb_build_object('notes', coalesce(p_payload->>'notes', ''), 'title', coalesce(p_payload->>'title', '')) END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF (p_payload->>'incident_id') ~ '^[0-9a-f-]{36}$' THEN
        v_inc_id := (p_payload->>'incident_id')::uuid;
    ELSIF v_inc_code <> '' THEN
        SELECT id INTO v_inc_id FROM aureka_patient_safety.incidents WHERE incident_code = v_inc_code LIMIT 1;
    ELSE
        SELECT id INTO v_inc_id FROM aureka_patient_safety.incidents ORDER BY created_at DESC LIMIT 1;
    END IF;

    IF v_inc_id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Pilih laporan insiden IKP terlebih dahulu untuk investigasi RCA.');
    END IF;

    INSERT INTO aureka_patient_safety.investigations (incident_id, status, form_data, created_by, completed_at)
    VALUES (v_inc_id, v_status, v_form, ctx.actor_id, CASE WHEN v_status = 'closed' THEN now() ELSE NULL END)
    ON CONFLICT (incident_id) DO UPDATE
       SET status = EXCLUDED.status,
           form_data = EXCLUDED.form_data,
           completed_at = CASE WHEN EXCLUDED.status = 'closed' THEN coalesce(aureka_patient_safety.investigations.completed_at, now()) ELSE NULL END,
           updated_at = now()
    RETURNING id INTO v_id;

    -- Optional reactive FMEA entry if failure_mode provided
    IF NULLIF(btrim(coalesce(p_payload->>'failure_mode', '')), '') IS NOT NULL THEN
        DECLARE
            v_sev int2 := CASE WHEN (p_payload->>'severity') ~ '^[1-5]$' THEN (p_payload->>'severity')::smallint ELSE 3 END;
            v_occ int2 := CASE WHEN (p_payload->>'occurrence') ~ '^[1-5]$' THEN (p_payload->>'occurrence')::smallint ELSE 3 END;
            v_det int2 := CASE WHEN (p_payload->>'detection') ~ '^[1-5]$' THEN (p_payload->>'detection')::smallint ELSE 3 END;
            v_rpn int2 := (v_sev * v_occ * v_det)::smallint;
            v_pri text := CASE WHEN v_rpn >= 60 THEN 'Tinggi' WHEN v_rpn >= 25 THEN 'Sedang' ELSE 'Rendah' END;
            v_unit text;
            v_icode text;
        BEGIN
            SELECT unit_name, incident_code INTO v_unit, v_icode FROM aureka_patient_safety.incidents WHERE id = v_inc_id;
            INSERT INTO aureka_risk.fmea_analyses (
                unit_name, failure_mode, action_plan, severity, occurrence, detection, rpn, priority,
                analysis_type, source_incident_id, incident_code_snapshot, created_by, updated_by
            ) VALUES (
                coalesce(NULLIF(v_unit, ''), 'Komite PMKP'), btrim(p_payload->>'failure_mode'),
                coalesce(p_payload->>'action_plan', ''), v_sev, v_occ, v_det, v_rpn, v_pri,
                'reactive', v_inc_id, coalesce(v_icode, ''), ctx.actor_id, ctx.actor_id
            );
        END;
    END IF;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'incident_id', v_inc_id, 'message', 'Investigasi RCA berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_risk_register_list(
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
    v_req_room bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room bigint;
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN RETURN '{"status":403}'::jsonb; END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', r.id,
        'risk_code', r.risk_code,
        'unit_id', r.unit_id,
        'unit_name', r.unit_name,
        'category', r.category,
        'risk_event', r.risk_event,
        'causes', r.causes,
        'impacts', r.impacts,
        'existing_controls', r.existing_controls,
        'likelihood', r.likelihood,
        'impact', r.impact,
        'risk_score', r.risk_score,
        'risk_level', r.risk_level,
        'residual_score', r.residual_score,
        'residual_level', r.residual_level,
        'owner_name', r.owner_name,
        'due_date', r.due_date,
        'status', r.status,
        'is_priority', r.is_priority
    ) ORDER BY r.risk_score DESC, r.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_risk.risk_register r
     WHERE (v_room IS NULL OR r.unit_id = v_room);

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_risk_register_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid := CASE WHEN (p_payload->>'id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'id')::uuid ELSE NULL END;
    v_event text := btrim(coalesce(p_payload->>'risk_event', p_payload->>'title', ''));
    v_room bigint;
    v_unit_name text;
    v_l int2 := CASE WHEN (p_payload->>'likelihood') ~ '^[1-5]$' THEN (p_payload->>'likelihood')::smallint ELSE 3 END;
    v_i int2 := CASE WHEN (p_payload->>'impact') ~ '^[1-5]$' THEN (p_payload->>'impact')::smallint ELSE 3 END;
    v_score int2;
    v_level text;
    v_status text := CASE WHEN (p_payload->>'status') IN ('Open','In Progress','Controlled','Accepted') THEN p_payload->>'status' ELSE 'Open' END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_event = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Pernyataan risiko wajib diisi.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'unit_id') ~ '^[0-9]+$' THEN (p_payload->>'unit_id')::bigint
             WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint
             ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 1)
    );
    SELECT coalesce(NULLIF(btrim(p_payload->>'unit_name'), ''), name, 'RSUD SSMA') INTO v_unit_name FROM public.master_rooms WHERE id = v_room;
    v_score := aureka_risk.fn_calc_risk_score(v_l, v_i);
    v_level := aureka_risk.fn_calc_risk_level(v_score);

    IF v_id IS NOT NULL THEN
        UPDATE aureka_risk.risk_register
           SET unit_id = v_room,
               unit_name = v_unit_name,
               category = coalesce(NULLIF(btrim(p_payload->>'category'), ''), category),
               risk_event = v_event,
               causes = coalesce(p_payload->>'causes', causes),
               impacts = coalesce(p_payload->>'impacts', impacts),
               existing_controls = coalesce(p_payload->>'existing_controls', existing_controls),
               likelihood = v_l,
               impact = v_i,
               risk_score = v_score,
               risk_level = v_level,
               owner_name = coalesce(p_payload->>'owner_name', owner_name),
               status = v_status,
               is_priority = (v_score >= 15),
               updated_by = ctx.actor_id,
               updated_at = now()
         WHERE id = v_id;
    ELSE
        INSERT INTO aureka_risk.risk_register (
            unit_id, unit_name, category, risk_event, causes, impacts, existing_controls,
            likelihood, impact, risk_score, risk_level, owner_name, status, is_priority, created_by, updated_by
        ) VALUES (
            v_room, v_unit_name,
            coalesce(NULLIF(btrim(p_payload->>'category'), ''), 'Operasional'),
            v_event,
            coalesce(p_payload->>'causes', p_payload->>'notes', ''),
            coalesce(p_payload->>'impacts', ''),
            coalesce(p_payload->>'existing_controls', ''),
            v_l, v_i, v_score, v_level,
            coalesce(NULLIF(btrim(p_payload->>'owner_name'), ''), ctx.full_name),
            v_status, (v_score >= 15), ctx.actor_id, ctx.actor_id
        ) RETURNING id INTO v_id;
    END IF;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'risk_score', v_score, 'risk_level', v_level, 'message', 'Risk Register berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_risk_connections_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_ind_links jsonb;
    v_risk_rels jsonb;
    v_signals jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', l.id,
        'indicator_id', l.indicator_id,
        'indicator_code', p.code,
        'indicator_title', p.title,
        'risk_id', l.risk_id,
        'risk_code', r.risk_code,
        'risk_event', r.risk_event,
        'rationale', l.rationale,
        'status', l.status
    ) ORDER BY l.proposed_at DESC), '[]'::jsonb)
      INTO v_ind_links
      FROM aureka_quality.indicator_review_links l
      JOIN aureka_quality.indicator_profiles p ON p.id = l.indicator_id
      LEFT JOIN aureka_risk.risk_register r ON r.id = l.risk_id
     WHERE l.kind = 'risk';

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', rel.id,
        'source_code', rs.risk_code,
        'source_event', rs.risk_event,
        'target_code', rt.risk_code,
        'target_event', rt.risk_event,
        'relationship_type', rel.relationship_type,
        'description', rel.description
    ) ORDER BY rel.created_at DESC), '[]'::jsonb)
      INTO v_risk_rels
      FROM aureka_risk.risk_relationships rel
      JOIN aureka_risk.risk_register rs ON rs.id = rel.source_risk_id
      JOIN aureka_risk.risk_register rt ON rt.id = rel.target_risk_id;

    -- Auto-detected risk signals from red/warning indicators (BHP/Linen, R01 Komplain, R02 IT, R28 SPI)
    SELECT coalesce(jsonb_agg(sig), '[]'::jsonb) INTO v_signals FROM (
        SELECT jsonb_build_object(
            'indicator_id', p.id,
            'code', p.code,
            'room_id', p.room_id,
            'unit_name', coalesce(m.name, p.unit_name),
            'title', p.title,
            'non_compliant', count(r.id) FILTER (WHERE r.response_code IN (2,3)),
            'total', count(r.id) FILTER (WHERE r.response_code IN (1,2,3)),
            'signal_source', CASE
                WHEN p.room_id = 1 THEN 'Komplain R01'
                WHEN p.room_id = 2 THEN 'Gangguan IT R02'
                WHEN p.room_id = 28 THEN 'Temuan SPI R28'
                ELSE 'Indikator Bermasalah'
            END
        ) AS sig
          FROM aureka_quality.indicator_profiles p
          JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
          LEFT JOIN public.master_rooms m ON m.id = p.room_id
         WHERE p.profile_year = v_year AND p.is_active
         GROUP BY p.id, m.name
        HAVING count(r.id) FILTER (WHERE r.response_code IN (2,3)) >= 3
         ORDER BY count(r.id) FILTER (WHERE r.response_code IN (2,3)) DESC
         LIMIT 25
    ) t;

    RETURN jsonb_build_object('status', 200, 'indicator_links', v_ind_links, 'risk_relationships', v_risk_rels, 'signals', v_signals);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_risk_connections_link(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_ind_id uuid := CASE WHEN (p_payload->>'indicator_id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'indicator_id')::uuid ELSE NULL END;
    v_risk_id uuid := CASE WHEN (p_payload->>'risk_id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'risk_id')::uuid ELSE NULL END;
    v_rationale text := btrim(coalesce(p_payload->>'rationale', ''));
    v_prof record;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_ind_id IS NULL THEN RETURN jsonb_build_object('status', 400, 'error', 'Indikator sumber wajib dipilih.'); END IF;

    SELECT id, version, code, title, room_id, unit_name INTO v_prof FROM aureka_quality.indicator_profiles WHERE id = v_ind_id;
    IF v_prof.id IS NULL THEN RETURN jsonb_build_object('status', 404, 'error', 'Profil indikator tidak ditemukan.'); END IF;

    -- Auto-create risk entry from signal if no risk_id provided
    IF v_risk_id IS NULL THEN
        INSERT INTO aureka_risk.risk_register (
            unit_id, unit_name, category, risk_event, causes, likelihood, impact, risk_score, risk_level,
            owner_name, status, is_priority, created_by, updated_by
        ) VALUES (
            v_prof.room_id, coalesce(v_prof.unit_name, 'RSUD SSMA'), 'Mutu & Operasional',
            format('Risiko deviasi indikator %s: %s', v_prof.code, v_prof.title),
            'Terdeteksi otomatis dari sinyal ketidakpatuhan logbook indikator mutu.',
            3, 4, aureka_risk.fn_calc_risk_score(3, 4), aureka_risk.fn_calc_risk_level(aureka_risk.fn_calc_risk_score(3, 4)),
            ctx.full_name, 'Open', true, ctx.actor_id, ctx.actor_id
        ) RETURNING id INTO v_risk_id;
    END IF;

    IF length(v_rationale) < 10 THEN
        v_rationale := format('Tautan otomatis sinyal indikator %s (%s) ke Risk Register RSUD SSMA.', v_prof.code, left(v_prof.title, 80));
    END IF;

    INSERT INTO aureka_quality.indicator_review_links (
        indicator_id, profile_version, profile_snapshot, kind, risk_id, rationale, status, proposed_by
    ) VALUES (
        v_ind_id, coalesce(v_prof.version, 1), jsonb_build_object('code', v_prof.code, 'title', v_prof.title),
        'risk', v_risk_id, v_rationale, 'pending', ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'risk_id', v_risk_id, 'message', 'Konektor indikator ke Risk Register berhasil disimpan.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_risk_mitigation_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', p.id,
        'plan_code', p.plan_code,
        'title', p.title,
        'action_plan', p.action_plan,
        'owner_name', p.owner_name,
        'owner_room_id', p.owner_room_id,
        'unit_name', coalesce(m.name, 'RSUD SSMA'),
        'target_date', p.target_date,
        'target_likelihood', p.target_likelihood,
        'target_impact', p.target_impact,
        'status', p.status,
        'created_at', p.created_at
    ) ORDER BY p.updated_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_risk.mitigation_plans p
      LEFT JOIN public.master_rooms m ON m.id = p.owner_room_id;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_risk_mitigation_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_plan text := btrim(coalesce(p_payload->>'action_plan', p_payload->>'notes', ''));
    v_room bigint;
    v_tl int2 := CASE WHEN (p_payload->>'target_likelihood') ~ '^[1-5]$' THEN (p_payload->>'target_likelihood')::smallint ELSE 2 END;
    v_ti int2 := CASE WHEN (p_payload->>'target_impact') ~ '^[1-5]$' THEN (p_payload->>'target_impact')::smallint ELSE 2 END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_title = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul rencana mitigasi (RTP) wajib diisi.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'owner_room_id') ~ '^[0-9]+$' THEN (p_payload->>'owner_room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 1)
    );

    INSERT INTO aureka_risk.mitigation_plans (
        title, objective, action_plan, owner_name, owner_room_id, target_date,
        target_likelihood, target_impact, status, created_by
    ) VALUES (
        v_title,
        coalesce(p_payload->>'objective', ''),
        CASE WHEN v_plan = '' THEN v_title ELSE v_plan END,
        coalesce(NULLIF(btrim(p_payload->>'owner_name'), ''), ctx.full_name),
        v_room,
        CASE WHEN (p_payload->>'target_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'target_date')::date ELSE CURRENT_DATE + 30 END,
        v_tl, v_ti,
        CASE WHEN (p_payload->>'status') IN ('draft','pending_kabid','pending_director','pending_board','approved','in_progress','evaluated','closed')
             THEN p_payload->>'status' ELSE 'pending_kabid' END,
        ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Rencana Mitigasi Risiko (RTP) berhasil disimpan ke Neon.');
END
$fn$;

-- ============================================================================
-- 8. OPERASIONAL & SDM — SPM, STAFF DIRECTORY, TEAM ASSIGNMENTS
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_spm_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_month integer := CASE WHEN (p_payload->>'month') ~ '^[0-9]+$' THEN (p_payload->>'month')::integer ELSE NULL END;
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    WITH manual_meas AS (
        SELECT
            m.indicator_id,
            count(*) AS months_reported,
            round(avg(
                CASE
                    WHEN (m.input_json->>'rate') ~ '^[0-9]+(\.[0-9]+)?$' THEN (m.input_json->>'rate')::numeric
                    WHEN (m.input_json->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$' AND (m.input_json->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$'
                         AND (m.input_json->>'denominator')::numeric > 0
                    THEN ((m.input_json->>'numerator')::numeric / (m.input_json->>'denominator')::numeric) * 100
                    ELSE NULL
                END
            ), 1) AS manual_rate,
            max(m.period_month) AS latest_month
          FROM aureka_quality.spm_monthly_measurements m
         WHERE m.profile_year = v_year
           AND (v_month IS NULL OR m.period_month = v_month)
         GROUP BY m.indicator_id
    ),
    -- Auto-derive compliance from linked quality indicators by code array or owner room
    auto_visite AS (
        SELECT
            count(r.id) FILTER (WHERE r.response_code = 1) AS num,
            count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
          FROM aureka_quality.indicator_profiles p
          JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
         WHERE p.profile_year = 2026
           AND p.code IN ('14.4','18.4','19.8','20.8','22.7','23.5','24.8','25.12','26.7','27.9','37.6')
    ),
    room_rates AS (
        SELECT
            p.room_id,
            count(r.id) FILTER (WHERE r.response_code = 1) AS num,
            count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS den
          FROM aureka_quality.indicator_profiles p
          JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
         WHERE p.profile_year = 2026
         GROUP BY p.room_id
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'code', s.code,
        'group_name', s.group_name,
        'title', s.title,
        'target_text', coalesce(s.target_text, ''),
        'owner_room_id', s.owner_room_id,
        'room_name', coalesce(rm.name, 'Lintas Unit'),
        'source_mode', CASE
            WHEN s.source_mode <> 'standalone' THEN 'Auto'
            WHEN rr.den > 0 AND mm.manual_rate IS NULL THEN 'Auto'
            ELSE 'Manual'
        END,
        'months_reported', coalesce(mm.months_reported, 0),
        'rate', coalesce(
            mm.manual_rate,
            CASE
                WHEN s.code = 'SPM-019' AND (SELECT den FROM auto_visite) > 0
                    THEN round(((SELECT num FROM auto_visite)::numeric / (SELECT den FROM auto_visite)::numeric) * 100, 1)
                WHEN rr.den > 0 THEN round((rr.num::numeric / rr.den::numeric) * 100, 1)
                ELSE NULL
            END
        )
    ) ORDER BY s.group_order, s.indicator_order), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.spm_indicators s
      LEFT JOIN public.master_rooms rm ON rm.id = s.owner_room_id
      LEFT JOIN manual_meas mm ON mm.indicator_id = s.id
      LEFT JOIN room_rates rr ON rr.room_id = s.owner_room_id
     WHERE s.is_active;

    RETURN jsonb_build_object('status', 200, 'profile_year', v_year, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_spm_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_ind_id uuid;
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_month int2 := CASE WHEN (p_payload->>'period_month') ~ '^[0-9]+$' THEN LEAST(GREATEST((p_payload->>'period_month')::smallint, 1), 12) ELSE EXTRACT(MONTH FROM CURRENT_DATE)::smallint END;
    v_num numeric := CASE WHEN (p_payload->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'numerator')::numeric ELSE 0 END;
    v_den numeric := CASE WHEN (p_payload->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'denominator')::numeric ELSE 0 END;
    v_rate numeric := CASE WHEN (p_payload->>'rate') ~ '^[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'rate')::numeric
                           WHEN v_den > 0 THEN round((v_num / v_den) * 100, 2)
                           ELSE NULL END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF (p_payload->>'indicator_id') ~ '^[0-9a-f-]{36}$' THEN
        v_ind_id := (p_payload->>'indicator_id')::uuid;
    ELSIF NULLIF(btrim(coalesce(p_payload->>'code', '')), '') IS NOT NULL THEN
        SELECT id INTO v_ind_id FROM aureka_quality.spm_indicators WHERE code = btrim(p_payload->>'code') LIMIT 1;
    ELSE
        SELECT id INTO v_ind_id FROM aureka_quality.spm_indicators WHERE is_active ORDER BY group_order, indicator_order LIMIT 1;
    END IF;
    IF v_ind_id IS NULL THEN RETURN jsonb_build_object('status', 400, 'error', 'Indikator SPM wajib dipilih.'); END IF;

    INSERT INTO aureka_quality.spm_monthly_measurements (
        indicator_id, profile_year, period_month, input_json, status, notes, entered_by, updated_by
    ) VALUES (
        v_ind_id, v_year, v_month,
        jsonb_build_object('numerator', v_num, 'denominator', v_den, 'rate', v_rate),
        'submitted', coalesce(p_payload->>'notes', ''), ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Pengukuran SPM bulanan berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_dir jsonb;
    v_detected jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'employee_code', s.employee_code,
        'display_name', s.display_name,
        'profession_group', s.profession_group,
        'position_title', s.position_title,
        'source_unit', s.source_unit,
        'directory_status', s.directory_status
    ) ORDER BY s.display_name), '[]'::jsonb)
      INTO v_dir
      FROM aureka_quality.staff_directory s;

    WITH raw_staff AS (
        SELECT sr.raw_name, sr.role_field, coalesce(m.name, 'Unit ' || q.room_id::text) AS unit_name
          FROM (
              SELECT room_id, core_data FROM aureka_quality.quality_records
               WHERE profile_year = v_year AND archived_at IS NULL
               ORDER BY record_date DESC NULLS LAST LIMIT 8000
          ) q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
          CROSS JOIN LATERAL aureka_quality.fn_extract_staff_roles(q.room_id, q.core_data) sr
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'name', raw_name, 'role_field', role_field, 'unit_name', unit_name, 'records', cnt
    ) ORDER BY cnt DESC), '[]'::jsonb)
      INTO v_detected
      FROM (
          SELECT raw_name, min(role_field) AS role_field, min(unit_name) AS unit_name, count(*) AS cnt
            FROM raw_staff
           GROUP BY raw_name
           ORDER BY count(*) DESC
           LIMIT 80
      ) g;

    RETURN jsonb_build_object('status', 200, 'rows', v_dir, 'detected', v_detected);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_name text := btrim(coalesce(p_payload->>'display_name', p_payload->>'title', ''));
    v_code text := coalesce(NULLIF(btrim(p_payload->>'employee_code'), ''), 'SDM-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,8)));
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_name = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama pegawai wajib diisi.'); END IF;

    INSERT INTO aureka_quality.staff_directory (
        employee_code, display_name, normalized_name, profession_group, position_title, source_unit, directory_status, created_by, updated_by
    ) VALUES (
        v_code, v_name, lower(v_name),
        coalesce(NULLIF(btrim(p_payload->>'profession_group'), ''), 'Tenaga Kesehatan'),
        coalesce(NULLIF(btrim(p_payload->>'position_title'), ''), ''),
        coalesce(NULLIF(btrim(p_payload->>'source_unit'), ''), NULLIF(btrim(p_payload->>'unit_name'), ''), 'RSUD SSMA'),
        'available', ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'employee_code', v_code, 'message', 'Data SDM berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_assignments_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'room_id', m.id,
        'room_code', m.code,
        'room_name', m.name,
        'team_members', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'assignment_id', ta.id,
                'staff_name', sd.display_name,
                'profession', sd.profession_group,
                'status', ta.assignment_status,
                'is_locked', ta.is_locked
            ))
              FROM aureka_quality.staff_team_assignments ta
              JOIN aureka_quality.staff_directory sd ON sd.id = ta.staff_id
             WHERE ta.room_id = m.id AND ta.assignment_status = 'active'
        ), '[]'::jsonb),
        'account_pics', coalesce((
            SELECT string_agg(DISTINCT coalesce(up.full_name, up.email), ', ')
              FROM aureka_system.user_room_assignments ura
              JOIN aureka_system.user_profiles up ON up.user_id = ura.user_id
             WHERE ura.room_id = m.id AND ura.is_active
        ), '—')
    ) ORDER BY m.sort_order, m.id), '[]'::jsonb)
      INTO v_rows
      FROM public.master_rooms m
     WHERE m.is_active;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_assignments_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_staff_id uuid;
    v_room bigint;
    v_name text := btrim(coalesce(p_payload->>'staff_name', p_payload->>'title', ''));
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_name = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama staf/PIC penugasan wajib diisi.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 1)
    );

    SELECT id INTO v_staff_id FROM aureka_quality.staff_directory WHERE lower(display_name) = lower(v_name) LIMIT 1;
    IF v_staff_id IS NULL THEN
        INSERT INTO aureka_quality.staff_directory (employee_code, display_name, normalized_name, profession_group, source_unit, directory_status, created_by, updated_by)
        VALUES ('SDM-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,8)), v_name, lower(v_name), 'PIC Unit', coalesce(p_payload->>'unit_name', ''), 'available', ctx.actor_id, ctx.actor_id)
        RETURNING id INTO v_staff_id;
    END IF;

    INSERT INTO aureka_quality.staff_team_assignments (
        staff_id, room_id, assigned_user_id, assigned_by, assignment_status, is_locked
    ) VALUES (
        v_staff_id, v_room, ctx.actor_id, ctx.actor_id, 'active', true
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Penugasan tim & PIC unit berhasil disimpan ke Neon.');
END
$fn$;

-- ============================================================================
-- 9. DIKLAT & KOMPETENSI — EVENTS, STUDENTS (+ R30 TIMKORDIK), CERTIFICATES
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_diklat_events_list(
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
    v_type text := lower(coalesce(NULLIF(btrim(p_payload->>'type'), ''), 'iht'));
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_db_type text;
    v_rows jsonb;
    v_signals jsonb := '[]'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    v_db_type := CASE v_type
        WHEN 'iht' THEN 'in_house_training'
        WHEN 'orientation' THEN 'orientasi_mahasiswa'
        ELSE 'pelatihan_lainnya'
    END;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', e.id,
        'event_code', e.event_code,
        'event_type', e.event_type,
        'title', e.title,
        'topic', e.topic,
        'organizer', e.organizer,
        'start_at', e.start_at,
        'end_at', e.end_at,
        'venue', e.venue,
        'status', e.status,
        'participants', (SELECT count(*) FROM aureka_system.education_participants ep WHERE ep.event_id = e.id),
        'passed', (SELECT count(*) FROM aureka_system.education_assessments ea WHERE ea.event_id = e.id AND ea.passed IS TRUE)
    ) ORDER BY e.start_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_system.education_events e
     WHERE e.event_type = v_db_type
       AND (
           v_type NOT IN ('external', 'research')
           OR (v_type = 'research' AND (e.topic ILIKE '%Penelitian%' OR e.title ILIKE '%Penelitian%' OR e.title ILIKE '%Riset%'))
           OR (v_type = 'external' AND NOT (e.topic ILIKE '%Penelitian%' OR e.title ILIKE '%Penelitian%'))
       );

    IF v_type = 'iht' THEN
        -- R15 Komite Medik Pertemuan Ilmiah signals
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'record_date', q.record_date,
            'title', coalesce(q.core_data->'form_fields'->>'Topik', q.core_data->'form_fields'->>'Nama Dokter yang Diundang', 'Pertemuan Ilmiah R15'),
            'unit', 'Komite Medik (R15)'
        ) ORDER BY q.record_date DESC NULLS LAST), '[]'::jsonb)
          INTO v_signals
          FROM (SELECT record_date, core_data FROM aureka_quality.quality_records WHERE profile_year = v_year AND room_id = 15 AND archived_at IS NULL ORDER BY record_date DESC NULLS LAST LIMIT 25) q;
    ELSIF v_type IN ('orientation', 'research') THEN
        -- R30 Timkordik indicators 30.1 - 30.5
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'code', s.code, 'title', s.title, 'compliant', s.compliant, 'total', s.total
        ) ORDER BY s.code), '[]'::jsonb)
          INTO v_signals
          FROM (
              SELECT
                  p.code,
                  p.title,
                  count(r.id) FILTER (WHERE r.response_code = 1) AS compliant,
                  count(r.id) FILTER (WHERE r.response_code IN (1,2,3)) AS total
                FROM aureka_quality.indicator_profiles p
                LEFT JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
               WHERE p.profile_year = v_year AND p.room_id = 30 AND p.is_active
               GROUP BY p.id
          ) s;
    END IF;

    RETURN jsonb_build_object('status', 200, 'type', v_type, 'rows', v_rows, 'signals', v_signals);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_diklat_events_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_type text := lower(coalesce(NULLIF(btrim(p_payload->>'type'), ''), 'iht'));
    v_db_type text := CASE v_type WHEN 'iht' THEN 'in_house_training' WHEN 'orientation' THEN 'orientasi_mahasiswa' ELSE 'pelatihan_lainnya' END;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_topic text := coalesce(NULLIF(btrim(p_payload->>'topic'), ''), CASE WHEN v_type = 'research' THEN 'Penelitian Klinis' ELSE '' END);
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_title = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul kegiatan Diklat wajib diisi.'); END IF;

    INSERT INTO aureka_system.education_events (
        event_type, title, topic, organizer, start_at, venue, status, created_by
    ) VALUES (
        v_db_type, v_title, v_topic,
        coalesce(NULLIF(btrim(p_payload->>'organizer'), ''), 'Instalasi Diklat RSUD SSMA'),
        CASE WHEN (p_payload->>'start_at') ~ '^\d{4}-\d{2}-\d{2}' THEN (substr(p_payload->>'start_at',1,10))::timestamptz ELSE now() END,
        coalesce(NULLIF(btrim(p_payload->>'venue'), ''), NULLIF(btrim(p_payload->>'unit_name'), ''), 'Aula RSUD SSMA'),
        'published', ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Kegiatan Diklat berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_diklat_students_list(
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_reg jsonb;
    v_r30 jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', p.id,
        'full_name', p.full_name,
        'institution', p.institution,
        'profession_or_program', p.profession_or_program,
        'period_label', p.period_label,
        'status', p.status,
        'source', 'Register Diklat'
    ) ORDER BY p.created_at DESC), '[]'::jsonb)
      INTO v_reg
      FROM aureka_system.education_participants p
     WHERE p.participant_type = 'student';

    -- Auto-derived from Logbook R30 Timkordik
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', q.id,
        'full_name', btrim(q.core_data->'form_fields'->>'Nama Mahasiswa'),
        'institution', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Kampus'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Asal Institusi'), ''), '—'),
        'profession_or_program', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Profesi/Prodi'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Prodi'), ''), '—'),
        'stase', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Stase Terakhir'), ''), NULLIF(btrim(q.core_data->'form_fields'->>'Stase'), ''), '—'),
        'ci_name', coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'CI/Penanggung Jawab'), ''), '—'),
        'record_date', q.record_date,
        'source', 'Logbook R30 Timkordik'
    ) ORDER BY q.record_date DESC NULLS LAST), '[]'::jsonb)
      INTO v_r30
      FROM (
          SELECT id, record_date, core_data
            FROM aureka_quality.quality_records
           WHERE profile_year = v_year AND room_id = 30 AND archived_at IS NULL
             AND NULLIF(btrim(coalesce(core_data->'form_fields'->>'Nama Mahasiswa', '')), '') IS NOT NULL
           ORDER BY record_date DESC NULLS LAST
           LIMIT 200
      ) q;

    RETURN jsonb_build_object('status', 200, 'registered', v_reg, 'r30_students', v_r30);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_diklat_students_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_event_id uuid;
    v_name text := btrim(coalesce(p_payload->>'full_name', p_payload->>'title', ''));
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_name = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama peserta didik wajib diisi.'); END IF;

    SELECT id INTO v_event_id FROM aureka_system.education_events WHERE event_type = 'orientasi_mahasiswa' ORDER BY start_at DESC LIMIT 1;
    IF v_event_id IS NULL THEN
        INSERT INTO aureka_system.education_events (event_type, title, topic, organizer, start_at, venue, status, created_by)
        VALUES ('orientasi_mahasiswa', 'Program Orientasi & Praktikum Mahasiswa RSUD SSMA', 'Orientasi Klinis', 'Timkordik RSUD SSMA', now(), 'RSUD SSMA', 'published', ctx.actor_id)
        RETURNING id INTO v_event_id;
    END IF;

    INSERT INTO aureka_system.education_participants (
        event_id, participant_type, full_name, participant_code, institution, profession_or_program, period_label, orientation_notes, created_by
    ) VALUES (
        v_event_id, 'student', v_name,
        'MHS-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,8)),
        coalesce(NULLIF(btrim(p_payload->>'institution'), ''), NULLIF(btrim(p_payload->>'unit_name'), ''), 'Institusi Pendidikan'),
        coalesce(NULLIF(btrim(p_payload->>'profession_or_program'), ''), 'Mahasiswa Praktik'),
        coalesce(NULLIF(btrim(p_payload->>'period_label'), ''), to_char(CURRENT_DATE, 'YYYY')),
        coalesce(p_payload->>'notes', ''),
        ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Data peserta didik berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_diklat_certificates_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', c.id,
        'certificate_number', c.certificate_number,
        'recipient_name', ep.full_name,
        'event_title', ee.title,
        'issue_date', c.issue_date,
        'credit_points', c.credit_points,
        'verification_code', c.verification_code,
        'status', CASE WHEN c.revoked_at IS NULL THEN 'Aktif' ELSE 'Dicabut' END
    ) ORDER BY c.issue_date DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_system.education_certificates c
      JOIN aureka_system.education_events ee ON ee.id = c.event_id
      JOIN aureka_system.education_participants ep ON ep.id = c.participant_id;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

-- ============================================================================
-- 10. TATA KELOLA & REGULASI — SK, SPO, PROFIL (RS / MUTU / RISIKO)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_documents_list(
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
    v_type text := upper(coalesce(NULLIF(btrim(p_payload->>'type'), ''), 'SK'));
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', d.id,
        'document_code', d.document_code,
        'title', d.title,
        'document_type', d.document_type,
        'unit_name', coalesce(m.name, 'RSUD SSMA'),
        'effective_date', d.effective_date,
        'review_due_date', d.review_due_date,
        'current_version', d.current_version,
        'status', d.status,
        'description', d.description
    ) ORDER BY d.updated_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_system.controlled_documents d
      LEFT JOIN public.master_rooms m ON m.id = d.owner_room_id
     WHERE upper(d.document_type) = v_type;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_documents_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_code text := coalesce(NULLIF(btrim(p_payload->>'document_code'), ''), 'SK-' || to_char(CURRENT_DATE,'YYYY') || '-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,6)));
    v_dtype text := CASE WHEN upper(coalesce(p_payload->>'type', 'SK')) IN ('SK','SPO') THEN upper(p_payload->>'type') ELSE 'SK' END;
    v_room bigint;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_title = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul SK / dokumen wajib diisi.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'owner_room_id') ~ '^[0-9]+$' THEN (p_payload->>'owner_room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 1)
    );

    INSERT INTO aureka_system.controlled_documents (
        document_code, title, document_type, owner_room_id, description, effective_date, review_due_date, current_version, status, created_by, updated_by
    ) VALUES (
        v_code, v_title, v_dtype, v_room,
        coalesce(p_payload->>'description', p_payload->>'notes', ''),
        CASE WHEN (p_payload->>'effective_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'effective_date')::date ELSE CURRENT_DATE END,
        CASE WHEN (p_payload->>'review_due_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'review_due_date')::date ELSE CURRENT_DATE + 365 END,
        1,
        CASE WHEN (p_payload->>'status') IN ('draft','under_review','approved','published','retired','rejected') THEN p_payload->>'status' ELSE 'published' END,
        ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'document_code', v_code, 'message', 'Dokumen SK berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_spo_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'document_number', coalesce(s.document_number, '—'),
        'revision_number', s.revision_number,
        'title', s.title,
        'related_units', coalesce(s.related_units, ARRAY[]::text[]),
        'issue_date', s.issue_date,
        'status', s.status,
        'purpose', s.purpose,
        'reference_count', (SELECT count(*) FROM aureka_quality.spo_reference_history h WHERE h.sop_id = s.id AND h.withdrawn_at IS NULL)
    ) ORDER BY s.updated_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.standard_operating_procedures s;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_spo_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_units text[];
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF length(v_title) < 2 THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul SPO minimal 2 karakter.'); END IF;

    IF NULLIF(btrim(coalesce(p_payload->>'unit_name', '')), '') IS NOT NULL THEN
        v_units := ARRAY[btrim(p_payload->>'unit_name')];
    ELSE
        v_units := ARRAY['RSUD SSMA'];
    END IF;

    INSERT INTO aureka_quality.standard_operating_procedures (
        title, document_number, revision_number, issue_date, purpose, related_units, status, created_by, updated_by
    ) VALUES (
        left(v_title, 300),
        coalesce(NULLIF(btrim(p_payload->>'document_number'), ''), 'SPO/' || to_char(CURRENT_DATE,'YYYY') || '/' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,5))),
        coalesce(NULLIF(btrim(p_payload->>'revision_number'), ''), '00'),
        CASE WHEN (p_payload->>'issue_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'issue_date')::date ELSE CURRENT_DATE END,
        coalesce(p_payload->>'purpose', p_payload->>'notes', ''),
        v_units,
        CASE WHEN (p_payload->>'status') IN ('draft','pending_review','approved','archived') THEN p_payload->>'status' ELSE 'approved' END,
        ctx.actor_id, ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Dokumen SPO berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_profiles(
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
    v_tab text := lower(coalesce(NULLIF(btrim(p_payload->>'tab'), ''), 'rs'));
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_data jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_tab IN ('rs', 'profil-rs') THEN
        SELECT jsonb_build_object(
            'hospital_name', 'RSUD Sultan Syarif Mohamad Alkadrie Kota Pontianak',
            'hospital_class', 'Rumah Sakit Umum Daerah Kelas C · Akreditasi Paripurna',
            'total_units', (SELECT count(*) FROM public.master_rooms WHERE is_active),
            'total_staff', (SELECT count(*) FROM aureka_quality.staff_directory WHERE directory_status <> 'inactive'),
            'total_indicators', (SELECT count(*) FROM aureka_quality.indicator_profiles WHERE profile_year = v_year AND is_active),
            'units', coalesce((
                SELECT jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY sort_order, id)
                  FROM public.master_rooms WHERE is_active
            ), '[]'::jsonb)
        ) INTO v_data;
    ELSIF v_tab IN ('mutu', 'profil-mutu') THEN
        SELECT jsonb_build_object(
            'rows', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'id', p.id,
                    'code', p.code,
                    'title', p.title,
                    'room_id', p.room_id,
                    'room_name', coalesce(m.name, p.unit_name),
                    'bucket', aureka_quality.fn_indicator_bucket(p.indicator_type, p.category),
                    'domain', aureka_quality.fn_indicator_domain(p.indicator_type, p.category, p.title),
                    'indicator_type', coalesce(p.indicator_type, ''),
                    'target_text', coalesce(p.target_text, ''),
                    'numerator_definition', coalesce(p.numerator_definition, ''),
                    'denominator_definition', coalesce(p.denominator_definition, ''),
                    'measurement_grain', p.measurement_grain
                ) ORDER BY p.room_id, p.code)
                  FROM aureka_quality.indicator_profiles p
                  LEFT JOIN public.master_rooms m ON m.id = p.room_id
                 WHERE p.profile_year = v_year AND p.is_active
            ), '[]'::jsonb)
        ) INTO v_data;
    ELSE
        SELECT jsonb_build_object(
            'priority_risks', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'risk_code', risk_code, 'unit_name', unit_name, 'category', category,
                    'risk_event', risk_event, 'risk_score', risk_score, 'risk_level', risk_level, 'status', status
                ) ORDER BY risk_score DESC)
                  FROM (SELECT * FROM aureka_risk.risk_register ORDER BY risk_score DESC LIMIT 20) r
            ), '[]'::jsonb),
            'by_level', coalesce((
                SELECT jsonb_agg(jsonb_build_object('level', risk_level, 'count', cnt))
                  FROM (SELECT risk_level, count(*) AS cnt FROM aureka_risk.risk_register GROUP BY risk_level) g
            ), '[]'::jsonb)
        ) INTO v_data;
    END IF;

    RETURN jsonb_build_object('status', 200, 'tab', v_tab, 'profile_year', v_year, 'data', v_data);
END
$fn$;

-- ============================================================================
-- 11. DIREKSI & DEWAS — DISPOSISI, TINDAK LANJUT (RTL), EVALUASI RTL
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_exec_recommendations_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', r.id,
        'code', coalesce(r.code, 'DISP'),
        'source', r.source,
        'title', r.title,
        'description', r.description,
        'priority', r.priority,
        'given_by_name', coalesce(r.given_by_name, 'Pimpinan RS'),
        'issued_by_level', r.issued_by_level,
        'given_at', r.given_at,
        'status', r.status,
        'rtl_count', (SELECT count(*) FROM aureka_governance.actions a WHERE a.recommendation_id = r.id)
    ) ORDER BY r.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_governance.recommendations r;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_exec_recommendations_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_code text := coalesce(NULLIF(btrim(p_payload->>'code'), ''), 'DISP-' || to_char(CURRENT_DATE,'YYYY') || '-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,5)));
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF length(v_title) < 5 THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul disposisi minimal 5 karakter.'); END IF;

    INSERT INTO aureka_governance.recommendations (
        code, source, title, description, priority, given_by_name, issued_by_level, status, created_by
    ) VALUES (
        v_code,
        CASE WHEN (p_payload->>'source') IN ('ketua_pmkp','audit','risiko','insiden','program','lainnya') THEN p_payload->>'source' ELSE 'ketua_pmkp' END,
        v_title,
        coalesce(p_payload->>'description', p_payload->>'notes', ''),
        CASE WHEN (p_payload->>'priority') IN ('tinggi','sedang','rendah') THEN p_payload->>'priority' ELSE 'sedang' END,
        coalesce(NULLIF(btrim(p_payload->>'given_by_name'), ''), ctx.full_name),
        CASE WHEN (p_payload->>'issued_by_level') IN ('DEWAN_PENGAWAS','DIREKTUR','KETUA_PMKP','KABID') THEN p_payload->>'issued_by_level' ELSE 'DIREKTUR' END,
        'aktif', ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'code', v_code, 'message', 'Disposisi berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_exec_actions_list(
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
    v_rows jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', a.id,
        'title', a.title,
        'description', a.description,
        'responsible_level', a.responsible_level,
        'assigned_to_name', coalesce(a.assigned_to_name, '—'),
        'unit_name', coalesce(m.name, 'RSUD SSMA'),
        'due_date', a.due_date,
        'status', a.status,
        'improvement_method', a.improvement_method,
        'cycle_plan', a.cycle_plan,
        'cycle_do', a.cycle_do,
        'cycle_study_check', a.cycle_study_check,
        'cycle_act', a.cycle_act,
        'sources', coalesce((SELECT jsonb_agg(l.source_kind) FROM aureka_governance.action_source_links l WHERE l.action_id = a.id AND l.unlinked_at IS NULL), '[]'::jsonb),
        'created_at', a.created_at
    ) ORDER BY a.due_date ASC NULLS LAST, a.created_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_governance.actions a
      LEFT JOIN public.master_rooms m ON m.id = a.assigned_room_id;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_exec_actions_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_title text := btrim(coalesce(p_payload->>'title', ''));
    v_room bigint;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF length(v_title) < 5 THEN RETURN jsonb_build_object('status', 400, 'error', 'Judul tindak lanjut (RTL) minimal 5 karakter.'); END IF;

    v_room := aureka_worksheets._resolve_room_id(
        CASE WHEN (p_payload->>'assigned_room_id') ~ '^[0-9]+$' THEN (p_payload->>'assigned_room_id')::bigint ELSE NULL END,
        p_payload->>'unit_name',
        coalesce(ctx.primary_room_id, 1)
    );

    INSERT INTO aureka_governance.actions (
        title, description, responsible_level, assigned_to_name, assigned_room_id, due_date,
        status, improvement_method, cycle_plan, cycle_do, cycle_study_check, cycle_act, created_by
    ) VALUES (
        v_title,
        coalesce(p_payload->>'description', p_payload->>'notes', ''),
        CASE WHEN (p_payload->>'responsible_level') IN ('DEWAN_PENGAWAS','DIREKTUR','KABID','UNIT') THEN p_payload->>'responsible_level' ELSE 'UNIT' END,
        coalesce(NULLIF(btrim(p_payload->>'assigned_to_name'), ''), ctx.full_name),
        v_room,
        CASE WHEN (p_payload->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'due_date')::date ELSE CURRENT_DATE + 30 END,
        CASE WHEN (p_payload->>'status') IN ('terbuka','berjalan','selesai','terverifikasi','dibatalkan') THEN p_payload->>'status' ELSE 'terbuka' END,
        CASE WHEN (p_payload->>'improvement_method') = 'PDCA' THEN 'PDCA' ELSE 'PDSA' END,
        coalesce(p_payload->>'cycle_plan', p_payload->>'notes', ''),
        coalesce(p_payload->>'cycle_do', ''),
        coalesce(p_payload->>'cycle_study_check', ''),
        coalesce(p_payload->>'cycle_act', ''),
        ctx.actor_id
    ) RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Tindak Lanjut (RTL) berhasil disimpan ke Neon.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_exec_evaluations_list(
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
    v_rows jsonb;
    v_actions jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', e.id,
        'action_id', e.action_id,
        'action_title', a.title,
        'result', e.result,
        'decision', e.decision,
        'note', e.note,
        'evidence_url', coalesce(e.evidence_url, ''),
        'evaluator_name', coalesce(e.evaluator_name, 'Evaluator'),
        'evaluated_at', e.evaluated_at
    ) ORDER BY e.evaluated_at DESC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_governance.action_evaluations e
      JOIN aureka_governance.actions a ON a.id = e.action_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object('id', id, 'title', title, 'status', status) ORDER BY created_at DESC), '[]'::jsonb)
      INTO v_actions
      FROM aureka_governance.actions;

    RETURN jsonb_build_object('status', 200, 'rows', v_rows, 'actions', v_actions);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_exec_evaluations_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_action_id uuid := CASE WHEN (p_payload->>'action_id') ~ '^[0-9a-f-]{36}$' THEN (p_payload->>'action_id')::uuid ELSE NULL END;
    v_note text := btrim(coalesce(p_payload->>'note', p_payload->>'notes', ''));
    v_result text := CASE WHEN (p_payload->>'result') IN ('efektif','sebagian','tidak_efektif') THEN p_payload->>'result' ELSE 'efektif' END;
    v_decision text := CASE WHEN (p_payload->>'decision') IN ('ditutup','dilanjutkan') THEN p_payload->>'decision' ELSE 'dilanjutkan' END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_action_id IS NULL THEN
        SELECT id INTO v_action_id FROM aureka_governance.actions ORDER BY created_at DESC LIMIT 1;
    END IF;
    IF v_action_id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Belum ada Tindak Lanjut (RTL) yang dapat dievaluasi. Buat RTL terlebih dahulu.');
    END IF;
    IF length(v_note) < 10 THEN
        v_note := coalesce(NULLIF(v_note, '') || ' — ', '') || 'Evaluasi tindak lanjut tercatat melalui AUREKA.';
    END IF;

    INSERT INTO aureka_governance.action_evaluations (
        action_id, result, decision, note, evidence_url, evaluator_user_id, evaluator_name
    ) VALUES (
        v_action_id, v_result, v_decision, v_note,
        NULLIF(btrim(coalesce(p_payload->>'evidence_url', '')), ''),
        ctx.actor_id, ctx.full_name
    ) RETURNING id INTO v_id;

    IF v_decision = 'ditutup' THEN
        UPDATE aureka_governance.actions SET status = 'terverifikasi', updated_at = now() WHERE id = v_action_id;
    END IF;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Evaluasi Tindak Lanjut berhasil disimpan ke Neon.');
END
$fn$;

-- ============================================================================
-- 12. PENGATURAN — AKUN SAYA & KONFIGURASI SISTEM (3 ZONA)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_account_get(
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
    v_rooms jsonb;
    v_active_sessions bigint;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'room_id', m.id, 'name', m.name, 'is_primary', a.is_primary
    ) ORDER BY a.is_primary DESC, m.id), '[]'::jsonb)
      INTO v_rooms
      FROM aureka_system.user_room_assignments a
      JOIN public.master_rooms m ON m.id = a.room_id
     WHERE a.user_id = ctx.actor_id AND a.is_active;

    SELECT count(*) INTO v_active_sessions
      FROM aureka_auth.access_sessions
     WHERE user_id = ctx.actor_id AND revoked_at IS NULL AND expires_at > now();

    RETURN jsonb_build_object(
        'status', 200,
        'account', jsonb_build_object(
            'user_id', ctx.actor_id,
            'full_name', ctx.full_name,
            'email', ctx.email,
            'role_code', ctx.role_code,
            'primary_room_id', ctx.primary_room_id,
            'assigned_rooms', v_rooms,
            'active_sessions', v_active_sessions
        )
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_account_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_name text := btrim(coalesce(p_payload->>'full_name', ''));
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF length(v_name) < 2 OR length(v_name) > 120 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Nama lengkap harus antara 2 hingga 120 karakter.');
    END IF;

    UPDATE aureka_system.user_profiles
       SET full_name = v_name, updated_at = now()
     WHERE user_id = ctx.actor_id;

    RETURN jsonb_build_object('status', 200, 'full_name', v_name, 'message', 'Profil akun berhasil diperbarui di Neon.');
END
$fn$;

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
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'key', key, 'label', label, 'value', value, 'description', description, 'updated_at', updated_at
    ) ORDER BY key), '[]'::jsonb)
      INTO v_settings
      FROM aureka_governance.system_settings;

    SELECT coalesce(jsonb_agg(jsonb_build_object('code', code, 'name', name, 'is_active', is_active) ORDER BY code), '[]'::jsonb)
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

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_settings_system_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_key text := btrim(coalesce(p_payload->>'key', ''));
    v_label text := coalesce(NULLIF(btrim(p_payload->>'label'), ''), v_key);
    v_val jsonb := coalesce(p_payload->'value', '""'::jsonb);
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN RETURN '{"status":403}'::jsonb; END IF;
    IF v_key = '' OR length(v_key) > 80 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Kunci pengaturan tidak valid.');
    END IF;

    INSERT INTO aureka_governance.system_settings (key, value, label, description, updated_by, updated_at)
    VALUES (v_key, v_val, v_label, coalesce(p_payload->>'description', ''), ctx.actor_id, now())
    ON CONFLICT (key) DO UPDATE
       SET value = EXCLUDED.value,
           label = EXCLUDED.label,
           updated_by = ctx.actor_id,
           updated_at = now();

    INSERT INTO aureka_governance.audit_log (actor_user_id, actor_name, actor_role, action, object_type, object_id, detail)
    VALUES (ctx.actor_id, ctx.full_name, ctx.role_code, 'update_setting', 'system_settings', v_key, jsonb_build_object('value', v_val));

    RETURN jsonb_build_object('status', 200, 'key', v_key, 'message', 'Pengaturan sistem berhasil disimpan ke Neon.');
END
$fn$;

-- ============================================================================
-- 13. UNIFIED MODAL MUTATION ROUTER (FOR FormModalHost LIVE SAVES)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_workspaces_mutate(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_key text := lower(btrim(coalesce(p_payload->>'draft_key', '')));
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    CASE v_key
        WHEN 'ppk' THEN
            RETURN aureka_worksheets.rpc_clinical_ppk_save(p_hash, p_payload);
        WHEN 'audit-medis' THEN
            RETURN aureka_worksheets.rpc_clinical_audits_save(p_hash, p_payload || '{"type":"medical"}'::jsonb);
        WHEN 'audit-klinis' THEN
            RETURN aureka_worksheets.rpc_clinical_audits_save(p_hash, p_payload || '{"type":"clinical"}'::jsonb);
        WHEN 'audit-mortalitas' THEN
            RETURN aureka_worksheets.rpc_clinical_audits_save(p_hash, p_payload || '{"type":"death"}'::jsonb);
        WHEN 'oppe' THEN
            RETURN aureka_worksheets.rpc_clinical_oppe_save(p_hash, p_payload);
        WHEN 'fppe' THEN
            RETURN aureka_worksheets.rpc_clinical_fppe_save(p_hash, p_payload);
        WHEN 'secretariat-agenda' THEN
            RETURN aureka_worksheets.rpc_secretariat_meetings_save(p_hash, p_payload);
        WHEN 'secretariat-surat' THEN
            RETURN aureka_worksheets.rpc_secretariat_correspondence_save(p_hash, p_payload);
        WHEN 'safety-rca' THEN
            RETURN aureka_worksheets.rpc_safety_investigations_save(p_hash, p_payload);
        WHEN 'risk-register' THEN
            RETURN aureka_worksheets.rpc_risk_register_save(p_hash, p_payload);
        WHEN 'risk-mitigation' THEN
            RETURN aureka_worksheets.rpc_risk_mitigation_save(p_hash, p_payload);
        WHEN 'spm' THEN
            RETURN aureka_worksheets.rpc_ops_spm_save(p_hash, p_payload);
        WHEN 'staff-directory' THEN
            RETURN aureka_worksheets.rpc_ops_staff_save(p_hash, p_payload);
        WHEN 'staff-team' THEN
            RETURN aureka_worksheets.rpc_ops_staff_assignments_save(p_hash, p_payload);
        WHEN 'diklat-iht' THEN
            RETURN aureka_worksheets.rpc_diklat_events_save(p_hash, p_payload || '{"type":"iht"}'::jsonb);
        WHEN 'diklat-eksternal' THEN
            RETURN aureka_worksheets.rpc_diklat_events_save(p_hash, p_payload || '{"type":"external"}'::jsonb);
        WHEN 'diklat-students' THEN
            RETURN aureka_worksheets.rpc_diklat_students_save(p_hash, p_payload);
        WHEN 'diklat-orientation' THEN
            RETURN aureka_worksheets.rpc_diklat_events_save(p_hash, p_payload || '{"type":"orientation"}'::jsonb);
        WHEN 'diklat-research' THEN
            RETURN aureka_worksheets.rpc_diklat_events_save(p_hash, p_payload || '{"type":"research"}'::jsonb);
        WHEN 'regulasi-sk' THEN
            RETURN aureka_worksheets.rpc_gov_documents_save(p_hash, p_payload || '{"type":"SK"}'::jsonb);
        WHEN 'regulasi-spo' THEN
            RETURN aureka_worksheets.rpc_gov_spo_save(p_hash, p_payload);
        WHEN 'executive-disposisi' THEN
            RETURN aureka_worksheets.rpc_exec_recommendations_save(p_hash, p_payload);
        WHEN 'program-rtl' THEN
            RETURN aureka_worksheets.rpc_exec_actions_save(p_hash, p_payload);
        WHEN 'executive-rtl' THEN
            RETURN aureka_worksheets.rpc_exec_evaluations_save(p_hash, p_payload);
        ELSE
            RETURN jsonb_build_object('status', 400, 'error', 'Jenis formulir tidak dikenali: ' || v_key);
    END CASE;
END
$fn$;

-- ============================================================================
-- 14. LEAST-PRIVILEGE GRANTS (REVOKE PUBLIC, GRANT TO aureka_worksheet_runtime)
-- ============================================================================
DO $$
DECLARE
    fn text;
    fns text[] := ARRAY[
        'aureka_worksheets.rpc_dashboard_overview(text, jsonb)',
        'aureka_worksheets.rpc_dashboard_monitoring(text, jsonb)',
        'aureka_worksheets.rpc_quality_achievements(text, jsonb)',
        'aureka_worksheets.rpc_nara_chat(text, jsonb)',
        'aureka_worksheets.rpc_clinical_pathways_list(text, jsonb)',
        'aureka_worksheets.rpc_clinical_pathways_save(text, jsonb)',
        'aureka_worksheets.rpc_clinical_ppk_list(text, jsonb)',
        'aureka_worksheets.rpc_clinical_ppk_save(text, jsonb)',
        'aureka_worksheets.rpc_clinical_audits_list(text, jsonb)',
        'aureka_worksheets.rpc_clinical_audits_save(text, jsonb)',
        'aureka_worksheets.rpc_clinical_oppe_list(text, jsonb)',
        'aureka_worksheets.rpc_clinical_oppe_save(text, jsonb)',
        'aureka_worksheets.rpc_clinical_fppe_list(text, jsonb)',
        'aureka_worksheets.rpc_clinical_fppe_save(text, jsonb)',
        'aureka_worksheets.rpc_secretariat_meetings_list(text, jsonb)',
        'aureka_worksheets.rpc_secretariat_meetings_save(text, jsonb)',
        'aureka_worksheets.rpc_secretariat_correspondence_list(text, jsonb)',
        'aureka_worksheets.rpc_secretariat_correspondence_save(text, jsonb)',
        'aureka_worksheets.rpc_safety_skp_signals(text, jsonb)',
        'aureka_worksheets.rpc_safety_investigations_list(text, jsonb)',
        'aureka_worksheets.rpc_safety_investigations_save(text, jsonb)',
        'aureka_worksheets.rpc_risk_register_list(text, jsonb)',
        'aureka_worksheets.rpc_risk_register_save(text, jsonb)',
        'aureka_worksheets.rpc_risk_connections_list(text, jsonb)',
        'aureka_worksheets.rpc_risk_connections_link(text, jsonb)',
        'aureka_worksheets.rpc_risk_mitigation_list(text, jsonb)',
        'aureka_worksheets.rpc_risk_mitigation_save(text, jsonb)',
        'aureka_worksheets.rpc_ops_spm_list(text, jsonb)',
        'aureka_worksheets.rpc_ops_spm_save(text, jsonb)',
        'aureka_worksheets.rpc_ops_staff_list(text, jsonb)',
        'aureka_worksheets.rpc_ops_staff_save(text, jsonb)',
        'aureka_worksheets.rpc_ops_staff_assignments_list(text, jsonb)',
        'aureka_worksheets.rpc_ops_staff_assignments_save(text, jsonb)',
        'aureka_worksheets.rpc_diklat_events_list(text, jsonb)',
        'aureka_worksheets.rpc_diklat_events_save(text, jsonb)',
        'aureka_worksheets.rpc_diklat_students_list(text, jsonb)',
        'aureka_worksheets.rpc_diklat_students_save(text, jsonb)',
        'aureka_worksheets.rpc_diklat_certificates_list(text, jsonb)',
        'aureka_worksheets.rpc_gov_documents_list(text, jsonb)',
        'aureka_worksheets.rpc_gov_documents_save(text, jsonb)',
        'aureka_worksheets.rpc_gov_spo_list(text, jsonb)',
        'aureka_worksheets.rpc_gov_spo_save(text, jsonb)',
        'aureka_worksheets.rpc_gov_profiles(text, jsonb)',
        'aureka_worksheets.rpc_exec_recommendations_list(text, jsonb)',
        'aureka_worksheets.rpc_exec_recommendations_save(text, jsonb)',
        'aureka_worksheets.rpc_exec_actions_list(text, jsonb)',
        'aureka_worksheets.rpc_exec_actions_save(text, jsonb)',
        'aureka_worksheets.rpc_exec_evaluations_list(text, jsonb)',
        'aureka_worksheets.rpc_exec_evaluations_save(text, jsonb)',
        'aureka_worksheets.rpc_settings_account_get(text, jsonb)',
        'aureka_worksheets.rpc_settings_account_save(text, jsonb)',
        'aureka_worksheets.rpc_settings_system_get(text, jsonb)',
        'aureka_worksheets.rpc_settings_system_save(text, jsonb)',
        'aureka_worksheets.rpc_workspaces_mutate(text, jsonb)'
    ];
BEGIN
    FOREACH fn IN ARRAY fns LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END
$$;

REVOKE ALL ON FUNCTION aureka_worksheets._actor_context(text) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets._room_allowed(uuid, bigint, boolean, bigint) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets._resolve_room_id(bigint, text, bigint) FROM PUBLIC;
