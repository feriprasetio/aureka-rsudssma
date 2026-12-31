-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0017: Pola Perawatan 4-Tab Analytics Upgrade
-- 1. rpc_pola_perawatan_diagnosis: extensions search_path, GIN trigram index,
--    inline form_fields extraction, distinct-diag match (anti-timeout/503),
--    and real demographics (age & gender)
-- 2. rpc_pola_perawatan_los: inpatient-only guard + is_outpatient_unit + >7 hr
-- 3. rpc_pola_perawatan_readmisi: add by_unit (ruangan readmisi tertinggi)
-- 4. rpc_pola_perawatan_discharge: remove 'Tujuan' from raw_status, add real
--    stage_summary & patient_flows (Asal Ruangan -> Unit -> Tujuan)
-- 100% additive & idempotent. Zero DROP TABLE/COLUMN.
-- ============================================================================

BEGIN;

CREATE INDEX IF NOT EXISTS idx_icd10_master_lower_name_id_trgm
    ON aureka_quality.icd10_master_codes USING gin (lower(name_id) extensions.gin_trgm_ops);

-- ----------------------------------------------------------------------------
-- 1. RPC: Diagnosis (ICD-10) + Demografi (Age & Gender) — Fast Distinct Match
-- ----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_diagnosis(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, extensions, public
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

    WITH base AS MATERIALIZED (
        SELECT
            qr.id,
            qr.room_id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            coalesce(qr.record_date, qr.period_start, qr.period_end, qr.created_at::date) AS ep_date,
            coalesce(
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosa Tegak'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosa Operasi'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosa'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosis penyakit'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosis Penyakit'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosa IGD'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Dx'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Diagnosa Pasien'), ''),
                NULLIF(btrim(qr.core_data->>'diagnosis'), ''),
                NULLIF(btrim(qr.core_data->>'diagnosa'), ''),
                NULLIF(btrim(qr.subject_json->>'diagnosis'), ''),
                NULLIF(btrim(qr.subject_json->>'diagnosa'), ''),
                ''
            ) AS raw_diag,
            upper(coalesce(
                NULLIF(btrim(qr.core_data->'form_fields'->>'Kode ICD-10'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'ICD-10'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'ICD 10'), ''),
                NULLIF(btrim(qr.core_data->>'icd10'), ''),
                NULLIF(btrim(qr.subject_json->>'icd10'), ''),
                ''
            )) AS raw_icd,
            coalesce(
                NULLIF(btrim(qr.core_data->'form_fields'->>'DPJP'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'DPJP Utama'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Dokter Umum'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Dokter'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Dokter Pengirim'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Nama Dokter'), ''),
                NULLIF(btrim(qr.core_data->>'dpjp'), ''),
                NULLIF(btrim(qr.subject_json->>'dpjp'), ''),
                ''
            ) AS dpjp,
            coalesce(
                CASE
                    WHEN btrim(coalesce(qr.core_data->>'los', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                         AND (btrim(qr.core_data->>'los'))::numeric BETWEEN 0 AND 365
                        THEN (btrim(qr.core_data->>'los'))::numeric
                    WHEN btrim(coalesce(qr.core_data->'form_fields'->>'LOS', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                         AND (btrim(qr.core_data->'form_fields'->>'LOS'))::numeric BETWEEN 0 AND 365
                        THEN (btrim(qr.core_data->'form_fields'->>'LOS'))::numeric
                    WHEN btrim(coalesce(qr.core_data->'form_fields'->>'Length of Stay', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                         AND (btrim(qr.core_data->'form_fields'->>'Length of Stay'))::numeric BETWEEN 0 AND 365
                        THEN (btrim(qr.core_data->'form_fields'->>'Length of Stay'))::numeric
                    WHEN btrim(coalesce(qr.core_data->'form_fields'->>'Lenght of Stay', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                         AND (btrim(qr.core_data->'form_fields'->>'Lenght of Stay'))::numeric BETWEEN 0 AND 365
                        THEN (btrim(qr.core_data->'form_fields'->>'Lenght of Stay'))::numeric
                    ELSE NULL
                END,
                CASE
                    WHEN qr.period_start IS NOT NULL AND qr.period_end IS NOT NULL AND (qr.period_end - qr.period_start) BETWEEN 0 AND 365
                    THEN (qr.period_end - qr.period_start)::numeric
                    ELSE NULL
                END
            ) AS los_days,
            coalesce(
                NULLIF(btrim(qr.core_data->'form_fields'->>'Umur (Rumus)'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Usia'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Umur'), ''),
                NULLIF(btrim(qr.core_data->>'age'), '')
            ) AS raw_age,
            coalesce(
                NULLIF(btrim(qr.core_data->'form_fields'->>'Tanggal Lahir'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Tgl Lahir'), '')
            ) AS raw_dob,
            lower(coalesce(
                NULLIF(btrim(qr.core_data->'form_fields'->>'Jenis Kelamin'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'JK'), ''),
                NULLIF(btrim(qr.core_data->'form_fields'->>'Gender'), ''),
                NULLIF(btrim(qr.core_data->>'sex'), ''),
                NULLIF(btrim(qr.subject_json->>'jenis_kelamin'), ''),
                ''
            )) AS raw_gender
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    demo_norm AS (
        SELECT
            CASE
                WHEN b.raw_age IS NOT NULL AND b.raw_age ~ '^\s*[0-9]{1,3}' THEN
                    CASE
                        WHEN (regexp_match(b.raw_age, '^\s*([0-9]{1,3})'))[1]::INT BETWEEN 0 AND 120
                        THEN (regexp_match(b.raw_age, '^\s*([0-9]{1,3})'))[1]::INT
                        ELSE NULL
                    END
                WHEN b.raw_dob IS NOT NULL AND b.ep_date IS NOT NULL AND aureka_worksheets.fn_parse_date_safe(b.raw_dob) IS NOT NULL THEN
                    CASE
                        WHEN EXTRACT(YEAR FROM age(b.ep_date, aureka_worksheets.fn_parse_date_safe(b.raw_dob)))::INT BETWEEN 0 AND 120
                        THEN EXTRACT(YEAR FROM age(b.ep_date, aureka_worksheets.fn_parse_date_safe(b.raw_dob)))::INT
                        ELSE NULL
                    END
                ELSE NULL
            END AS age_years,
            CASE
                WHEN b.raw_gender ~ '^(l|laki|pria|male)' THEN 'Laki-Laki'
                WHEN b.raw_gender ~ '^(p|perempuan|wanita|female)' THEN 'Perempuan'
                ELSE NULL
            END AS gender_label
        FROM base b
    ),
    demo_stats AS (
        SELECT
            count(*)::INT AS total_population,
            count(*) FILTER (WHERE age_years IS NOT NULL)::INT AS age_recorded,
            count(*) FILTER (WHERE age_years IS NULL)::INT AS age_unrecorded,
            count(*) FILTER (WHERE gender_label IS NOT NULL)::INT AS gender_recorded,
            count(*) FILTER (WHERE gender_label IS NULL)::INT AS gender_unrecorded,
            count(*) FILTER (WHERE age_years = 0)::INT AS age_lt1,
            count(*) FILTER (WHERE age_years BETWEEN 1 AND 14)::INT AS age_1_14,
            count(*) FILTER (WHERE age_years BETWEEN 15 AND 24)::INT AS age_15_24,
            count(*) FILTER (WHERE age_years BETWEEN 25 AND 44)::INT AS age_25_44,
            count(*) FILTER (WHERE age_years BETWEEN 45 AND 64)::INT AS age_45_64,
            count(*) FILTER (WHERE age_years >= 65)::INT AS age_65p,
            count(*) FILTER (WHERE gender_label = 'Laki-Laki')::INT AS gender_male,
            count(*) FILTER (WHERE gender_label = 'Perempuan')::INT AS gender_female
        FROM demo_norm
    ),
    filtered AS MATERIALIZED (
        SELECT
            b.id,
            b.room_name,
            b.dpjp,
            b.raw_diag,
            b.los_days,
            lower(regexp_replace(coalesce(b.raw_diag, ''), '[^a-zA-Z0-9\s]', ' ', 'g')) AS norm_diag,
            coalesce(
                NULLIF((regexp_match(b.raw_icd, '([A-Z][0-9]{2}(?:\.[0-9A-Z]{1,2})?)'))[1], ''),
                NULLIF((regexp_match(upper(b.raw_diag), '\m([A-Z][0-9]{2}(?:\.[0-9A-Z]{1,2})?)\M'))[1], ''),
                ''
            ) AS explicit_code
        FROM base b
        WHERE b.raw_diag <> '' OR b.raw_icd <> ''
    ),
    distinct_diag AS (
        SELECT norm_diag, explicit_code, count(*)::INT AS ep_cnt
        FROM filtered
        GROUP BY 1, 2
    ),
    stage1 AS MATERIALIZED (
        SELECT
            d.norm_diag,
            d.explicit_code,
            d.ep_cnt,
            coalesce(mc_exp.code, syn.icd10_code) AS stage1_code,
            coalesce(mc_exp.group_3digit, mc_syn.group_3digit) AS group_3digit,
            coalesce(mc_exp.chapter_code, mc_syn.chapter_code) AS chapter_code,
            coalesce(mc_exp.chapter_name_id, mc_syn.chapter_name_id) AS chapter_name_id,
            coalesce(mc_exp.name_id, mc_syn.name_id) AS name_id,
            coalesce(mc_exp.default_smf, mc_syn.default_smf) AS default_smf
        FROM distinct_diag d
        LEFT JOIN LATERAL (
            SELECT m.*
            FROM aureka_quality.icd10_master_codes m
            WHERE d.explicit_code <> ''
              AND (m.code = d.explicit_code OR m.group_3digit = left(d.explicit_code, 3))
            ORDER BY (m.code = d.explicit_code) DESC, m.code ASC
            LIMIT 1
        ) mc_exp ON TRUE
        LEFT JOIN LATERAL (
            SELECT r.icd10_code
            FROM aureka_quality.icd10_synonym_rules r
            WHERE mc_exp.code IS NULL
              AND r.is_active = TRUE
              AND d.norm_diag <> ''
              AND position(lower(r.pattern) IN d.norm_diag) > 0
            ORDER BY r.priority DESC, length(r.pattern) DESC
            LIMIT 1
        ) syn ON TRUE
        LEFT JOIN aureka_quality.icd10_master_codes mc_syn ON mc_syn.code = syn.icd10_code
    ),
    fz_candidates AS MATERIALIZED (
        SELECT norm_diag, explicit_code
        FROM stage1
        WHERE stage1_code IS NULL
          AND length(btrim(norm_diag)) BETWEEN 4 AND 80
        ORDER BY ep_cnt DESC, norm_diag ASC
        LIMIT 500
    ),
    fz_matched AS MATERIALIZED (
        SELECT
            c.norm_diag,
            c.explicit_code,
            fz.code,
            fz.group_3digit,
            fz.chapter_code,
            fz.chapter_name_id,
            fz.name_id,
            fz.default_smf
        FROM fz_candidates c
        LEFT JOIN LATERAL (
            SELECT m.code, m.group_3digit, m.chapter_code, m.chapter_name_id, m.name_id, m.default_smf
            FROM aureka_quality.icd10_master_codes m
            WHERE lower(m.name_id) OPERATOR(extensions.%) btrim(c.norm_diag)
              AND extensions.similarity(lower(m.name_id), btrim(c.norm_diag)) >= 0.45
            ORDER BY extensions.similarity(lower(m.name_id), btrim(c.norm_diag)) DESC
            LIMIT 1
        ) fz ON TRUE
    ),
    resolved_diag AS (
        SELECT
            s.norm_diag,
            s.explicit_code,
            coalesce(s.stage1_code, fm.code) AS resolved_code,
            coalesce(s.group_3digit, fm.group_3digit) AS group_3digit,
            coalesce(s.chapter_code, fm.chapter_code) AS chapter_code,
            coalesce(s.chapter_name_id, fm.chapter_name_id) AS chapter_name_id,
            coalesce(s.name_id, fm.name_id) AS name_id,
            coalesce(s.default_smf, fm.default_smf) AS default_smf
        FROM stage1 s
        LEFT JOIN fz_matched fm
          ON fm.norm_diag = s.norm_diag
         AND fm.explicit_code = s.explicit_code
    ),
    matched AS MATERIALIZED (
        SELECT
            f.id,
            f.room_name,
            f.dpjp,
            f.raw_diag,
            f.los_days,
            rd.resolved_code,
            rd.group_3digit,
            rd.chapter_code,
            rd.chapter_name_id,
            rd.name_id,
            coalesce(
                CASE
                    WHEN f.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                    WHEN f.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                    WHEN f.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                    WHEN f.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                    WHEN f.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                    WHEN f.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                    WHEN f.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                    WHEN f.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                    WHEN f.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                    WHEN f.dpjp ~* 'Sp\.U' THEN 'SMF Urologi'
                    WHEN f.dpjp ~* 'Sp\.M' THEN 'SMF Ilmu Penyakit Mata'
                    WHEN f.dpjp ~* 'Sp\.THT' THEN 'SMF THT-KL'
                    WHEN f.dpjp ~* 'Sp\.(KK|DV)' THEN 'SMF Kulit & Kelamin'
                    WHEN f.dpjp ~* 'Sp\.KJ' THEN 'SMF Kedokteran Jiwa (Psikiatri)'
                    ELSE NULL
                END,
                rd.default_smf,
                'Umum / Lintas SMF'
            ) AS smf
        FROM filtered f
        JOIN resolved_diag rd
          ON rd.norm_diag = f.norm_diag
         AND rd.explicit_code = f.explicit_code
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
        'engine', 'deterministic_icd10_pgtrgm_v4',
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
        ), '[]'::jsonb),
        'demographics', jsonb_build_object(
            'total_population', ds.total_population,
            'age_recorded', ds.age_recorded,
            'age_unrecorded', ds.age_unrecorded,
            'age_groups', jsonb_build_array(
                jsonb_build_object('label', '< 1 thn (Bayi)', 'count', ds.age_lt1),
                jsonb_build_object('label', '1–14 thn (Anak)', 'count', ds.age_1_14),
                jsonb_build_object('label', '15–24 thn (Remaja)', 'count', ds.age_15_24),
                jsonb_build_object('label', '25–44 thn (Dewasa Muda)', 'count', ds.age_25_44),
                jsonb_build_object('label', '45–64 thn (Dewasa)', 'count', ds.age_45_64),
                jsonb_build_object('label', '≥ 65 thn (Lansia)', 'count', ds.age_65p)
            ),
            'gender_recorded', ds.gender_recorded,
            'gender_unrecorded', ds.gender_unrecorded,
            'gender', jsonb_build_array(
                jsonb_build_object('label', 'Laki-Laki', 'count', ds.gender_male),
                jsonb_build_object('label', 'Perempuan', 'count', ds.gender_female)
            )
        )
    )
    INTO v_result
    FROM totals t CROSS JOIN demo_stats ds;

    RETURN v_result;
END
$fn$;

-- ----------------------------------------------------------------------------
-- 2. RPC: Length of Stay (LOS) — Inpatient-only Guard & Prolonged >7 hr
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
    v_is_outpatient BOOLEAN := FALSE;
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    IF v_room_id IS NOT NULL THEN
        SELECT lower(coalesce(name, '')) ~ '(rawat jalan|poli|farmasi|lab|radiologi|gizi|rehab|ambulance|rekam medis|informasi|informatika|manajemen|komite|satuan|promosi|hemodialisis|igd|gawat darurat)'
          INTO v_is_outpatient
          FROM public.master_rooms
         WHERE id = v_room_id;
        v_is_outpatient := coalesce(v_is_outpatient, FALSE);
    END IF;

    IF v_is_outpatient THEN
        RETURN jsonb_build_object(
            'status', 200,
            'engine', 'deterministic_los_v4',
            'cohort', v_cohort,
            'is_outpatient_unit', TRUE,
            'count', 0,
            'mean', 0,
            'median', 0,
            'p25', 0,
            'p75', 0,
            'total_patient_days', 0,
            'excess_bed_days', 0,
            'prolonged_gt7', 0,
            'long_stay_8', 0,
            'long_stay_14', 0,
            'bands', '[]'::jsonb,
            'spc', jsonb_build_object('mean', 0, 'sd', 0, 'ucl', 0, 'lcl', 0),
            'monthly_trend', '[]'::jsonb,
            'by_ward', '[]'::jsonb,
            'by_icd_smf', '[]'::jsonb
        );
    END IF;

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
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Status Pulang','Cara Pulang','discharge_status']),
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
          AND lower(coalesce(mr.name, '')) !~ '(rawat jalan|poli|farmasi|lab|radiologi|gizi|rehab|ambulance|rekam medis|informasi|informatika|manajemen|komite|satuan|promosi)'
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
            count(*) FILTER (WHERE los_days > 7)::INT AS prolonged_gt7,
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
            ('8–13 hari (>7 hr)', 4),
            ('≥ 14 hari (>7 hr)', 5)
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
        'engine', 'deterministic_los_v4',
        'cohort', v_cohort,
        'is_outpatient_unit', FALSE,
        'count', k.cnt,
        'mean', k.mean_los,
        'median', k.median_los,
        'p25', k.p25_los,
        'p75', k.p75_los,
        'total_patient_days', k.total_patient_days,
        'excess_bed_days', k.excess_bed_days,
        'prolonged_gt7', k.prolonged_gt7,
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
-- 3. RPC: Readmisi 30 Hari — adds by_unit (ruangan dengan readmisi tertinggi)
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
    unit_eligible AS (
        SELECT room_name, count(*)::INT AS eligible
        FROM ep
        GROUP BY room_name
    ),
    unit_cases AS (
        SELECT room_name, count(*)::INT AS cases
        FROM pairs
        WHERE gap_days BETWEEN 1 AND 30
        GROUP BY room_name
    ),
    by_unit AS (
        SELECT
            ue.room_name,
            coalesce(uc.cases, 0)::INT AS cases,
            ue.eligible,
            CASE WHEN ue.eligible > 0 THEN round((coalesce(uc.cases, 0)::numeric / ue.eligible::numeric) * 100.0, 2) ELSE 0.0 END AS rate_pct
        FROM unit_eligible ue
        LEFT JOIN unit_cases uc ON uc.room_name = ue.room_name
        WHERE coalesce(uc.cases, 0) > 0
        ORDER BY cases DESC, ue.eligible DESC
        LIMIT 15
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
        'engine', 'deterministic_readmisi_v4',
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
        'by_unit', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'cases', cases, 'eligible', eligible, 'rate_pct', rate_pct
        )) FROM by_unit), '[]'::jsonb),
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
-- 4. RPC: Discharge & Alur Perpindahan Pasien (no 'Tujuan' in raw_status!)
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
            CASE
                WHEN lower(coalesce(mr.name, '')) ~ '(igd|gawat darurat)' THEN 'IGD'
                WHEN lower(coalesce(mr.name, '')) ~ '(icu|hcu|nicu|picu|iccu|intensif)' THEN 'ICU / Intensif'
                WHEN lower(coalesce(mr.name, '')) ~ '(poli|rawat jalan|rajal|farmasi|lab|radiologi|gizi|rehab|hemodialisis|ambulance|rekam medis|informasi|informatika|manajemen|komite|satuan|promosi)'
                    THEN 'Rawat Jalan / Penunjang'
                ELSE 'Rawat Inap'
            END AS stage_label,
            coalesce(
                aureka_worksheets.fn_parse_date_safe(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tanggal Keluar','Tanggal Pulang','Tgl Keluar'])),
                qr.period_end,
                qr.record_date,
                qr.created_at::date
            ) AS dis_date,
            coalesce(
                aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Status Pulang','Cara Pulang','discharge_status']),
                NULLIF(btrim(qr.subject_json->>'discharge_status'), ''),
                ''
            ) AS raw_status,
            coalesce(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Asal Ruangan','Asal Kedatangan']), '') AS asal_ruangan,
            coalesce(aureka_worksheets.fn_extract_ff(qr.core_data, ARRAY['Tujuan']), '') AS tujuan_ruangan,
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
    stage_agg AS (
        SELECT s.label, s.ord, count(r.id)::INT AS cnt
        FROM (VALUES ('IGD', 1), ('Rawat Inap', 2), ('ICU / Intensif', 3), ('Rawat Jalan / Penunjang', 4)) AS s(label, ord)
        LEFT JOIN raw_ep r ON r.stage_label = s.label
        GROUP BY 1, 2
        ORDER BY 2
    ),
    flow_edges AS (
        SELECT btrim(asal_ruangan) AS from_unit, btrim(room_name) AS to_unit
        FROM raw_ep
        WHERE btrim(asal_ruangan) <> ''
          AND lower(btrim(asal_ruangan)) <> lower(btrim(room_name))
        UNION ALL
        SELECT btrim(room_name) AS from_unit, btrim(tujuan_ruangan) AS to_unit
        FROM raw_ep
        WHERE btrim(tujuan_ruangan) <> ''
          AND lower(btrim(tujuan_ruangan)) <> lower(btrim(room_name))
    ),
    patient_flows AS (
        SELECT from_unit, to_unit, count(*)::INT AS cnt
        FROM flow_edges
        GROUP BY 1, 2
        ORDER BY cnt DESC, from_unit ASC, to_unit ASC
        LIMIT 15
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
        'engine', 'deterministic_discharge_v4',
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
        'stage_summary', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'count', cnt) ORDER BY ord) FROM stage_agg), '[]'::jsonb),
        'patient_flows', coalesce((SELECT jsonb_agg(jsonb_build_object('from_unit', from_unit, 'to_unit', to_unit, 'count', cnt)) FROM patient_flows), '[]'::jsonb),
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

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'aureka_worksheets.rpc_pola_perawatan_diagnosis(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_los(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_readmisi(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_discharge(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
