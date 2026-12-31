-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0015: WP-1 Full SQL Fixes
-- 1. Helper fn_extract_ff & fn_parse_date_safe
-- 2. Pola Perawatan RPCs reading core_data->'form_fields'
-- 3. rpc_quality_cross_unit_comparison grouping by normalized title (>=2 units)
-- 4. rpc_quality_achievements supporting raw_value numerator/denominator (5.4 etc.)
-- 5. rpc_ops_staff_list pagination (limit/offset/search/total)
-- 100% additive & idempotent. Zero DROP TABLE/COLUMN.
-- ============================================================================

BEGIN;

-- ----------------------------------------------------------------------------
-- 0. Internal Helpers
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.fn_extract_ff(
    p_core jsonb,
    p_keys text[]
) RETURNS text
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    k text;
    v text;
BEGIN
    IF p_core IS NULL OR p_keys IS NULL THEN
        RETURN NULL;
    END IF;
    -- Priority 1: core_data->'form_fields'->>k
    IF p_core ? 'form_fields' AND jsonb_typeof(p_core->'form_fields') = 'object' THEN
        FOREACH k IN ARRAY p_keys LOOP
            v := NULLIF(btrim(p_core->'form_fields'->>k), '');
            IF v IS NOT NULL THEN
                RETURN v;
            END IF;
        END LOOP;
    END IF;
    -- Priority 2: top-level core_data->>k
    FOREACH k IN ARRAY p_keys LOOP
        v := NULLIF(btrim(p_core->>k), '');
        IF v IS NOT NULL THEN
            RETURN v;
        END IF;
    END LOOP;
    RETURN NULL;
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.fn_parse_date_safe(p_raw text)
RETURNS date
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    s text := btrim(coalesce(p_raw, ''));
BEGIN
    IF s = '' THEN RETURN NULL; END IF;
    -- ISO YYYY-MM-DD (or timestamp)
    IF s ~ '^\d{4}-\d{2}-\d{2}' THEN
        RETURN substr(s, 1, 10)::date;
    END IF;
    -- DD/MM/YYYY
    IF s ~ '^\d{1,2}/\d{1,2}/\d{4}' THEN
        RETURN to_date(substring(s FROM '^\d{1,2}/\d{1,2}/\d{4}'), 'DD/MM/YYYY');
    END IF;
    -- DD-MM-YYYY
    IF s ~ '^\d{1,2}-\d{1,2}-\d{4}' THEN
        RETURN to_date(substring(s FROM '^\d{1,2}-\d{1,2}-\d{4}'), 'DD-MM-YYYY');
    END IF;
    RETURN NULL;
EXCEPTION WHEN OTHERS THEN
    RETURN NULL;
END
$fn$;

-- Normalize indicator_type formatting ((INM) -> INM, (IMP-RS) -> IMP-RS, (IMP-Unit) -> IMP-Unit)
UPDATE aureka_quality.indicator_profiles
   SET indicator_type = regexp_replace(indicator_type, '^\((INM|IMP-RS|IMP-Unit)\)\s*', '\1 ')
 WHERE profile_year IN (2026, 2027)
   AND indicator_type ~ '^\((INM|IMP-RS|IMP-Unit)\)';

-- ----------------------------------------------------------------------------
-- 1. RPC: Diagnosis (ICD-10) Full Analytics — reads form_fields
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_diagnosis(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH base AS (
        SELECT
            qr.id,
            qr.room_id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY[
                    'Diagnosa Tegak','Diagnosa Operasi','Diagnosa','Diagnosis penyakit',
                    'Diagnosis Penyakit','Diagnosa IGD','Dx','Diagnosa Pasien','diagnosis','diagnosa'
                ]),
                NULLIF(btrim(qr.subject_json->>'diagnosis'), ''),
                NULLIF(btrim(qr.subject_json->>'diagnosa'), ''),
                ''
            ) AS raw_diag,
            upper(coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Kode ICD-10','ICD-10','ICD 10','icd10']),
                NULLIF(btrim(qr.subject_json->>'icd10'), ''),
                ''
            )) AS raw_icd,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY[
                    'DPJP','DPJP Utama','Dokter Umum','Dokter','Dokter Pengirim','Nama Dokter','dpjp'
                ]),
                NULLIF(btrim(qr.subject_json->>'dpjp'), ''),
                ''
            ) AS dpjp,
            coalesce(
                aureka_quality.fn_norm_los(qr.core_data),
                CASE
                    WHEN aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang'])) IS NOT NULL
                     AND coalesce(aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk'])), qr.record_date) IS NOT NULL
                     AND (aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang']))
                          - coalesce(aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk'])), qr.record_date)) BETWEEN 0 AND 365
                    THEN (aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang']))
                          - coalesce(aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk'])), qr.record_date))::numeric
                    WHEN qr.period_start IS NOT NULL AND qr.period_end IS NOT NULL AND (qr.period_end - qr.period_start) BETWEEN 0 AND 365
                    THEN (qr.period_end - qr.period_start)::numeric
                    ELSE NULL
                END
            ) AS los_days
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    filtered AS (
        SELECT * FROM base WHERE raw_diag <> '' OR raw_icd <> ''
    ),
    normalized AS (
        SELECT
            b.*,
            lower(regexp_replace(coalesce(b.raw_diag, ''), '[^a-zA-Z0-9\s]', ' ', 'g')) AS norm_diag,
            coalesce(
                NULLIF((regexp_match(b.raw_icd, '([A-Z][0-9]{2}(?:\.[0-9A-Z]{1,2})?)'))[1], ''),
                NULLIF((regexp_match(upper(b.raw_diag), '\m([A-Z][0-9]{2}(?:\.[0-9A-Z]{1,2})?)\M'))[1], '')
            ) AS explicit_code
        FROM filtered b
    ),
    matched AS (
        SELECT
            n.id,
            n.room_name,
            n.dpjp,
            n.raw_diag,
            n.los_days,
            coalesce(mc_exp.code, syn.icd10_code, fz.code) AS resolved_code,
            coalesce(mc_exp.group_3digit, mc_syn.group_3digit, fz.group_3digit) AS group_3digit,
            coalesce(mc_exp.chapter_code, mc_syn.chapter_code, fz.chapter_code) AS chapter_code,
            coalesce(mc_exp.chapter_name_id, mc_syn.chapter_name_id, fz.chapter_name_id) AS chapter_name_id,
            coalesce(mc_exp.name_id, mc_syn.name_id, fz.name_id) AS name_id,
            coalesce(
                CASE
                    WHEN n.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                    WHEN n.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                    WHEN n.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                    WHEN n.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                    WHEN n.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                    WHEN n.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                    WHEN n.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                    WHEN n.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                    WHEN n.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                    WHEN n.dpjp ~* 'Sp\.U' THEN 'SMF Urologi'
                    WHEN n.dpjp ~* 'Sp\.M' THEN 'SMF Ilmu Penyakit Mata'
                    WHEN n.dpjp ~* 'Sp\.THT' THEN 'SMF THT-KL'
                    WHEN n.dpjp ~* 'Sp\.(KK|DV)' THEN 'SMF Kulit & Kelamin'
                    WHEN n.dpjp ~* 'Sp\.KJ' THEN 'SMF Kedokteran Jiwa (Psikiatri)'
                    ELSE NULL
                END,
                mc_exp.default_smf,
                mc_syn.default_smf,
                fz.default_smf,
                'Umum / Lintas SMF'
            ) AS smf
        FROM normalized n
        LEFT JOIN LATERAL (
            SELECT m.*
            FROM aureka_quality.icd10_master_codes m
            WHERE n.explicit_code IS NOT NULL
              AND (m.code = n.explicit_code OR m.group_3digit = left(n.explicit_code, 3))
            ORDER BY (m.code = n.explicit_code) DESC, m.code ASC
            LIMIT 1
        ) mc_exp ON TRUE
        LEFT JOIN LATERAL (
            SELECT r.icd10_code
            FROM aureka_quality.icd10_synonym_rules r
            WHERE mc_exp.code IS NULL
              AND r.is_active = TRUE
              AND n.norm_diag <> ''
              AND position(lower(r.pattern) IN n.norm_diag) > 0
            ORDER BY r.priority DESC, length(r.pattern) DESC
            LIMIT 1
        ) syn ON TRUE
        LEFT JOIN aureka_quality.icd10_master_codes mc_syn ON mc_syn.code = syn.icd10_code
        LEFT JOIN LATERAL (
            SELECT m.code, m.group_3digit, m.chapter_code, m.chapter_name_id, m.name_id, m.default_smf
            FROM aureka_quality.icd10_master_codes m
            WHERE mc_exp.code IS NULL
              AND syn.icd10_code IS NULL
              AND length(btrim(n.norm_diag)) >= 4
              AND extensions.similarity(lower(m.name_id), btrim(n.norm_diag)) >= 0.45
            ORDER BY extensions.similarity(lower(m.name_id), btrim(n.norm_diag)) DESC
            LIMIT 1
        ) fz ON TRUE
    ),
    totals AS (
        SELECT
            count(*)::INT AS total_episodes,
            count(*) FILTER (WHERE resolved_code IS NOT NULL)::INT AS mapped_episodes,
            count(*) FILTER (WHERE resolved_code IS NULL)::INT AS unmapped_episodes
        FROM matched
    ),
    mapped_agg AS (
        SELECT
            m.resolved_code AS code,
            m.group_3digit,
            m.chapter_code,
            m.chapter_name_id,
            m.name_id,
            mode() WITHIN GROUP (ORDER BY m.smf) AS smf,
            count(*)::INT AS episodes,
            round(coalesce(avg(m.los_days), 0)::numeric, 2) AS avg_los_days,
            (array_agg(DISTINCT NULLIF(m.raw_diag, '')) FILTER (WHERE NULLIF(m.raw_diag, '') IS NOT NULL))[1:6] AS raw_variants
        FROM matched m
        WHERE m.resolved_code IS NOT NULL
        GROUP BY 1, 2, 3, 4, 5
        ORDER BY episodes DESC, code ASC
    ),
    smf_codes AS (
        SELECT
            m.smf,
            m.resolved_code AS code,
            m.name_id,
            count(*)::INT AS episodes,
            round(coalesce(avg(m.los_days), 0)::numeric, 2) AS avg_los_days,
            row_number() OVER (PARTITION BY m.smf ORDER BY count(*) DESC, m.resolved_code ASC) AS rn
        FROM matched m
        WHERE m.resolved_code IS NOT NULL
        GROUP BY 1, 2, 3
    ),
    by_smf AS (
        SELECT
            sc.smf,
            sum(sc.episodes)::INT AS total_episodes,
            jsonb_agg(
                jsonb_build_object(
                    'code', sc.code,
                    'name_id', sc.name_id,
                    'episodes', sc.episodes,
                    'avg_los_days', sc.avg_los_days
                ) ORDER BY sc.episodes DESC
            ) FILTER (WHERE sc.rn <= 10) AS top_codes
        FROM smf_codes sc
        GROUP BY sc.smf
        ORDER BY total_episodes DESC
    ),
    unmapped_agg AS (
        SELECT
            coalesce(NULLIF(m.raw_diag, ''), '(Kosong)') AS raw_text,
            mode() WITHIN GROUP (ORDER BY m.room_name) AS room_name,
            mode() WITHIN GROUP (ORDER BY NULLIF(m.dpjp, '')) AS dpjp,
            count(*)::INT AS episodes,
            round(coalesce(avg(m.los_days), 0)::numeric, 2) AS avg_los_days
        FROM matched m
        WHERE m.resolved_code IS NULL
        GROUP BY 1
        ORDER BY episodes DESC, raw_text ASC
        LIMIT 200
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_icd10_pgtrgm_v3',
        'total_episodes', t.total_episodes,
        'mapped_episodes', t.mapped_episodes,
        'unmapped_episodes', t.unmapped_episodes,
        'coverage_pct', CASE WHEN t.total_episodes > 0 THEN round((t.mapped_episodes::numeric / t.total_episodes::numeric) * 100.0, 1) ELSE 0.0 END,
        'mapped', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'code', ma.code,
                'group_3digit', ma.group_3digit,
                'chapter_code', ma.chapter_code,
                'chapter_name_id', ma.chapter_name_id,
                'name_id', ma.name_id,
                'smf', ma.smf,
                'episodes', ma.episodes,
                'pct', CASE WHEN t.total_episodes > 0 THEN round((ma.episodes::numeric / t.total_episodes::numeric) * 100.0, 2) ELSE 0.0 END,
                'avg_los_days', ma.avg_los_days,
                'raw_variants', coalesce(to_jsonb(ma.raw_variants), '[]'::jsonb)
            ))
            FROM mapped_agg ma
        ), '[]'::jsonb),
        'by_smf', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'smf', bs.smf,
                'total_episodes', bs.total_episodes,
                'top_codes', coalesce(bs.top_codes, '[]'::jsonb)
            ))
            FROM by_smf bs
        ), '[]'::jsonb),
        'unmapped', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'raw_text', ua.raw_text,
                'room_name', ua.room_name,
                'dpjp', coalesce(ua.dpjp, '—'),
                'episodes', ua.episodes,
                'avg_los_days', ua.avg_los_days
            ))
            FROM unmapped_agg ua
        ), '[]'::jsonb)
    )
    INTO v_result
    FROM totals t;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 2. RPC: Length of Stay (LOS) Full Analytics — reads form_fields
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_los(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_cohort TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'cohort'), ''), 'ALL'));
    v_target_los NUMERIC := 5.0;
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH raw_dates AS (
        SELECT
            qr.id,
            qr.room_id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT AS m,
            aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang','Tgl Keluar'])) AS d_out,
            coalesce(
                aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk','Tgl Masuk'])),
                qr.record_date,
                qr.period_start
            ) AS d_in,
            qr.period_start,
            qr.period_end,
            aureka_quality.fn_norm_los(qr.core_data) AS norm_los,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Status Pulang','Tujuan','discharge_status']),
                qr.subject_json->>'discharge_status',
                ''
            ) AS discharge_status,
            upper(coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Kode ICD-10','ICD-10','icd10']),
                qr.subject_json->>'icd10',
                ''
            )) AS icd10_code,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY[
                    'Diagnosa Tegak','Diagnosa Operasi','Diagnosa','Diagnosis penyakit','Diagnosis Penyakit','Diagnosa IGD','diagnosis','diagnosa'
                ]),
                NULLIF(btrim(qr.subject_json->>'diagnosis'), ''),
                'Tidak tercatat'
            ) AS diagnosis_name,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['DPJP','DPJP Utama','Dokter Umum','Dokter','Nama Dokter','dpjp']),
                qr.subject_json->>'dpjp',
                ''
            ) AS dpjp
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    raw_ep AS (
        SELECT
            r.*,
            CASE
                WHEN r.d_out IS NOT NULL AND r.d_in IS NOT NULL AND (r.d_out - r.d_in) BETWEEN 0 AND 365
                    THEN (r.d_out - r.d_in)::numeric
                WHEN r.norm_los IS NOT NULL AND r.norm_los BETWEEN 0 AND 365
                    THEN r.norm_los
                WHEN r.period_start IS NOT NULL AND r.period_end IS NOT NULL AND (r.period_end - r.period_start) BETWEEN 0 AND 365
                    THEN (r.period_end - r.period_start)::numeric
                ELSE NULL
            END AS los_days
        FROM raw_dates r
    ),
    ep AS (
        SELECT
            r.*,
            CASE
                WHEN r.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                WHEN r.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                WHEN r.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                WHEN r.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                WHEN r.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                WHEN r.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                WHEN r.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                WHEN r.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                WHEN r.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                ELSE 'Umum / Lintas SMF'
            END AS smf
        FROM raw_ep r
        WHERE r.los_days IS NOT NULL
          AND r.los_days BETWEEN 0 AND 365
          AND (
              v_cohort <> 'SURVIVOR'
              OR public.normalize_discharge_status(r.discharge_status, r.los_days * 24) NOT LIKE 'MENINGGAL%'
          )
    ),
    kpi AS (
        SELECT
            count(*)::INT AS cnt,
            round(coalesce(avg(los_days), 0)::numeric, 2) AS mean_los,
            round(coalesce(percentile_cont(0.5) WITHIN GROUP (ORDER BY los_days), 0)::numeric, 2) AS median_los,
            round(coalesce(percentile_cont(0.25) WITHIN GROUP (ORDER BY los_days), 0)::numeric, 2) AS p25_los,
            round(coalesce(percentile_cont(0.75) WITHIN GROUP (ORDER BY los_days), 0)::numeric, 2) AS p75_los,
            round(coalesce(sum(los_days), 0)::numeric, 1) AS total_patient_days,
            round(coalesce(sum(GREATEST(los_days - v_target_los, 0)), 0)::numeric, 1) AS excess_bed_days,
            count(*) FILTER (WHERE los_days >= 8)::INT AS long_stay_8,
            count(*) FILTER (WHERE los_days >= 14)::INT AS long_stay_14
        FROM ep
    ),
    bands AS (
        SELECT
            b.label,
            b.ord,
            count(e.id)::INT AS cnt
        FROM (VALUES
            ('0 hari', 1),
            ('1–3 hari', 2),
            ('4–7 hari', 3),
            ('8–13 hari', 4),
            ('≥ 14 hari', 5)
        ) AS b(label, ord)
        LEFT JOIN ep e ON (
            (b.ord = 1 AND e.los_days = 0)
            OR (b.ord = 2 AND e.los_days > 0 AND e.los_days <= 3)
            OR (b.ord = 3 AND e.los_days > 3 AND e.los_days <= 7)
            OR (b.ord = 4 AND e.los_days > 7 AND e.los_days < 14)
            OR (b.ord = 5 AND e.los_days >= 14)
        )
        GROUP BY 1, 2
        ORDER BY 2
    ),
    monthly AS (
        SELECT
            gs.m AS month,
            count(e.id)::INT AS episodes,
            round(coalesce(avg(e.los_days), 0)::numeric, 2) AS alos
        FROM generate_series(1, 12) AS gs(m)
        LEFT JOIN ep e ON e.m = gs.m
        GROUP BY 1
        ORDER BY 1
    ),
    spc AS (
        SELECT
            round(coalesce(avg(alos) FILTER (WHERE episodes > 0), 0)::numeric, 2) AS mean_val,
            round(coalesce(stddev_pop(alos) FILTER (WHERE episodes > 0), 0)::numeric, 2) AS sd_val
        FROM monthly
    ),
    by_ward AS (
        SELECT
            room_name,
            count(*)::INT AS episodes,
            round(sum(los_days)::numeric, 1) AS patient_days,
            round(avg(los_days)::numeric, 2) AS alos,
            round(percentile_cont(0.5) WITHIN GROUP (ORDER BY los_days)::numeric, 2) AS median_los,
            round(sum(GREATEST(los_days - v_target_los, 0))::numeric, 1) AS excess_days,
            count(*) FILTER (WHERE los_days >= 8)::INT AS long_stay_8
        FROM ep
        GROUP BY 1
        ORDER BY patient_days DESC, episodes DESC
    ),
    by_icd_smf AS (
        SELECT
            coalesce(NULLIF(icd10_code, ''), '—') AS icd10_code,
            diagnosis_name,
            smf,
            count(*)::INT AS episodes,
            round(sum(los_days)::numeric, 1) AS patient_days,
            round(avg(los_days)::numeric, 2) AS alos,
            round(sum(GREATEST(los_days - v_target_los, 0))::numeric, 1) AS excess_days
        FROM ep
        GROUP BY 1, 2, 3
        ORDER BY episodes DESC, patient_days DESC
        LIMIT 100
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_los_v3',
        'cohort', v_cohort,
        'count', k.cnt,
        'mean', k.mean_los,
        'median', k.median_los,
        'p25', k.p25_los,
        'p75', k.p75_los,
        'total_patient_days', k.total_patient_days,
        'excess_bed_days', k.excess_bed_days,
        'long_stay_8', k.long_stay_8,
        'long_stay_14', k.long_stay_14,
        'bands', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'count', cnt) ORDER BY ord) FROM bands), '[]'::jsonb),
        'spc', jsonb_build_object(
            'mean', s.mean_val,
            'sd', s.sd_val,
            'ucl', round((s.mean_val + 3 * s.sd_val)::numeric, 2),
            'lcl', round(GREATEST(0, s.mean_val - 3 * s.sd_val)::numeric, 2)
        ),
        'monthly_trend', coalesce((SELECT jsonb_agg(jsonb_build_object('month', month, 'episodes', episodes, 'alos', alos) ORDER BY month) FROM monthly), '[]'::jsonb),
        'by_ward', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'episodes', episodes, 'patient_days', patient_days,
            'alos', alos, 'median_los', median_los, 'excess_days', excess_days, 'long_stay_8', long_stay_8
        )) FROM by_ward), '[]'::jsonb),
        'by_icd_smf', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'icd10_code', icd10_code, 'diagnosis_name', diagnosis_name, 'smf', smf,
            'episodes', episodes, 'patient_days', patient_days, 'alos', alos, 'excess_days', excess_days
        )) FROM by_icd_smf), '[]'::jsonb)
    )
    INTO v_result
    FROM kpi k CROSS JOIN spc s;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 3. RPC: Readmisi 30 Hari Full Analytics — reads form_fields & fn_normalize_no_rm
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_readmisi(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_mode TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'mode'), ''), 'UNPLANNED'));
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH raw_ep AS (
        SELECT
            qr.id,
            aureka_worksheets.fn_normalize_no_rm(coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['No. Rekam Medis','No RM','No. RM','no_rm','mrn']),
                qr.subject_json->>'mrn',
                qr.subject_key
            )) AS rm_norm,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            coalesce(
                aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk','Tgl Masuk'])),
                qr.period_start,
                qr.record_date,
                qr.created_at::date
            ) AS adm_date,
            coalesce(
                aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang','Tgl Keluar'])),
                qr.period_end,
                qr.record_date,
                qr.created_at::date
            ) AS dis_date,
            upper(coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Kode ICD-10','ICD-10','icd10']),
                qr.subject_json->>'icd10',
                ''
            )) AS icd10,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY[
                    'Diagnosa Tegak','Diagnosa Operasi','Diagnosa','Diagnosis penyakit','Diagnosis Penyakit','Diagnosa IGD','diagnosis','diagnosa'
                ]),
                NULLIF(btrim(qr.subject_json->>'diagnosis'), ''),
                'Tidak tercatat'
            ) AS diag,
            coalesce(aureka_quality.fn_norm_los(qr.core_data), 1) AS los_days
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    ep AS (
        SELECT
            r.*,
            (
                lower(r.diag) ~ '(hemodialisis|\mhd\M|kemoterapi|kontrol terencana|cabut pen|aff implant)'
                OR r.icd10 IN ('Z49.1', 'Z51.1', 'Z47.0')
            ) AS is_planned
        FROM raw_ep r
        WHERE r.rm_norm IS NOT NULL AND length(r.rm_norm) >= 3
    ),
    ordered AS (
        SELECT
            e.*,
            lag(e.dis_date) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_dis_date,
            lag(e.room_name) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_room,
            lag(e.diag) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_diag,
            lag(e.icd10) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_icd10
        FROM ep e
    ),
    pairs AS (
        SELECT
            o.*,
            (o.adm_date - o.prev_dis_date)::INT AS gap_days
        FROM ordered o
        WHERE o.prev_dis_date IS NOT NULL
          AND (o.adm_date - o.prev_dis_date) BETWEEN 0 AND 30
          AND (v_mode = 'ALL' OR NOT o.is_planned)
    ),
    mpp AS (
        SELECT
            rm_norm,
            count(*)::INT AS episode_count,
            mode() WITHIN GROUP (ORDER BY room_name) AS dominant_unit,
            mode() WITHIN GROUP (ORDER BY diag) AS main_diag,
            round(sum(los_days)::numeric, 1) AS total_los
        FROM ep
        GROUP BY rm_norm
        HAVING count(*) >= 3
        ORDER BY episode_count DESC, total_los DESC
        LIMIT 100
    ),
    causes AS (
        SELECT
            diag AS diagnosis,
            coalesce(NULLIF(icd10, ''), '—') AS icd10,
            count(*)::INT AS cases,
            round(percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days)::numeric, 1) AS median_gap,
            CASE
                WHEN percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days) <= 3 THEN '1–3 hr (Klinis / Pemulangan Dini)'
                WHEN percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days) <= 7 THEN '4–7 hr (Transisi & Obat)'
                WHEN percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days) <= 14 THEN '8–14 hr (Kontrol Rawat Jalan)'
                ELSE '15–30 hr (Komorbid / Kronis)'
            END AS staar_class
        FROM pairs
        WHERE gap_days >= 1
        GROUP BY 1, 2
        ORDER BY cases DESC
        LIMIT 20
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_readmisi_v3',
        'mode', v_mode,
        'eligible_episodes', (SELECT count(*)::INT FROM ep),
        'repeat_30d', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 30)::INT FROM pairs),
        'rate_pct', CASE
            WHEN (SELECT count(*) FROM ep) > 0
            THEN round(((SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 30)::numeric FROM pairs) / (SELECT count(*)::numeric FROM ep)) * 100.0, 2)
            ELSE 0.0
        END,
        'same_day_or_overlap', (SELECT count(*) FILTER (WHERE gap_days = 0)::INT FROM pairs),
        'early_7d', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 7)::INT FROM pairs),
        'same_icd10_count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 30 AND (
            (icd10 <> '' AND icd10 = prev_icd10) OR lower(diag) = lower(prev_diag)
        ))::INT FROM pairs),
        'frequent_flyers_count', (SELECT count(*)::INT FROM mpp),
        'staar_zones', jsonb_build_array(
            jsonb_build_object('label', '1–3 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 3)::INT FROM pairs)),
            jsonb_build_object('label', '4–7 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 4 AND 7)::INT FROM pairs)),
            jsonb_build_object('label', '8–14 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 8 AND 14)::INT FROM pairs)),
            jsonb_build_object('label', '15–30 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 15 AND 30)::INT FROM pairs))
        ),
        'top_causes', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'diagnosis', diagnosis, 'icd10', icd10, 'cases', cases, 'median_gap', median_gap, 'staar_class', staar_class
        )) FROM causes), '[]'::jsonb),
        'audit_log', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'rm_masked', 'RM-****' || right(rm_norm, 4),
                'unit_flow', prev_room || ' → ' || room_name,
                'gap_days', gap_days,
                'diag_flow', prev_diag || ' → ' || diag,
                'staar', CASE
                    WHEN gap_days <= 3 THEN '1–3 hr'
                    WHEN gap_days <= 7 THEN '4–7 hr'
                    WHEN gap_days <= 14 THEN '8–14 hr'
                    ELSE '15–30 hr'
                END,
                'planned', is_planned
            ) ORDER BY gap_days ASC)
            FROM (SELECT * FROM pairs WHERE gap_days >= 1 ORDER BY gap_days ASC LIMIT 100) p
        ), '[]'::jsonb),
        'mpp_list', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'rm_masked', 'RM-****' || right(rm_norm, 4),
                'episodes', episode_count,
                'dominant_unit', dominant_unit,
                'main_diag', main_diag,
                'total_los', total_los
            ))
            FROM mpp
        ), '[]'::jsonb)
    )
    INTO v_result;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 4. RPC: Discharge & Luaran Klinis — reads form_fields Status Pulang / Tujuan
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_discharge(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_segment TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'segment'), ''), 'ALL'));
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH raw_ep AS (
        SELECT
            qr.id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            (lower(coalesce(mr.name, '')) ~ '(icu|hcu|nicu|picu|iccu|intensif)') AS is_intensive,
            coalesce(
                aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang','Tgl Keluar'])),
                qr.period_end,
                qr.record_date,
                qr.created_at::date
            ) AS dis_date,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Status Pulang','Tujuan','discharge_status']),
                NULLIF(btrim(qr.subject_json->>'discharge_status'), ''),
                ''
            ) AS raw_status,
            coalesce(
                aureka_quality.fn_norm_los(qr.core_data),
                CASE
                    WHEN aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang'])) IS NOT NULL
                     AND coalesce(aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk'])), qr.record_date) IS NOT NULL
                     AND (aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang']))
                          - coalesce(aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk'])), qr.record_date)) BETWEEN 0 AND 365
                    THEN (aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang']))
                          - coalesce(aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Masuk','Waktu Masuk'])), qr.record_date))::numeric
                    ELSE NULL
                END
            ) AS los_days,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Jam Pulang','Waktu Pulang','discharge_time']),
                qr.subject_json->>'discharge_time',
                ''
            ) AS dis_time_raw
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    ep AS (
        SELECT
            r.id,
            r.room_name,
            r.is_intensive,
            r.dis_date,
            EXTRACT(MONTH FROM r.dis_date)::INT AS m,
            EXTRACT(ISODOW FROM r.dis_date)::INT AS dow,
            public.normalize_discharge_status(r.raw_status, CASE WHEN r.los_days IS NOT NULL THEN r.los_days * 24 ELSE NULL END) AS norm_status,
            CASE
                WHEN r.dis_time_raw ~ '^[0-2]?[0-9]:[0-5][0-9]'
                    THEN split_part(r.dis_time_raw, ':', 1)::INT
                ELSE NULL
            END AS dis_hour
        FROM raw_ep r
        WHERE r.raw_status <> ''
    ),
    scoped AS (
        SELECT *
        FROM ep
        WHERE v_segment = 'ALL'
           OR (v_segment = 'INTENSIF' AND is_intensive)
           OR (v_segment = 'REGULER' AND NOT is_intensive)
    ),
    totals AS (
        SELECT
            count(*)::INT AS total,
            count(*) FILTER (WHERE norm_status = 'PULANG_APD')::INT AS apd,
            count(*) FILTER (WHERE norm_status = 'PULANG_APS')::INT AS aps,
            count(*) FILTER (WHERE norm_status = 'RUJUK_FASKES')::INT AS rujuk,
            count(*) FILTER (WHERE norm_status = 'PINDAH_RUANGAN')::INT AS pindah,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_LT_48H')::INT AS m_lt48,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_GE_48H')::INT AS m_ge48,
            count(*) FILTER (WHERE norm_status LIKE 'MENINGGAL%')::INT AS m_all,
            count(*) FILTER (WHERE dis_hour IS NOT NULL)::INT AS time_obs,
            count(*) FILTER (WHERE dis_hour IS NOT NULL AND dis_hour < 12)::INT AS before_noon,
            count(*) FILTER (WHERE dow BETWEEN 1 AND 5)::NUMERIC AS wkday_cnt,
            count(*) FILTER (WHERE dow IN (6, 7))::NUMERIC AS wkend_cnt
        FROM scoped
    ),
    by_unit AS (
        SELECT
            room_name,
            count(*)::INT AS total,
            count(*) FILTER (WHERE norm_status = 'PULANG_APD')::INT AS apd,
            count(*) FILTER (WHERE norm_status = 'PULANG_APS')::INT AS aps,
            round(coalesce(count(*) FILTER (WHERE norm_status = 'PULANG_APS')::numeric / NULLIF(count(*), 0) * 100.0, 0), 2) AS aps_pct,
            count(*) FILTER (WHERE norm_status = 'RUJUK_FASKES')::INT AS rujuk,
            count(*) FILTER (WHERE norm_status = 'PINDAH_RUANGAN')::INT AS pindah,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_LT_48H')::INT AS m_lt48,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_GE_48H')::INT AS m_ge48,
            round(coalesce(count(*) FILTER (WHERE norm_status = 'MENINGGAL_GE_48H')::numeric / NULLIF(count(*), 0) * 1000.0, 0), 1) AS ndr,
            round(coalesce(count(*) FILTER (WHERE norm_status LIKE 'MENINGGAL%')::numeric / NULLIF(count(*), 0) * 1000.0, 0), 1) AS gdr
        FROM scoped
        GROUP BY 1
        ORDER BY total DESC
    ),
    by_weekday AS (
        SELECT
            d.dow,
            d.label,
            count(s.id)::INT AS cnt
        FROM (VALUES (1,'Sen'),(2,'Sel'),(3,'Rab'),(4,'Kam'),(5,'Jum'),(6,'Sab'),(7,'Min')) AS d(dow, label)
        LEFT JOIN scoped s ON s.dow = d.dow
        GROUP BY 1, 2
        ORDER BY 1
    ),
    ndr_trend AS (
        SELECT
            gs.m AS month,
            count(s.id)::INT AS total,
            round(coalesce(count(s.id) FILTER (WHERE s.norm_status = 'MENINGGAL_GE_48H')::numeric / NULLIF(count(s.id), 0) * 1000.0, 0), 1) AS ndr
        FROM generate_series(1, 12) AS gs(m)
        LEFT JOIN scoped s ON s.m = gs.m
        GROUP BY 1
        ORDER BY 1
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_discharge_v3',
        'segment', v_segment,
        'total', t.total,
        'apd', t.apd,
        'aps', t.aps,
        'aps_pct', CASE WHEN t.total > 0 THEN round((t.aps::numeric / t.total::numeric) * 100.0, 2) ELSE 0.0 END,
        'rujuk', t.rujuk,
        'pindah', t.pindah,
        'm_lt48', t.m_lt48,
        'm_ge48', t.m_ge48,
        'ndr', CASE WHEN t.total > 0 THEN round((t.m_ge48::numeric / t.total::numeric) * 1000.0, 1) ELSE 0.0 END,
        'gdr', CASE WHEN t.total > 0 THEN round((t.m_all::numeric / t.total::numeric) * 1000.0, 1) ELSE 0.0 END,
        'time_observations', t.time_obs,
        'before_noon_pct', CASE WHEN t.time_obs > 0 THEN round((t.before_noon::numeric / t.time_obs::numeric) * 100.0, 1) ELSE NULL END,
        'weekend_discharge_gap_pct', CASE
            WHEN (t.wkday_cnt / 5.0) > 0
            THEN round((((t.wkend_cnt / 2.0) - (t.wkday_cnt / 5.0)) / (t.wkday_cnt / 5.0)) * 100.0, 1)
            ELSE 0.0
        END,
        'by_unit', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'total', total, 'apd', apd, 'aps', aps, 'aps_pct', aps_pct,
            'rujuk', rujuk, 'pindah', pindah, 'm_lt48', m_lt48, 'm_ge48', m_ge48, 'ndr', ndr, 'gdr', gdr
        )) FROM by_unit), '[]'::jsonb),
        'by_weekday', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'count', cnt) ORDER BY dow) FROM by_weekday), '[]'::jsonb),
        'monthly_ndr_trend', coalesce((SELECT jsonb_agg(jsonb_build_object('month', month, 'total', total, 'ndr', ndr) ORDER BY month) FROM ndr_trend), '[]'::jsonb)
    )
    INTO v_result
    FROM totals t;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 5. RPC: Visite Dokter (OPPE) — reads form_fields DPJP & visite responses
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_visite_oppe(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH visite_resp AS (
        SELECT
            r.record_id,
            max(coalesce(r.classified_code, r.response_code)) AS resp_code
        FROM aureka_quality.quality_record_responses r
        JOIN aureka_quality.indicator_profiles p
          ON p.id = r.indicator_id
         AND p.profile_year = v_year
         AND p.title ILIKE '%visite%'
        GROUP BY r.record_id
    ),
    raw_v AS (
        SELECT
            qr.id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['DPJP','DPJP Utama','Nama Dokter','Dokter','dpjp']),
                NULLIF(btrim(qr.subject_json->>'dpjp'), ''),
                'DPJP Belum Tercatat'
            ) AS dpjp,
            coalesce(qr.record_date, qr.period_start, qr.created_at::date) AS rec_date,
            EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT AS m,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Jam Visite','Waktu Visite','visite_time','jam_visite']),
                qr.subject_json->>'visite_time',
                ''
            ) AS visite_time,
            lower(coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Status Visite','Kepatuhan Jam Visite','visite_status']),
                qr.subject_json->>'visite_status',
                ''
            )) AS visite_status,
            vr.resp_code
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        LEFT JOIN visite_resp vr ON vr.record_id = qr.id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
          AND lower(coalesce(mr.name, '')) !~ '(igd|poli|rawat jalan|farmasi|lab|radiologi|gizi|cssd|laundry|ipsrs|rekam medis|umum|keuangan|sdm|mutu)'
    ),
    parsed AS (
        SELECT
            r.*,
            CASE
                WHEN r.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                WHEN r.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                WHEN r.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                WHEN r.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                WHEN r.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                WHEN r.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                WHEN r.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                WHEN r.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                WHEN r.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                WHEN r.dpjp ~* 'Sp\.U' THEN 'SMF Urologi'
                WHEN r.dpjp ~* 'Sp\.M' THEN 'SMF Ilmu Penyakit Mata'
                WHEN r.dpjp ~* 'Sp\.THT' THEN 'SMF THT-KL'
                WHEN r.dpjp ~* 'Sp\.(KK|DV)' THEN 'SMF Kulit & Kelamin'
                WHEN r.dpjp ~* 'Sp\.KJ' THEN 'SMF Kedokteran Jiwa (Psikiatri)'
                ELSE 'Umum / Lintas SMF'
            END AS smf,
            public.is_workday(r.rec_date) AS is_wkday,
            CASE
                WHEN r.visite_time ~ '^[0-2]?[0-9]:[0-5][0-9]'
                    THEN split_part(r.visite_time, ':', 1)::INT * 60 + split_part(r.visite_time, ':', 2)::INT
                ELSE NULL
            END AS visite_mins,
            CASE
                WHEN r.visite_time ~ '^[0-2]?[0-9]:[0-5][0-9]'
                    THEN split_part(r.visite_time, ':', 1)::INT
                ELSE NULL
            END AS visite_hour,
            (r.visite_status ~ '(tidak visite|belum visite|no visit)') AS is_no_visit
        FROM raw_v r
    ),
    scored AS (
        SELECT
            p.*,
            (p.visite_mins IS NOT NULL OR p.visite_status <> '' OR p.resp_code IN (1, 2, 3)) AS has_obs,
            (
                (p.visite_mins IS NOT NULL AND p.visite_mins BETWEEN 360 AND 840)
                OR p.visite_status ~ '(06\.00|06:00|tepat waktu|patuh)'
                OR p.resp_code = 1
            ) AS is_compliant
        FROM parsed p
    ),
    kpi AS (
        SELECT
            count(*)::INT AS total_obs,
            count(*) FILTER (WHERE visite_mins IS NOT NULL)::INT AS time_obs,
            count(*) FILTER (WHERE is_wkday AND has_obs)::INT AS wkday_obs,
            count(*) FILTER (WHERE is_wkday AND is_compliant)::INT AS wkday_compliant,
            count(DISTINCT dpjp) FILTER (WHERE NOT is_wkday AND has_obs)::INT AS holiday_dpjp_count,
            count(*) FILTER (WHERE is_no_visit)::INT AS never_visited_count,
            percentile_cont(0.5) WITHIN GROUP (ORDER BY visite_mins) FILTER (WHERE visite_mins IS NOT NULL) AS median_mins
        FROM scored
    ),
    by_hour AS (
        SELECT gs.h AS hour, count(s.id)::INT AS cnt
        FROM generate_series(6, 22) AS gs(h)
        LEFT JOIN scored s ON s.visite_hour = gs.h
        GROUP BY 1 ORDER BY 1
    ),
    monthly AS (
        SELECT
            gs.m AS month,
            count(s.id) FILTER (WHERE s.is_wkday AND s.has_obs)::INT AS obs,
            CASE
                WHEN count(s.id) FILTER (WHERE s.is_wkday AND s.has_obs) > 0
                THEN round(
                    count(s.id) FILTER (WHERE s.is_wkday AND s.is_compliant)::numeric
                    / count(s.id) FILTER (WHERE s.is_wkday AND s.has_obs)::numeric * 100.0, 1
                )
                ELSE 0.0
            END AS compliance_pct
        FROM generate_series(1, 12) AS gs(m)
        LEFT JOIN scored s ON s.m = gs.m
        GROUP BY 1 ORDER BY 1
    ),
    by_dpjp AS (
        SELECT
            dpjp,
            smf,
            count(*)::INT AS total_episodes,
            count(*) FILTER (WHERE is_wkday AND is_compliant)::INT AS compliant_count,
            CASE
                WHEN count(*) FILTER (WHERE is_wkday AND has_obs) > 0
                THEN round(
                    count(*) FILTER (WHERE is_wkday AND is_compliant)::numeric
                    / count(*) FILTER (WHERE is_wkday AND has_obs)::numeric * 100.0, 1
                )
                ELSE NULL
            END AS compliance_pct,
            percentile_cont(0.5) WITHIN GROUP (ORDER BY visite_mins) FILTER (WHERE visite_mins IS NOT NULL) AS med_mins
        FROM scored
        GROUP BY 1, 2
        ORDER BY total_episodes DESC
        LIMIT 100
    ),
    by_smf AS (
        SELECT
            smf,
            count(DISTINCT dpjp)::INT AS dpjp_count,
            count(*)::INT AS total_episodes,
            CASE
                WHEN count(*) FILTER (WHERE is_wkday AND has_obs) > 0
                THEN round(
                    count(*) FILTER (WHERE is_wkday AND is_compliant)::numeric
                    / count(*) FILTER (WHERE is_wkday AND has_obs)::numeric * 100.0, 1
                )
                ELSE NULL
            END AS compliance_pct
        FROM scored
        GROUP BY 1
        ORDER BY total_episodes DESC
    ),
    by_ward AS (
        SELECT
            room_name,
            count(*)::INT AS total_episodes,
            CASE
                WHEN count(*) FILTER (WHERE is_wkday AND has_obs) > 0
                THEN round(
                    count(*) FILTER (WHERE is_wkday AND is_compliant)::numeric
                    / count(*) FILTER (WHERE is_wkday AND has_obs)::numeric * 100.0, 1
                )
                ELSE NULL
            END AS compliance_pct
        FROM scored
        GROUP BY 1
        ORDER BY total_episodes DESC
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_visite_oppe_v3',
        'has_time_data', (k.time_obs > 0 OR k.wkday_obs > 0),
        'total_observations', k.total_obs,
        'inm_compliance_pct', CASE WHEN k.wkday_obs > 0 THEN round((k.wkday_compliant::numeric / k.wkday_obs::numeric) * 100.0, 1) ELSE NULL END,
        'median_visite_time', CASE
            WHEN k.median_mins IS NOT NULL
            THEN lpad((k.median_mins::INT / 60)::text, 2, '0') || ':' || lpad((k.median_mins::INT % 60)::text, 2, '0')
            ELSE NULL
        END,
        'holiday_dpjp_count', k.holiday_dpjp_count,
        'never_visited_count', k.never_visited_count,
        'by_hour', coalesce((SELECT jsonb_agg(jsonb_build_object('hour', hour, 'count', cnt) ORDER BY hour) FROM by_hour), '[]'::jsonb),
        'monthly_trend', coalesce((SELECT jsonb_agg(jsonb_build_object('month', month, 'obs', obs, 'compliance_pct', compliance_pct) ORDER BY month) FROM monthly), '[]'::jsonb),
        'by_dpjp', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'dpjp', dpjp, 'smf', smf, 'total_episodes', total_episodes,
            'compliant_count', compliant_count, 'compliance_pct', compliance_pct,
            'median_time', CASE WHEN med_mins IS NOT NULL THEN lpad((med_mins::INT / 60)::text, 2, '0') || ':' || lpad((med_mins::INT % 60)::text, 2, '0') ELSE NULL END
        )) FROM by_dpjp), '[]'::jsonb),
        'by_smf', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'smf', smf, 'dpjp_count', dpjp_count, 'total_episodes', total_episodes, 'compliance_pct', compliance_pct
        )) FROM by_smf), '[]'::jsonb),
        'by_ward', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'total_episodes', total_episodes, 'compliance_pct', compliance_pct
        )) FROM by_ward), '[]'::jsonb)
    )
    INTO v_result
    FROM kpi k;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 6. RPC: Biaya Riil — add has_eklaim_data & sep_detected_count
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_biaya_riil(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_kelas TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'kelas'), ''), 'ALL'));
    v_sep_count INT := 0;
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    SELECT count(*)::INT
      INTO v_sep_count
      FROM aureka_quality.quality_records qr
     WHERE qr.archived_at IS NULL
       AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
       AND NULLIF(btrim(qr.core_data->'form_fields'->>'SEP'), '') IS NOT NULL;

    WITH ek AS (
        SELECT *
        FROM public.eklaim_real_cost_episodes e
        WHERE e.discharge_year = v_year
          AND (v_month IS NULL OR e.discharge_month = v_month)
          AND (v_kelas = 'ALL' OR e.kelas_rawat::text = v_kelas)
    ),
    kpi AS (
        SELECT
            count(*)::INT AS matched_episodes,
            coalesce(sum(tarif_rs), 0)::BIGINT AS total_tarif_rs,
            coalesce(sum(total_tarif), 0)::BIGINT AS total_tariff_inacbg,
            coalesce(sum(total_tarif - tarif_rs), 0)::BIGINT AS total_selisih,
            count(*) FILTER (WHERE severity_level = 'I')::INT AS severity_i,
            count(*) FILTER (WHERE severity_level = 'II')::INT AS severity_ii,
            count(*) FILTER (WHERE severity_level = 'III')::INT AS severity_iii,
            coalesce(sum(GREATEST(tarif_rs - total_tarif, 0)), 0)::BIGINT AS efficiency_potential,
            count(*) FILTER (WHERE severity_level = 'I' AND (icu_indikator > 0 OR tarif_rs > total_tarif * 1.5))::INT AS sev1_high_cost,
            count(*) FILTER (WHERE (tarif_sp + tarif_sr + tarif_si + tarif_sd + tarif_subacute + tarif_chronic) = 0 AND tarif_rs > total_tarif)::INT AS special_cmg_candidate,
            count(*) FILTER (WHERE tarif_rs > total_tarif AND los > 5)::INT AS deficit_over_los
        FROM ek
    ),
    by_inacbg AS (
        SELECT inacbg_code AS label, max(inacbg_desc) AS description, count(*)::INT AS episodes,
               sum(tarif_rs)::BIGINT AS tarif_rs, sum(total_tarif)::BIGINT AS total_tarif, sum(total_tarif - tarif_rs)::BIGINT AS selisih
        FROM ek GROUP BY 1 ORDER BY abs(sum(total_tarif - tarif_rs)) DESC LIMIT 25
    ),
    by_smf AS (
        SELECT smf AS label, count(*)::INT AS episodes,
               sum(tarif_rs)::BIGINT AS tarif_rs, sum(total_tarif)::BIGINT AS total_tarif, sum(total_tarif - tarif_rs)::BIGINT AS selisih
        FROM ek GROUP BY 1 ORDER BY abs(sum(total_tarif - tarif_rs)) DESC
    ),
    by_kelas AS (
        SELECT 'Kelas ' || kelas_rawat::text AS label, count(*)::INT AS episodes,
               sum(tarif_rs)::BIGINT AS tarif_rs, sum(total_tarif)::BIGINT AS total_tarif, sum(total_tarif - tarif_rs)::BIGINT AS selisih
        FROM ek GROUP BY kelas_rawat ORDER BY kelas_rawat
    ),
    pareto AS (
        SELECT label, amount FROM (
            SELECT 'Obat' AS label, coalesce(sum(obat), 0)::BIGINT AS amount FROM ek
            UNION ALL SELECT 'Kamar / Akomodasi', coalesce(sum(kamar_akomodasi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Prosedur Bedah', coalesce(sum(prosedur_bedah), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Laboratorium', coalesce(sum(laboratorium), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Keperawatan', coalesce(sum(keperawatan), 0)::BIGINT FROM ek
            UNION ALL SELECT 'BMHP', coalesce(sum(bmhp), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Rawat Intensif', coalesce(sum(rawat_intensif), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Radiologi', coalesce(sum(radiologi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Prosedur Non Bedah', coalesce(sum(prosedur_non_bedah), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Konsultasi', coalesce(sum(konsultasi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Alkes', coalesce(sum(alkes), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Penunjang', coalesce(sum(penunjang), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Pelayanan Darah', coalesce(sum(pelayanan_darah), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Tenaga Ahli', coalesce(sum(tenaga_ahli), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Rehabilitasi', coalesce(sum(rehabilitasi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Sewa Alat', coalesce(sum(sewa_alat), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Obat Kronis', coalesce(sum(obat_kronis), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Obat Kemoterapi', coalesce(sum(obat_kemo), 0)::BIGINT FROM ek
        ) x WHERE amount > 0 ORDER BY amount DESC
    ),
    scmg AS (
        SELECT label, amount FROM (
            SELECT 'Special Procedure (SP)' AS label, coalesce(sum(tarif_sp), 0)::BIGINT AS amount FROM ek
            UNION ALL SELECT 'Special Prosthesis (SR)', coalesce(sum(tarif_sr), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Special Investigation (SI)', coalesce(sum(tarif_si), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Special Drug (SD)', coalesce(sum(tarif_sd), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Subacute', coalesce(sum(tarif_subacute), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Chronic', coalesce(sum(tarif_chronic), 0)::BIGINT FROM ek
        ) x ORDER BY amount DESC
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_biaya_riil_v3',
        'has_eklaim_data', (k.matched_episodes > 0),
        'sep_detected_count', v_sep_count,
        'kelas', v_kelas,
        'matched_episodes', k.matched_episodes,
        'total_tarif_rs', k.total_tarif_rs,
        'total_tariff_inacbg', k.total_tariff_inacbg,
        'total_selisih', k.total_selisih,
        'severity_i', k.severity_i,
        'severity_ii', k.severity_ii,
        'severity_iii', k.severity_iii,
        'efficiency_potential', k.efficiency_potential,
        'by_inacbg', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'label', label, 'description', description, 'episodes', episodes,
            'tarif_rs', tarif_rs, 'total_tarif', total_tarif, 'selisih', selisih
        )) FROM by_inacbg), '[]'::jsonb),
        'by_smf', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'label', label, 'episodes', episodes, 'tarif_rs', tarif_rs, 'total_tarif', total_tarif, 'selisih', selisih
        )) FROM by_smf), '[]'::jsonb),
        'by_kelas', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'label', label, 'episodes', episodes, 'tarif_rs', tarif_rs, 'total_tarif', total_tarif, 'selisih', selisih
        )) FROM by_kelas), '[]'::jsonb),
        'pareto_18_components', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'amount', amount)) FROM pareto), '[]'::jsonb),
        'special_cmg_breakdown', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'amount', amount)) FROM scmg), '[]'::jsonb),
        'optimization_queue', jsonb_build_object(
            'sev1_high_cost', k.sev1_high_cost,
            'special_cmg_candidate', k.special_cmg_candidate,
            'deficit_over_los', k.deficit_over_los
        )
    )
    INTO v_result
    FROM kpi k;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 7. RPC: Komparasi Lintas Unit — group by normalized title (HAVING >= 2 units)
-- ----------------------------------------------------------------------------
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
    v_selected_norm_title text;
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

    IF actor IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    IF NOT EXISTS (
        SELECT 1 FROM aureka_governance.role_permissions g
         WHERE g.role_code = v_role AND g.permission = 'quality.read.aggregate' AND g.granted
    ) THEN
        RETURN '{"status":403,"error":"forbidden"}'::jsonb;
    END IF;

    v_year := coalesce((p_payload->>'profile_year')::integer, 2026);
    IF v_year NOT IN (2026, 2027) THEN RETURN '{"status":400,"error":"invalid_year"}'::jsonb; END IF;

    v_month := NULLIF(p_payload->>'month', '')::integer;
    IF v_month IS NOT NULL AND v_month NOT BETWEEN 1 AND 12 THEN RETURN '{"status":400,"error":"invalid_month"}'::jsonb; END IF;

    v_selected_code := btrim(coalesce(p_payload->>'canonical_code', ''));

    WITH shared_master AS (
        SELECT
            lower(regexp_replace(btrim(p.title), '\s+', ' ', 'g')) AS norm_title,
            min(upper(btrim(p.code))) AS canonical_code,
            min(btrim(p.title)) AS title,
            count(DISTINCT p.room_id)::bigint AS unit_count,
            coalesce(max(p.tipe_nilai), 'persentase') AS tipe_nilai,
            coalesce(max(p.arah_target), CASE WHEN max(p.target_operator) IN ('<=','<') THEN 'lower_is_better' ELSE 'higher_is_better' END) AS arah_target,
            coalesce(max(p.satuan), coalesce(max(p.unit_of_measure), '%')) AS satuan,
            max(p.target_value) AS target_value,
            max(p.target_operator) AS target_operator
          FROM aureka_quality.indicator_profiles p
         WHERE p.profile_year = v_year
           AND p.is_active
           AND p.title IS NOT NULL
           AND btrim(p.title) <> ''
         GROUP BY lower(regexp_replace(btrim(p.title), '\s+', ' ', 'g'))
        HAVING count(DISTINCT p.room_id) >= 2
         ORDER BY count(DISTINCT p.room_id) DESC, min(btrim(p.title)) ASC
    )
    SELECT
        coalesce(jsonb_agg(jsonb_build_object(
            'canonical_code', s.canonical_code,
            'norm_title', s.norm_title,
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
                'norm_title', s2.norm_title,
                'title', s2.title,
                'unit_count', s2.unit_count,
                'tipe_nilai', s2.tipe_nilai,
                'arah_target', s2.arah_target,
                'satuan', s2.satuan,
                'target_value', s2.target_value,
                'target_operator', s2.target_operator
            )
              FROM shared_master s2
             WHERE (v_selected_code <> '' AND (s2.canonical_code = upper(v_selected_code) OR s2.norm_title = lower(v_selected_code)))
                OR v_selected_code = ''
             ORDER BY CASE WHEN s2.canonical_code = upper(v_selected_code) OR s2.norm_title = lower(v_selected_code) THEN 0 ELSE 1 END, s2.unit_count DESC
             LIMIT 1
        )
      INTO v_indicators, v_selected_meta
      FROM shared_master s;

    IF v_selected_meta IS NULL THEN
        RETURN jsonb_build_object(
            'status', 200, 'profile_year', v_year, 'month', v_month,
            'indicators', '[]'::jsonb, 'selected', NULL, 'kpi', '{}'::jsonb, 'units', '[]'::jsonb
        );
    END IF;

    v_selected_norm_title := v_selected_meta->>'norm_title';

    WITH target_profiles AS (
        SELECT
            p.id AS indicator_id,
            p.room_id,
            coalesce(m.name, p.unit_name, 'Unit ' || p.room_id::text) AS room_name,
            p.target_value,
            p.target_operator,
            coalesce(p.tipe_nilai, 'persentase') AS tipe_nilai,
            coalesce(p.arah_target, CASE WHEN p.target_operator IN ('<=','<') THEN 'lower_is_better' ELSE 'higher_is_better' END) AS arah_target
          FROM aureka_quality.indicator_profiles p
          LEFT JOIN public.master_rooms m ON m.id = p.room_id
         WHERE p.profile_year = v_year
           AND p.is_active
           AND lower(regexp_replace(btrim(p.title), '\s+', ' ', 'g')) = v_selected_norm_title
    ),
    cur_agg AS (
        SELECT
            tp.room_id,
            tp.room_name,
            max(tp.target_value) AS target_value,
            max(tp.arah_target) AS arah_target,
            max(tp.tipe_nilai) AS tipe_nilai,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1)::bigint AS numerator,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (1, 2, 3))::bigint AS denominator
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
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (1, 2, 3))::bigint AS denominator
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
            c.room_id, c.room_name, c.numerator, c.denominator, c.target_value, c.arah_target, c.tipe_nilai,
            CASE
                WHEN c.tipe_nilai = 'jumlah' THEN c.numerator::numeric
                WHEN c.denominator > 0 THEN round((c.numerator::numeric / c.denominator::numeric) * 100.0, 1)
                ELSE NULL
            END AS achievement,
            CASE
                WHEN p.denominator > 0 AND c.tipe_nilai <> 'jumlah' THEN round((p.numerator::numeric / p.denominator::numeric) * 100.0, 1)
                WHEN p.numerator IS NOT NULL AND c.tipe_nilai = 'jumlah' THEN p.numerator::numeric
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
                WHEN s.achievement IS NOT NULL AND s.prev_achievement IS NOT NULL THEN round(s.achievement - s.prev_achievement, 1)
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
                'room_id', r.room_id, 'room_name', r.room_name,
                'numerator', r.numerator, 'denominator', r.denominator,
                'achievement', r.achievement, 'target_value', r.target_value,
                'meets_target', r.meets_target, 'prev_achievement', r.prev_achievement, 'delta', r.delta
            )) FROM ranked r
        ), '[]'::jsonb)
      INTO v_kpi, v_units;

    RETURN jsonb_build_object(
        'status', 200, 'profile_year', v_year, 'month', v_month,
        'indicators', v_indicators, 'selected', v_selected_meta,
        'kpi', coalesce(v_kpi, '{}'::jsonb), 'units', coalesce(v_units, '[]'::jsonb)
    );
END
$fn$;

-- ----------------------------------------------------------------------------
-- 8. RPC: Quality Achievements — support raw_value numerator/denominator (5.4 etc.)
-- ----------------------------------------------------------------------------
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
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1) AS c1,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 2) AS c2,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 3) AS c3,
            count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (1,2,3)) AS den,
            coalesce(sum(CASE WHEN r.raw_value ? 'numerator' AND (r.raw_value->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$' THEN (r.raw_value->>'numerator')::numeric ELSE 0 END), 0) AS raw_num,
            coalesce(sum(CASE WHEN r.raw_value ? 'denominator' AND (r.raw_value->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$' THEN (r.raw_value->>'denominator')::numeric ELSE 0 END), 0) AS raw_den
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
            CASE WHEN coalesce(a.den, 0) > 0 THEN a.den::numeric ELSE coalesce(a.raw_den, 0) END AS eff_den,
            CASE
                WHEN coalesce(a.den, 0) > 0 THEN (CASE WHEN pr.lower_better THEN coalesce(a.c3, 0) ELSE coalesce(a.c1, 0) END)::numeric
                WHEN coalesce(a.raw_den, 0) > 0 THEN coalesce(a.raw_num, 0)
                ELSE 0::numeric
            END AS eff_num
          FROM profs pr
          LEFT JOIN agg a ON a.id = pr.id
    ),
    rated AS (
        SELECT
            s.*,
            CASE WHEN s.eff_den > 0 THEN round((s.eff_num / s.eff_den) * 100.0, 1) ELSE NULL END AS rate
        FROM scored s
    ),
    final_rows AS (
        SELECT
            *,
            CASE
                WHEN eff_den = 0 THEN 'empty'
                WHEN lower_better AND rate <= coalesce(target_value, 0) + 0.001 THEN 'ok'
                WHEN NOT lower_better AND rate + 0.001 >= coalesce(target_value, 100) THEN 'ok'
                WHEN lower_better AND rate <= coalesce(target_value, 0) + 5.0 THEN 'warn'
                WHEN NOT lower_better AND rate + 10.0 >= coalesce(target_value, 100) THEN 'warn'
                ELSE 'bad'
            END AS status_kind,
            CASE
                WHEN eff_den = 0 THEN 'Belum Ada Data'
                WHEN (lower_better AND rate <= coalesce(target_value, 0) + 0.001)
                  OR (NOT lower_better AND rate + 0.001 >= coalesce(target_value, 100)) THEN 'Tercapai'
                ELSE 'Perlu Perhatian'
            END AS status_label
          FROM rated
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
            'id', id, 'code', code, 'title', title,
            'room_id', room_id, 'room_name', room_name,
            'bucket', bucket, 'domain', domain,
            'indicator_type', indicator_type, 'target_text', target_text,
            'num', eff_num, 'den', eff_den, 'rate', rate,
            'status_kind', status_kind, 'status_label', status_label
        ) ORDER BY room_id, code), '[]'::jsonb)
      INTO v_summary, v_rows
      FROM final_rows;

    RETURN jsonb_build_object(
        'status', 200, 'subtab', v_subtab, 'bucket', coalesce(v_target_bucket, 'ALL'),
        'profile_year', v_year, 'room_id', v_room, 'month', v_month,
        'summary', v_summary, 'rows', v_rows
    );
END
$fn$;

-- ----------------------------------------------------------------------------
-- 9. RPC: Ops Staff List — add pagination (limit/offset/search/room_id/total)
-- ----------------------------------------------------------------------------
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2027 END;
    v_include_inactive boolean := coalesce((p_payload->>'include_inactive')::boolean, false);
    v_limit integer := LEAST(GREATEST(coalesce(NULLIF((p_payload->>'limit')::integer, 0), 50), 1), 200);
    v_offset integer := GREATEST(coalesce((p_payload->>'offset')::integer, 0), 0);
    v_search text := lower(btrim(coalesce(p_payload->>'search', '')));
    v_room_id bigint := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_room_name text;
    v_total bigint := 0;
    v_dir jsonb;
    v_detected jsonb;
    v_summary jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_room_id IS NOT NULL THEN
        SELECT lower(name) INTO v_room_name FROM public.master_rooms WHERE id = v_room_id;
    END IF;

    WITH filtered AS (
        SELECT s.*
          FROM aureka_quality.staff_directory s
         WHERE (v_include_inactive OR s.directory_status <> 'inactive')
           AND (
               v_search = ''
               OR lower(coalesce(s.display_name, '')) LIKE '%' || v_search || '%'
               OR lower(coalesce(s.employee_code, '')) LIKE '%' || v_search || '%'
               OR lower(coalesce(s.position_title, '')) LIKE '%' || v_search || '%'
               OR lower(coalesce(s.source_unit, '')) LIKE '%' || v_search || '%'
               OR lower(coalesce(s.profession_group, '')) LIKE '%' || v_search || '%'
           )
           AND (
               v_room_name IS NULL
               OR lower(coalesce(s.source_unit, '')) LIKE '%' || v_room_name || '%'
           )
    ),
    paged AS (
        SELECT *
          FROM filtered
         ORDER BY
            CASE staff_group
                WHEN 'PNS' THEN 1
                WHEN 'PPPK' THEN 2
                WHEN 'PPPK Paruh Waktu' THEN 3
                WHEN 'THL' THEN 4
                WHEN 'Dokter Tamu' THEN 5
                WHEN 'Outsourcing' THEN 6
                ELSE 7
            END,
            display_name
         LIMIT v_limit OFFSET v_offset
    )
    SELECT
        (SELECT count(*)::bigint FROM filtered),
        coalesce((SELECT jsonb_agg(jsonb_build_object(
            'id', s.id,
            'employee_code', s.employee_code,
            'display_name', s.display_name,
            'profession_group', s.profession_group,
            'position_title', s.position_title,
            'source_unit', s.source_unit,
            'staff_group', s.staff_group,
            'source_sheet', s.source_sheet,
            'source_year', s.source_year,
            'golongan_pangkat', s.golongan_pangkat,
            'tmt_jabatan', s.tmt_jabatan,
            'directory_status', s.directory_status,
            'review_note', s.review_note
        )) FROM paged s), '[]'::jsonb)
      INTO v_total, v_dir;

    SELECT jsonb_build_object(
        'total', count(*) FILTER (WHERE directory_status <> 'inactive'),
        'pns', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'PNS'),
        'pppk', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'PPPK'),
        'pppk_paruh_waktu', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'PPPK Paruh Waktu'),
        'thl', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'THL'),
        'outsourcing', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'Outsourcing'),
        'dokter_tamu', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'Dokter Tamu')
    )
      INTO v_summary
      FROM aureka_quality.staff_directory;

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
           LIMIT 50
      ) g;

    RETURN jsonb_build_object(
        'status', 200,
        'total', v_total,
        'limit', v_limit,
        'offset', v_offset,
        'rows', v_dir,
        'summary', v_summary,
        'detected', v_detected
    );
END
$fn$;

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'aureka_worksheets.fn_extract_ff(jsonb, text[])',
        'aureka_worksheets.fn_parse_date_safe(text)',
        'aureka_worksheets.rpc_pola_perawatan_diagnosis(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_los(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_readmisi(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_discharge(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_visite_oppe(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_biaya_riil(text, jsonb)',
        'aureka_worksheets.rpc_quality_cross_unit_comparison(text, jsonb)',
        'aureka_worksheets.rpc_quality_achievements(text, jsonb)',
        'aureka_worksheets.rpc_ops_staff_list(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
