-- Additive, idempotent migration for:
-- 1. Indeks Pasien 360° (canonical no_rm normalization, safe indexes, directory-360 & detail-360 RPCs)
-- 2. Komparasi Lintas Unit on Indikator Mutu (optional master attributes + dynamic cross-unit RPC)
-- Safety: 100% additive & idempotent; no DROP TABLE / DROP COLUMN / TRUNCATE.

CREATE OR REPLACE FUNCTION aureka_worksheets.fn_normalize_no_rm(p_raw text)
RETURNS text
LANGUAGE sql
IMMUTABLE
STRICT
SET search_path = pg_catalog
AS $$
    SELECT NULLIF(
        regexp_replace(
            upper(regexp_replace(btrim(p_raw), '\.0+$', '')),
            '[^A-Z0-9]+',
            '',
            'g'
        ),
        ''
    );
$$;

REVOKE ALL ON FUNCTION aureka_worksheets.fn_normalize_no_rm(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.fn_normalize_no_rm(text) TO aureka_worksheet_runtime;

-- Safe additive expression indexes for no_rm and patient_name lookups
CREATE INDEX IF NOT EXISTS idx_quality_records_norm_mrn
    ON aureka_quality.quality_records (
        aureka_worksheets.fn_normalize_no_rm(
            coalesce(
                NULLIF(btrim(core_data->'form_fields'->>'No. Rekam Medis'), ''),
                NULLIF(btrim(core_data->'form_fields'->>'No. RM'), ''),
                NULLIF(btrim(core_data->>'mrn'), ''),
                NULLIF(btrim(subject_json->>'mrn'), ''),
                NULLIF(btrim(subject_key), '')
            )
        )
    )
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_quality_records_patient_name_lower
    ON aureka_quality.quality_records (
        lower(
            coalesce(
                NULLIF(btrim(core_data->'form_fields'->>'Nama Pasien'), ''),
                NULLIF(btrim(core_data->>'patient_name'), ''),
                NULLIF(btrim(subject_json->>'patient_name'), '')
            )
        )
    )
    WHERE archived_at IS NULL;

DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
         WHERE table_schema = 'aureka_patient_safety'
           AND table_name = 'incidents'
           AND column_name = 'patient_mrn'
    ) THEN
        EXECUTE 'CREATE INDEX IF NOT EXISTS idx_safety_incidents_norm_mrn ON aureka_patient_safety.incidents (aureka_worksheets.fn_normalize_no_rm(patient_mrn))';
    END IF;
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
         WHERE table_schema = 'aureka_quality'
           AND table_name = 'clinical_pathway_audits'
           AND column_name = 'patient_mrn'
    ) THEN
        EXECUTE 'CREATE INDEX IF NOT EXISTS idx_cp_audits_norm_mrn ON aureka_quality.clinical_pathway_audits (aureka_worksheets.fn_normalize_no_rm(patient_mrn))';
    END IF;
END
$$;

-- Additive master indicator columns for Komparasi Lintas Unit (backward-compatible defaults)
ALTER TABLE aureka_quality.indicator_profiles
    ADD COLUMN IF NOT EXISTS tipe_nilai text NOT NULL DEFAULT 'persentase',
    ADD COLUMN IF NOT EXISTS arah_target text NOT NULL DEFAULT 'higher_is_better',
    ADD COLUMN IF NOT EXISTS satuan text NOT NULL DEFAULT '%';

CREATE INDEX IF NOT EXISTS idx_indicator_profiles_year_code_room
    ON aureka_quality.indicator_profiles (profile_year, code, room_id)
    WHERE is_active;

-- ============================================================================
-- RPC 1: Indeks Pasien 360° — Complete-Identity Deduplicated Directory
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_patients_directory_360(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    actor uuid;
    primary_room bigint;
    v_role text;
    manage boolean;
    v_year integer;
    v_room_id bigint;
    v_month integer;
    v_letter text;
    v_search text;
    v_filter text;
    v_sort text;
    v_limit integer;
    v_offset integer;
    v_total bigint;
    v_kpi jsonb;
    v_letters jsonb;
    v_rows jsonb;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN
        RETURN '{"status":401,"error":"unauthorized"}'::jsonb;
    END IF;

    SELECT i.uid, i.scope_room, r.code
      INTO actor, primary_room, v_role
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active;

    IF actor IS NULL THEN
        RETURN '{"status":401,"error":"unauthorized"}'::jsonb;
    END IF;

    IF NOT EXISTS (
        SELECT 1
          FROM aureka_governance.role_permissions g
         WHERE g.role_code = v_role
           AND g.permission = 'quality.read.aggregate'
           AND g.granted
    ) THEN
        RETURN '{"status":403,"error":"forbidden"}'::jsonb;
    END IF;

    v_year := coalesce((p_payload->>'profile_year')::integer, 2026);
    IF v_year NOT IN (2026, 2027) THEN
        RETURN '{"status":400,"error":"invalid_year"}'::jsonb;
    END IF;

    v_room_id := NULLIF(p_payload->>'room_id', '')::bigint;
    IF v_room_id IS NOT NULL AND v_room_id NOT BETWEEN 1 AND 38 THEN
        RETURN '{"status":400,"error":"invalid_room"}'::jsonb;
    END IF;

    v_month := NULLIF(p_payload->>'month', '')::integer;
    IF v_month IS NOT NULL AND v_month NOT BETWEEN 1 AND 12 THEN
        RETURN '{"status":400,"error":"invalid_month"}'::jsonb;
    END IF;

    manage := v_role IN ('ADMIN', 'PMKP', 'SUPER_ADMIN');
    IF NOT manage AND v_room_id IS NOT NULL AND NOT (
        v_room_id = primary_room
        OR EXISTS (
            SELECT 1
              FROM aureka_system.user_room_assignments a
             WHERE a.user_id = actor
               AND a.room_id = v_room_id
               AND a.is_active
        )
    ) THEN
        RETURN '{"status":403,"error":"forbidden_room"}'::jsonb;
    END IF;

    v_letter := upper(btrim(coalesce(p_payload->>'letter', '')));
    IF v_letter !~ '^[A-Z]$' THEN
        v_letter := '';
    END IF;

    v_search := btrim(coalesce(p_payload->>'search', ''));
    v_filter := lower(btrim(coalesce(p_payload->>'filter', 'all')));
    IF v_filter NOT IN ('all', 'ikp', 'readmisi', 'visite_deviasi', 'multi', 'mutu_high') THEN
        v_filter := 'all';
    END IF;

    v_sort := lower(btrim(coalesce(p_payload->>'sort', 'name_asc')));
    IF v_sort NOT IN ('name_asc', 'name_desc', 'ikp_desc', 'mutu_asc', 'episodes_desc') THEN
        v_sort := 'name_asc';
    END IF;

    v_limit := LEAST(GREATEST(coalesce((p_payload->>'limit')::integer, 25), 10), 50);
    v_offset := GREATEST(coalesce((p_payload->>'offset')::integer, 0), 0);

    WITH scoped AS (
        SELECT
            q.id,
            q.room_id,
            coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
            coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date) AS ep_date,
            q.period_start,
            q.period_end,
            q.updated_at,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'No. Rekam Medis'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'No. RM'), ''),
                NULLIF(btrim(q.core_data->>'mrn'), ''),
                NULLIF(btrim(q.subject_json->>'mrn'), '')
            ) AS rm_raw,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''),
                NULLIF(btrim(q.core_data->>'patient_name'), ''),
                NULLIF(btrim(q.subject_json->>'patient_name'), '')
            ) AS patient_name,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Usia'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Umur'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Tanggal Lahir'), ''),
                NULLIF(btrim(q.core_data->>'age'), ''),
                NULLIF(btrim(q.subject_json->>'age'), '')
            ) AS age_raw,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Jenis Kelamin'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'JK'), ''),
                NULLIF(btrim(q.core_data->>'gender'), ''),
                NULLIF(btrim(q.subject_json->>'gender'), '')
            ) AS gender_raw,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa Tegak'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa IGD'), ''),
                NULLIF(btrim(q.core_data->>'diagnosis'), ''),
                NULLIF(btrim(q.subject_json->>'diagnosis'), '')
            ) AS diagnosis,
            upper(coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Kode ICD-10'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'ICD-10'), ''),
                NULLIF(btrim(q.core_data->>'icd10'), ''),
                NULLIF(btrim(q.subject_json->>'icd10'), '')
            )) AS icd10,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Dokter'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'DPJP'), ''),
                NULLIF(btrim(q.core_data->>'dpjp'), ''),
                NULLIF(btrim(q.subject_json->>'dpjp'), '')
            ) AS dpjp,
            CASE
                WHEN btrim(coalesce(q.core_data->>'los', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->>'los'))::numeric BETWEEN 0 AND 365
                    THEN (btrim(q.core_data->>'los'))::numeric
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'LOS', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->'form_fields'->>'LOS'))::numeric BETWEEN 0 AND 365
                    THEN (btrim(q.core_data->'form_fields'->>'LOS'))::numeric
                WHEN q.period_start IS NOT NULL AND q.period_end IS NOT NULL
                     AND (q.period_end - q.period_start) BETWEEN 0 AND 365
                    THEN (q.period_end - q.period_start)::numeric
                ELSE NULL
            END AS los_days,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Jam Visite'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Waktu Visite'), ''),
                NULLIF(btrim(q.core_data->>'visite_time'), '')
            ) AS visite_time_raw
          FROM aureka_quality.quality_records q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
         WHERE q.profile_year = v_year
           AND q.archived_at IS NULL
           AND (
               q.status IN ('ready', 'validated', 'imported', 'submitted')
               OR (q.status = 'draft' AND q.entered_by = actor)
           )
           AND (v_room_id IS NULL OR q.room_id = v_room_id)
           AND (
               manage
               OR q.room_id = primary_room
               OR EXISTS (
                   SELECT 1
                     FROM aureka_system.user_room_assignments a
                    WHERE a.user_id = actor
                      AND a.room_id = q.room_id
                      AND a.is_active
               )
           )
           AND (
               v_month IS NULL
               OR EXTRACT(MONTH FROM coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date))::integer = v_month
           )
    ),
    valid_identity AS (
        SELECT
            s.*,
            aureka_worksheets.fn_normalize_no_rm(s.rm_raw) AS rm_norm
          FROM scoped s
         WHERE s.rm_raw IS NOT NULL
           AND btrim(s.rm_raw) NOT IN ('', '-', '—', '0', '00', '000', '0000', '000000', 'N/A', 'NULL', 'ANON', 'ANONIM')
           AND s.rm_raw !~* '^(excel-|dummy|test|anon)'
           AND length(coalesce(aureka_worksheets.fn_normalize_no_rm(s.rm_raw), '')) >= 3
           AND s.patient_name IS NOT NULL
           AND btrim(s.patient_name) NOT IN ('', '-', '—', 'N/A', 'NULL', 'ANON', 'ANONIM', 'PASIEN ANONIM', 'TIDAK DIKETAHUI')
           AND length(btrim(s.patient_name)) >= 2
    ),
    resp_agg AS (
        SELECT
            r.record_id,
            count(*) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (0, 1)) AS total_ind,
            count(*) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1) AS compliant_ind
          FROM aureka_quality.quality_record_responses r
          JOIN valid_identity v ON v.id = r.record_id
         GROUP BY r.record_id
    ),
    ordered AS (
        SELECT
            v.*,
            coalesce(ra.total_ind, 0) AS total_ind,
            coalesce(ra.compliant_ind, 0) AS compliant_ind,
            CASE
                WHEN v.visite_time_raw IS NOT NULL AND v.visite_time_raw ~ '^[0-2]?[0-9][:.,][0-5][0-9]'
                    THEN (split_part(regexp_replace(v.visite_time_raw, '[.,]', ':', 'g'), ':', 1)::integer * 60
                          + split_part(regexp_replace(v.visite_time_raw, '[.,]', ':', 'g'), ':', 2)::integer) <= 840
                ELSE NULL
            END AS visite_on_time,
            row_number() OVER (PARTITION BY v.rm_norm ORDER BY v.ep_date DESC NULLS LAST, v.updated_at DESC, v.id) AS rn_desc,
            lag(coalesce(v.period_end, v.ep_date)) OVER (PARTITION BY v.rm_norm ORDER BY v.ep_date ASC NULLS LAST, v.id) AS prev_end
          FROM valid_identity v
          LEFT JOIN resp_agg ra ON ra.record_id = v.id
    ),
    ikp_counts AS (
        SELECT
            aureka_worksheets.fn_normalize_no_rm(
                coalesce(inc.form_data->>'patient_mrn', inc.form_data->>'no_rm', inc.form_data->>'mrn', '')
            ) AS rm_norm,
            count(*)::bigint AS ikp_count
          FROM aureka_patient_safety.incidents inc
         WHERE coalesce(inc.form_data->>'patient_mrn', inc.form_data->>'no_rm', inc.form_data->>'mrn', '') <> ''
         GROUP BY 1
    ),
    grouped AS (
        SELECT
            o.rm_norm,
            max(regexp_replace(o.rm_raw, '\.0+$', '')) AS mrn_display,
            coalesce(max(o.patient_name) FILTER (WHERE o.rn_desc = 1), max(o.patient_name)) AS patient_name,
            coalesce(max(o.age_raw) FILTER (WHERE o.rn_desc = 1), max(o.age_raw)) AS age_label,
            coalesce(max(o.gender_raw) FILTER (WHERE o.rn_desc = 1), max(o.gender_raw)) AS gender,
            count(*)::bigint AS episode_count,
            count(DISTINCT o.room_id)::bigint AS unit_count,
            array_agg(DISTINCT o.room_name ORDER BY o.room_name) AS units,
            max(o.ep_date) AS last_date,
            coalesce(max(o.diagnosis) FILTER (WHERE o.rn_desc = 1), max(o.diagnosis)) AS latest_diagnosis,
            coalesce(max(o.icd10) FILTER (WHERE o.rn_desc = 1), max(o.icd10)) AS latest_icd10,
            coalesce(max(o.dpjp) FILTER (WHERE o.rn_desc = 1), max(o.dpjp)) AS latest_dpjp,
            round(avg(o.los_days), 1) AS avg_los,
            CASE
                WHEN sum(o.total_ind) > 0
                    THEN round((sum(o.compliant_ind)::numeric / sum(o.total_ind)::numeric) * 100.0, 1)
                ELSE NULL
            END AS compliance_pct,
            CASE
                WHEN count(o.visite_on_time) > 0
                    THEN round((count(*) FILTER (WHERE o.visite_on_time)::numeric / count(o.visite_on_time)::numeric) * 100.0, 1)
                ELSE NULL
            END AS visite_pct,
            coalesce(ic.ikp_count, 0)::bigint AS ikp_count,
            coalesce(
                bool_or(
                    o.prev_end IS NOT NULL
                    AND o.ep_date IS NOT NULL
                    AND (o.ep_date - o.prev_end) BETWEEN 1 AND 30
                ),
                false
            ) AS has_readmission_30d,
            upper(left(btrim(coalesce(max(o.patient_name) FILTER (WHERE o.rn_desc = 1), max(o.patient_name))), 1)) AS first_letter
          FROM ordered o
          LEFT JOIN ikp_counts ic ON ic.rm_norm = o.rm_norm
         GROUP BY o.rm_norm, ic.ikp_count
    ),
    kpi_calc AS (
        SELECT
            count(*)::bigint AS complete_patients,
            count(*) FILTER (WHERE ikp_count > 0)::bigint AS ever_ikp,
            count(*) FILTER (WHERE has_readmission_30d)::bigint AS readmission_30d,
            round(avg(compliance_pct), 1) AS avg_compliance
          FROM grouped
    ),
    letter_calc AS (
        SELECT coalesce(jsonb_object_agg(first_letter, cnt), '{}'::jsonb) AS letters
          FROM (
              SELECT first_letter, count(*)::bigint AS cnt
                FROM grouped
               WHERE first_letter ~ '^[A-Z]$'
               GROUP BY first_letter
          ) l
    ),
    filtered AS (
        SELECT g.*
          FROM grouped g
         WHERE (v_letter = '' OR g.first_letter = v_letter)
           AND (
               v_search = ''
               OR g.rm_norm ILIKE '%' || aureka_worksheets.fn_normalize_no_rm(v_search) || '%'
               OR coalesce(g.mrn_display, '') ILIKE '%' || v_search || '%'
               OR coalesce(g.patient_name, '') ILIKE '%' || v_search || '%'
               OR coalesce(g.latest_diagnosis, '') ILIKE '%' || v_search || '%'
               OR coalesce(g.latest_icd10, '') ILIKE '%' || v_search || '%'
               OR coalesce(g.latest_dpjp, '') ILIKE '%' || v_search || '%'
               OR array_to_string(g.units, ' ') ILIKE '%' || v_search || '%'
           )
           AND (
               v_filter = 'all'
               OR (v_filter = 'ikp' AND g.ikp_count > 0)
               OR (v_filter = 'readmisi' AND g.has_readmission_30d)
               OR (v_filter = 'visite_deviasi' AND g.visite_pct IS NOT NULL AND g.visite_pct < 90.0)
               OR (v_filter = 'multi' AND g.episode_count >= 2)
               OR (v_filter = 'mutu_high' AND g.compliance_pct IS NOT NULL AND g.compliance_pct >= 90.0)
           )
    ),
    paged AS (
        SELECT *
          FROM filtered
         ORDER BY
            CASE WHEN v_sort = 'name_asc' THEN lower(patient_name) END ASC,
            CASE WHEN v_sort = 'name_desc' THEN lower(patient_name) END DESC,
            CASE WHEN v_sort = 'ikp_desc' THEN ikp_count END DESC NULLS LAST,
            CASE WHEN v_sort = 'mutu_asc' THEN compliance_pct END ASC NULLS LAST,
            CASE WHEN v_sort = 'episodes_desc' THEN episode_count END DESC NULLS LAST,
            lower(patient_name) ASC,
            rm_norm ASC
         LIMIT v_limit
        OFFSET v_offset
    )
    SELECT
        (SELECT count(*)::bigint FROM filtered),
        (SELECT jsonb_build_object(
            'complete_patients', complete_patients,
            'ever_ikp', ever_ikp,
            'readmission_30d', readmission_30d,
            'avg_compliance', avg_compliance
        ) FROM kpi_calc),
        (SELECT letters FROM letter_calc),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'mrn_norm', p.rm_norm,
                'mrn', p.mrn_display,
                'patient_name', p.patient_name,
                'age_label', p.age_label,
                'gender', p.gender,
                'episode_count', p.episode_count,
                'unit_count', p.unit_count,
                'units', to_jsonb(p.units),
                'last_date', p.last_date,
                'latest_diagnosis', p.latest_diagnosis,
                'latest_icd10', p.latest_icd10,
                'latest_dpjp', p.latest_dpjp,
                'avg_los', p.avg_los,
                'compliance_pct', p.compliance_pct,
                'visite_pct', p.visite_pct,
                'ikp_count', p.ikp_count,
                'has_readmission_30d', p.has_readmission_30d
            ))
              FROM paged p
        ), '[]'::jsonb)
      INTO v_total, v_kpi, v_letters, v_rows;

    RETURN jsonb_build_object(
        'status', 200,
        'profile_year', v_year,
        'room_id', v_room_id,
        'month', v_month,
        'total', v_total,
        'limit', v_limit,
        'offset', v_offset,
        'kpi', coalesce(v_kpi, '{}'::jsonb),
        'letter_counts', coalesce(v_letters, '{}'::jsonb),
        'rows', coalesce(v_rows, '[]'::jsonb)
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_patients_directory_360(text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_patients_directory_360(text, jsonb) TO aureka_worksheet_runtime;

-- ============================================================================
-- RPC 2: Indeks Pasien 360° — Lazy-Loaded Patient Dossier Detail
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_patients_detail_360(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    actor uuid;
    primary_room bigint;
    v_role text;
    manage boolean;
    v_mrn_norm text;
    v_profile jsonb;
    v_timeline jsonb;
    v_room_quality jsonb;
    v_episode_trend jsonb;
    v_ikp_history jsonb;
    v_visite jsonb;
    v_nara_summary text;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN
        RETURN '{"status":401,"error":"unauthorized"}'::jsonb;
    END IF;

    SELECT i.uid, i.scope_room, r.code
      INTO actor, primary_room, v_role
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active;

    IF actor IS NULL THEN
        RETURN '{"status":401,"error":"unauthorized"}'::jsonb;
    END IF;

    IF NOT EXISTS (
        SELECT 1
          FROM aureka_governance.role_permissions g
         WHERE g.role_code = v_role
           AND g.permission = 'quality.read.aggregate'
           AND g.granted
    ) THEN
        RETURN '{"status":403,"error":"forbidden"}'::jsonb;
    END IF;

    v_mrn_norm := aureka_worksheets.fn_normalize_no_rm(coalesce(p_payload->>'no_rm', p_payload->>'mrn_norm', ''));
    IF v_mrn_norm IS NULL OR length(v_mrn_norm) < 3 THEN
        RETURN '{"status":400,"error":"invalid_mrn"}'::jsonb;
    END IF;

    manage := v_role IN ('ADMIN', 'PMKP', 'SUPER_ADMIN');

    WITH eps AS (
        SELECT
            q.id,
            q.room_id,
            coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
            coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date) AS ep_date,
            q.period_start,
            q.period_end,
            q.updated_at,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'No. Rekam Medis'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'No. RM'), ''),
                NULLIF(btrim(q.core_data->>'mrn'), ''),
                NULLIF(btrim(q.subject_json->>'mrn'), '')
            ) AS mrn_raw,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''),
                NULLIF(btrim(q.core_data->>'patient_name'), ''),
                NULLIF(btrim(q.subject_json->>'patient_name'), '')
            ) AS patient_name,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Usia'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Umur'), ''),
                NULLIF(btrim(q.core_data->>'age'), '')
            ) AS age_label,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Jenis Kelamin'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'JK'), ''),
                NULLIF(btrim(q.core_data->>'gender'), '')
            ) AS gender,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa Tegak'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Diagnosa'), ''),
                NULLIF(btrim(q.core_data->>'diagnosis'), '')
            ) AS diagnosis,
            upper(coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Kode ICD-10'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'ICD-10'), ''),
                NULLIF(btrim(q.core_data->>'icd10'), '')
            )) AS icd10,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Dokter'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'DPJP'), ''),
                NULLIF(btrim(q.core_data->>'dpjp'), '')
            ) AS dpjp,
            CASE
                WHEN btrim(coalesce(q.core_data->>'los', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                    THEN (btrim(q.core_data->>'los'))::numeric
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'LOS', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                    THEN (btrim(q.core_data->'form_fields'->>'LOS'))::numeric
                WHEN q.period_start IS NOT NULL AND q.period_end IS NOT NULL
                     AND (q.period_end - q.period_start) BETWEEN 0 AND 365
                    THEN (q.period_end - q.period_start)::numeric
                ELSE NULL
            END AS los_days,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Jam Visite'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Waktu Visite'), ''),
                NULLIF(btrim(q.core_data->>'visite_time'), '')
            ) AS visite_time_raw
          FROM aureka_quality.quality_records q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
         WHERE q.archived_at IS NULL
           AND aureka_worksheets.fn_normalize_no_rm(
               coalesce(
                   NULLIF(btrim(q.core_data->'form_fields'->>'No. Rekam Medis'), ''),
                   NULLIF(btrim(q.core_data->'form_fields'->>'No. RM'), ''),
                   NULLIF(btrim(q.core_data->>'mrn'), ''),
                   NULLIF(btrim(q.subject_json->>'mrn'), ''),
                   NULLIF(btrim(q.subject_key), '')
               )
           ) = v_mrn_norm
           AND (
               manage
               OR q.room_id = primary_room
               OR EXISTS (
                   SELECT 1
                     FROM aureka_system.user_room_assignments a
                    WHERE a.user_id = actor
                      AND a.room_id = q.room_id
                      AND a.is_active
               )
           )
    ),
    resp_per_ep AS (
        SELECT
            r.record_id,
            count(*) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (0, 1)) AS total_ind,
            count(*) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1) AS compliant_ind
          FROM aureka_quality.quality_record_responses r
          JOIN eps e ON e.id = r.record_id
         GROUP BY r.record_id
    ),
    ep_enriched AS (
        SELECT
            e.*,
            coalesce(rp.total_ind, 0) AS total_ind,
            coalesce(rp.compliant_ind, 0) AS compliant_ind,
            CASE
                WHEN coalesce(rp.total_ind, 0) > 0
                    THEN round((rp.compliant_ind::numeric / rp.total_ind::numeric) * 100.0, 1)
                ELSE NULL
            END AS ep_compliance_pct,
            CASE
                WHEN e.visite_time_raw IS NOT NULL AND e.visite_time_raw ~ '^[0-2]?[0-9][:.,][0-5][0-9]'
                    THEN (split_part(regexp_replace(e.visite_time_raw, '[.,]', ':', 'g'), ':', 1)::integer * 60
                          + split_part(regexp_replace(e.visite_time_raw, '[.,]', ':', 'g'), ':', 2)::integer) <= 840
                ELSE NULL
            END AS visite_on_time,
            lag(coalesce(e.period_end, e.ep_date)) OVER (ORDER BY e.ep_date ASC NULLS LAST, e.id) AS prev_end
          FROM eps e
          LEFT JOIN resp_per_ep rp ON rp.record_id = e.id
    ),
    ikp_rows AS (
        SELECT
            inc.id,
            coalesce(inc.incident_code, 'IKP-' || left(inc.id::text, 8)) AS code,
            coalesce(inc.incident_type, 'IKP') AS category,
            coalesce(inc.form_data->>'risk_grading', inc.form_data->>'grading', 'Hijau') AS risk_grading,
            coalesce(m.name, inc.unit_name, 'Unit ' || coalesce(inc.room_id::text, '-')) AS room_name,
            coalesce(inc.incident_date, inc.created_at::date) AS incident_date,
            coalesce(inc.form_data->>'chronology', inc.form_data->>'description', inc.summary, '') AS chronology,
            coalesce(inc.form_data->>'follow_up', inc.form_data->>'action_taken', '') AS follow_up
          FROM aureka_patient_safety.incidents inc
          LEFT JOIN public.master_rooms m ON m.id = inc.room_id
         WHERE aureka_worksheets.fn_normalize_no_rm(
                   coalesce(inc.form_data->>'patient_mrn', inc.form_data->>'no_rm', inc.form_data->>'mrn', '')
               ) = v_mrn_norm
           AND (
               manage
               OR inc.room_id = primary_room
               OR EXISTS (
                   SELECT 1
                     FROM aureka_system.user_room_assignments a
                    WHERE a.user_id = actor
                      AND a.room_id = inc.room_id
                      AND a.is_active
               )
           )
         ORDER BY coalesce(inc.incident_date, inc.created_at::date) DESC
    ),
    room_q AS (
        SELECT
            e.room_id,
            e.room_name,
            count(*)::bigint AS episode_count,
            round(avg(e.los_days), 1) AS avg_los,
            sum(e.compliant_ind)::bigint AS compliant_ind,
            sum(e.total_ind)::bigint AS total_ind,
            CASE
                WHEN sum(e.total_ind) > 0
                    THEN round((sum(e.compliant_ind)::numeric / sum(e.total_ind)::numeric) * 100.0, 1)
                ELSE NULL
            END AS compliance_pct
          FROM ep_enriched e
         GROUP BY e.room_id, e.room_name
         ORDER BY compliance_pct DESC NULLS LAST, e.room_name ASC
    ),
    timeline_union AS (
        SELECT
            e.ep_date AS event_date,
            e.room_name,
            'episode'::text AS event_type,
            CASE
                WHEN e.visite_on_time IS FALSE THEN 'yellow'
                WHEN e.ep_compliance_pct IS NOT NULL AND e.ep_compliance_pct < 85.0 THEN 'yellow'
                ELSE 'green'
            END AS status_color,
            coalesce(e.diagnosis, 'Kunjungan / Episode Perawatan') AS title,
            concat_ws(' · ',
                CASE WHEN e.icd10 IS NOT NULL AND e.icd10 <> '' THEN 'ICD-10: ' || e.icd10 END,
                CASE WHEN e.dpjp IS NOT NULL THEN 'DPJP: ' || e.dpjp END,
                CASE WHEN e.los_days IS NOT NULL THEN 'LOS ' || e.los_days::text || ' hari' END,
                CASE WHEN e.visite_on_time IS FALSE THEN 'Deviasi Visite >14.00 WIB (INM)' END,
                CASE WHEN e.ep_compliance_pct IS NOT NULL THEN 'Mutu ' || e.ep_compliance_pct::text || '%' END
            ) AS subtitle
          FROM ep_enriched e
        UNION ALL
        SELECT
            i.incident_date AS event_date,
            i.room_name,
            'ikp'::text AS event_type,
            'red'::text AS status_color,
            i.code || ' (' || i.category || ' · ' || i.risk_grading || ')' AS title,
            left(i.chronology, 180) AS subtitle
          FROM ikp_rows i
    )
    SELECT
        jsonb_build_object(
            'mrn_norm', v_mrn_norm,
            'mrn', coalesce((SELECT max(regexp_replace(mrn_raw, '\.0+$', '')) FROM ep_enriched), v_mrn_norm),
            'patient_name', coalesce((SELECT max(patient_name) FROM ep_enriched), 'Pasien'),
            'age_label', (SELECT max(age_label) FROM ep_enriched),
            'gender', (SELECT max(gender) FROM ep_enriched),
            'episode_count', (SELECT count(*)::bigint FROM ep_enriched),
            'avg_los', (SELECT round(avg(los_days), 1) FROM ep_enriched),
            'compliance_pct', (
                SELECT CASE WHEN sum(total_ind) > 0 THEN round((sum(compliant_ind)::numeric / sum(total_ind)::numeric) * 100.0, 1) ELSE NULL END
                  FROM ep_enriched
            ),
            'ikp_count', (SELECT count(*)::bigint FROM ikp_rows),
            'visite_pct', (
                SELECT CASE WHEN count(visite_on_time) > 0 THEN round((count(*) FILTER (WHERE visite_on_time)::numeric / count(visite_on_time)::numeric) * 100.0, 1) ELSE NULL END
                  FROM ep_enriched
            ),
            'has_readmission_30d', coalesce((
                SELECT bool_or(prev_end IS NOT NULL AND ep_date IS NOT NULL AND (ep_date - prev_end) BETWEEN 1 AND 30)
                  FROM ep_enriched
            ), false),
            'units', coalesce((SELECT jsonb_agg(DISTINCT room_name ORDER BY room_name) FROM ep_enriched), '[]'::jsonb)
        ),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'event_date', t.event_date,
                'room_name', t.room_name,
                'event_type', t.event_type,
                'status_color', t.status_color,
                'title', t.title,
                'subtitle', t.subtitle
            ) ORDER BY t.event_date DESC NULLS LAST)
              FROM timeline_union t
        ), '[]'::jsonb),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'room_id', r.room_id,
                'room_name', r.room_name,
                'episode_count', r.episode_count,
                'avg_los', r.avg_los,
                'compliant_ind', r.compliant_ind,
                'total_ind', r.total_ind,
                'compliance_pct', r.compliance_pct
            ))
              FROM room_q r
        ), '[]'::jsonb),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'event_date', e.ep_date,
                'room_name', e.room_name,
                'los_days', e.los_days,
                'compliance_pct', e.ep_compliance_pct
            ) ORDER BY e.ep_date ASC NULLS LAST)
              FROM ep_enriched e
        ), '[]'::jsonb),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'code', i.code,
                'category', i.category,
                'risk_grading', i.risk_grading,
                'room_name', i.room_name,
                'incident_date', i.incident_date,
                'chronology', i.chronology,
                'follow_up', i.follow_up
            ))
              FROM ikp_rows i
        ), '[]'::jsonb),
        jsonb_build_object(
            'compliance_pct', (
                SELECT CASE WHEN count(visite_on_time) > 0 THEN round((count(*) FILTER (WHERE visite_on_time)::numeric / count(visite_on_time)::numeric) * 100.0, 1) ELSE NULL END
                  FROM ep_enriched
            ),
            'on_time_count', (SELECT count(*) FILTER (WHERE visite_on_time IS TRUE)::bigint FROM ep_enriched),
            'late_count', (SELECT count(*) FILTER (WHERE visite_on_time IS FALSE)::bigint FROM ep_enriched),
            'logs', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'date', e.ep_date,
                    'room_name', e.room_name,
                    'dpjp', e.dpjp,
                    'visite_time', e.visite_time_raw,
                    'on_time', e.visite_on_time
                ) ORDER BY e.ep_date DESC NULLS LAST)
                  FROM ep_enriched e
                 WHERE e.visite_time_raw IS NOT NULL
            ), '[]'::jsonb)
        )
      INTO v_profile, v_timeline, v_room_quality, v_episode_trend, v_ikp_history, v_visite;

    v_nara_summary := format(
        'Ringkasan Klinis 360° (No. RM %s): %s episode tercatat across %s unit. Rerata kepatuhan mutu %s%%, rerata LOS %s hari, riwayat IKP tercatat: %s insiden (deviasi visite INM dipisahkan dari IKP). Kepatuhan visite DPJP ≤14.00 WIB: %s%%.',
        coalesce(v_profile->>'mrn', v_mrn_norm),
        coalesce(v_profile->>'episode_count', '0'),
        coalesce(jsonb_array_length(v_profile->'units')::text, '0'),
        coalesce(v_profile->>'compliance_pct', '-'),
        coalesce(v_profile->>'avg_los', '-'),
        coalesce(v_profile->>'ikp_count', '0'),
        coalesce(v_profile->>'visite_pct', '-')
    );

    RETURN jsonb_build_object(
        'status', 200,
        'profile', v_profile,
        'timeline', v_timeline,
        'room_quality', v_room_quality,
        'episode_trend', v_episode_trend,
        'ikp_history', v_ikp_history,
        'visite_summary', v_visite,
        'nara_summary', v_nara_summary
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_patients_detail_360(text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_patients_detail_360(text, jsonb) TO aureka_worksheet_runtime;

-- ============================================================================
-- RPC 3: Indikator Mutu — Komparasi Lintas Unit (Dynamic >= 2 Units Detection)
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_quality_cross_unit_comparison(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    actor uuid;
    v_role text;
    v_year integer;
    v_month integer;
    v_selected_code text;
    v_indicators jsonb;
    v_selected_meta jsonb;
    v_kpi jsonb;
    v_units jsonb;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN
        RETURN '{"status":401,"error":"unauthorized"}'::jsonb;
    END IF;

    SELECT i.uid, r.code
      INTO actor, v_role
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active;

    IF actor IS NULL THEN
        RETURN '{"status":401,"error":"unauthorized"}'::jsonb;
    END IF;

    IF NOT EXISTS (
        SELECT 1
          FROM aureka_governance.role_permissions g
         WHERE g.role_code = v_role
           AND g.permission = 'quality.read.aggregate'
           AND g.granted
    ) THEN
        RETURN '{"status":403,"error":"forbidden"}'::jsonb;
    END IF;

    v_year := coalesce((p_payload->>'profile_year')::integer, 2026);
    IF v_year NOT IN (2026, 2027) THEN
        RETURN '{"status":400,"error":"invalid_year"}'::jsonb;
    END IF;

    v_month := NULLIF(p_payload->>'month', '')::integer;
    IF v_month IS NOT NULL AND v_month NOT BETWEEN 1 AND 12 THEN
        RETURN '{"status":400,"error":"invalid_month"}'::jsonb;
    END IF;

    v_selected_code := btrim(coalesce(p_payload->>'canonical_code', ''));

    WITH shared_master AS (
        SELECT
            upper(btrim(p.code)) AS canonical_code,
            min(p.title) AS title,
            count(DISTINCT p.room_id)::bigint AS unit_count,
            coalesce(max(p.tipe_nilai), 'persentase') AS tipe_nilai,
            coalesce(max(p.arah_target), 'higher_is_better') AS arah_target,
            coalesce(max(p.satuan), coalesce(max(p.unit_of_measure), '%')) AS satuan,
            max(p.target_value) AS target_value,
            max(p.target_operator) AS target_operator
          FROM aureka_quality.indicator_profiles p
         WHERE p.profile_year = v_year
           AND p.is_active
           AND p.code IS NOT NULL
           AND btrim(p.code) <> ''
         GROUP BY upper(btrim(p.code))
        HAVING count(DISTINCT p.room_id) >= 2
         ORDER BY count(DISTINCT p.room_id) DESC, min(p.title) ASC
    )
    SELECT
        coalesce(jsonb_agg(jsonb_build_object(
            'canonical_code', s.canonical_code,
            'title', s.title,
            'unit_count', s.unit_count,
            'tipe_nilai', s.tipe_nilai,
            'arah_target', s.arah_target,
            'satuan', s.satuan,
            'target_value', s.target_value,
            'target_operator', s.target_operator
        )), '[]'::jsonb),
        (
            SELECT jsonb_build_object(
                'canonical_code', s2.canonical_code,
                'title', s2.title,
                'unit_count', s2.unit_count,
                'tipe_nilai', s2.tipe_nilai,
                'arah_target', s2.arah_target,
                'satuan', s2.satuan,
                'target_value', s2.target_value,
                'target_operator', s2.target_operator
            )
              FROM shared_master s2
             WHERE (v_selected_code <> '' AND s2.canonical_code = upper(v_selected_code))
                OR v_selected_code = ''
             ORDER BY CASE WHEN s2.canonical_code = upper(v_selected_code) THEN 0 ELSE 1 END
             LIMIT 1
        )
      INTO v_indicators, v_selected_meta
      FROM shared_master s;

    IF v_selected_meta IS NULL THEN
        RETURN jsonb_build_object(
            'status', 200,
            'profile_year', v_year,
            'month', v_month,
            'indicators', '[]'::jsonb,
            'selected', NULL,
            'kpi', '{}'::jsonb,
            'units', '[]'::jsonb
        );
    END IF;

    v_selected_code := v_selected_meta->>'canonical_code';

    WITH target_profiles AS (
        SELECT
            p.id AS indicator_id,
            p.room_id,
            coalesce(m.name, p.unit_name, 'Unit ' || p.room_id::text) AS room_name,
            p.target_value,
            p.target_operator,
            p.tipe_nilai,
            p.arah_target
          FROM aureka_quality.indicator_profiles p
          LEFT JOIN public.master_rooms m ON m.id = p.room_id
         WHERE p.profile_year = v_year
           AND p.is_active
           AND upper(btrim(p.code)) = v_selected_code
    ),
    cur_agg AS (
        SELECT
            tp.room_id,
            tp.room_name,
            max(tp.target_value) AS target_value,
            max(tp.arah_target) AS arah_target,
            max(tp.tipe_nilai) AS tipe_nilai,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1)::bigint AS numerator,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (0, 1))::bigint AS denominator
          FROM target_profiles tp
          LEFT JOIN aureka_quality.quality_record_responses r ON r.indicator_id = tp.indicator_id
          LEFT JOIN aureka_quality.quality_records q
            ON q.id = r.record_id
           AND q.archived_at IS NULL
           AND q.profile_year = v_year
           AND (
               v_month IS NULL
               OR EXTRACT(MONTH FROM coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date))::integer = v_month
           )
         WHERE q.id IS NOT NULL OR r.id IS NULL
         GROUP BY tp.room_id, tp.room_name
    ),
    prev_agg AS (
        SELECT
            tp.room_id,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1)::bigint AS numerator,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (0, 1))::bigint AS denominator
          FROM target_profiles tp
          JOIN aureka_quality.quality_record_responses r ON r.indicator_id = tp.indicator_id
          JOIN aureka_quality.quality_records q
            ON q.id = r.record_id
           AND q.archived_at IS NULL
           AND q.profile_year = v_year
           AND v_month IS NOT NULL
           AND v_month > 1
           AND EXTRACT(MONTH FROM coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date))::integer = (v_month - 1)
         GROUP BY tp.room_id
    ),
    scored AS (
        SELECT
            c.room_id,
            c.room_name,
            c.numerator,
            c.denominator,
            c.target_value,
            c.arah_target,
            c.tipe_nilai,
            CASE
                WHEN c.tipe_nilai = 'jumlah' THEN c.numerator::numeric
                WHEN c.denominator > 0 THEN round((c.numerator::numeric / c.denominator::numeric) * 100.0, 1)
                ELSE NULL
            END AS achievement,
            CASE
                WHEN p.denominator > 0 AND c.tipe_nilai <> 'jumlah'
                    THEN round((p.numerator::numeric / p.denominator::numeric) * 100.0, 1)
                WHEN p.numerator IS NOT NULL AND c.tipe_nilai = 'jumlah'
                    THEN p.numerator::numeric
                ELSE NULL
            END AS prev_achievement
          FROM cur_agg c
          LEFT JOIN prev_agg p ON p.room_id = c.room_id
    ),
    ranked AS (
        SELECT
            s.*,
            CASE
                WHEN s.achievement IS NULL OR s.target_value IS NULL OR s.arah_target = 'monitoring' THEN NULL
                WHEN s.arah_target = 'lower_is_better' THEN s.achievement <= s.target_value
                ELSE s.achievement >= s.target_value
            END AS meets_target,
            CASE
                WHEN s.achievement IS NOT NULL AND s.prev_achievement IS NOT NULL
                    THEN round(s.achievement - s.prev_achievement, 1)
                ELSE NULL
            END AS delta
          FROM scored s
         ORDER BY
            CASE WHEN s.arah_target = 'lower_is_better' THEN s.achievement END ASC NULLS LAST,
            CASE WHEN s.arah_target <> 'lower_is_better' THEN s.achievement END DESC NULLS LAST,
            s.room_name ASC
    )
    SELECT
        jsonb_build_object(
            'hospital_value', (
                SELECT CASE
                    WHEN max(tipe_nilai) = 'jumlah' THEN sum(numerator)::numeric
                    WHEN sum(denominator) > 0 THEN round((sum(numerator)::numeric / sum(denominator)::numeric) * 100.0, 1)
                    ELSE NULL
                END FROM ranked
            ),
            'highest_unit', (SELECT room_name FROM ranked WHERE achievement IS NOT NULL ORDER BY achievement DESC LIMIT 1),
            'highest_value', (SELECT achievement FROM ranked WHERE achievement IS NOT NULL ORDER BY achievement DESC LIMIT 1),
            'lowest_unit', (SELECT room_name FROM ranked WHERE achievement IS NOT NULL ORDER BY achievement ASC LIMIT 1),
            'lowest_value', (SELECT achievement FROM ranked WHERE achievement IS NOT NULL ORDER BY achievement ASC LIMIT 1),
            'below_target_count', (SELECT count(*) FILTER (WHERE meets_target IS FALSE)::bigint FROM ranked)
        ),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'room_id', r.room_id,
                'room_name', r.room_name,
                'numerator', r.numerator,
                'denominator', r.denominator,
                'achievement', r.achievement,
                'target_value', r.target_value,
                'meets_target', r.meets_target,
                'prev_achievement', r.prev_achievement,
                'delta', r.delta
            ))
              FROM ranked r
        ), '[]'::jsonb)
      INTO v_kpi, v_units;

    RETURN jsonb_build_object(
        'status', 200,
        'profile_year', v_year,
        'month', v_month,
        'indicators', v_indicators,
        'selected', v_selected_meta,
        'kpi', coalesce(v_kpi, '{}'::jsonb),
        'units', coalesce(v_units, '[]'::jsonb)
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_quality_cross_unit_comparison(text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_quality_cross_unit_comparison(text, jsonb) TO aureka_worksheet_runtime;
