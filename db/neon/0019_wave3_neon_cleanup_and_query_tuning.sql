DROP SCHEMA IF EXISTS neon_auth_failed_provision_20261210 RESTRICT;
DROP SCHEMA IF EXISTS neon_auth_legacy RESTRICT;
DROP SCHEMA IF EXISTS neon_auth_pre_managed_20261210 RESTRICT;
DROP SCHEMA IF EXISTS neon_auth_preserved_20261211_1422 RESTRICT;
DROP SCHEMA IF EXISTS neon_auth_preserved_c834b966 RESTRICT;
DROP SCHEMA IF EXISTS neon_auth_retry_20261211 RESTRICT;

DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.candidate_responses_record;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.quality_records_grain_created_cursor_idx;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.candidate_records_scope;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.candidate_responses_indicator;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_quality_records_patient_name_lower;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_qi_records_entered_by;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.aureka_fk_quality_records_validated_by_idx;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_quality_records_1838384e958b;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_qi_records_date;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_qi_responses_pending;

DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_spm_indicators_41131b0cef8d;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_spm_indicators_bb9d6db3b011;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_spm_indicators_f2fb1cffb3b2;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_nara_icd10_dictionary_a840bdadce80;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_nara_icd10_dictionary_d0b9dbb49cb4;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_nara_icd10_dictionary_ff6f1c0f7bef;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_clinical_pathway_audits_14a3f00dab27;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.idx_fk_clinical_pathway_audits_cddc24a5ad36;
DROP INDEX CONCURRENTLY IF EXISTS aureka_system.idx_fk_education_participants_a0b8229613ac;
DROP INDEX CONCURRENTLY IF EXISTS aureka_system.idx_knowledge_chunks_search_vec;
DROP INDEX CONCURRENTLY IF EXISTS aureka_patient_safety.public_incident_reports_status_idx;

CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS uq_quality_records_excel_source_row_consolidated
    ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key)
    WHERE subject_key LIKE 'excel-pmkp-%'
      AND status <> 'archived'
      AND archived_at IS NULL;

DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_ambulance_excel_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_complaint_excel_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_gizi_excel_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_ibs_excel_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_icu_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_igd_excel_row_2026;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_isolasi_inpatient_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_it_excel_source_no;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_laboratorium_excel_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_nicu_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_nifas_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_pediatric_inpatient_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_penyakit_dalam_inpatient_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_perinatology_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_ponek_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_rekam_medis_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_saraf_inpatient_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_surgical_inpatient_excel_source_row;
DROP INDEX CONCURRENTLY IF EXISTS aureka_quality.uq_quality_records_timkordik_excel_source_no;

CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_icd10_master_codes_group_3digit
    ON aureka_quality.icd10_master_codes USING btree (group_3digit);

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_diagnosis(p_hash text, p_payload jsonb DEFAULT '{}'::jsonb)
RETURNS jsonb
LANGUAGE plpgsql
STABLE SECURITY DEFINER
SET search_path TO 'pg_catalog', 'extensions', 'public'
AS $function$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH active_synonyms AS MATERIALIZED (
        SELECT
            r.icd10_code,
            lower(r.pattern) AS pat_lower,
            r.priority,
            length(r.pattern) AS pat_len
        FROM aureka_quality.icd10_synonym_rules r
        WHERE r.is_active = TRUE
    ),
    master_codes AS MATERIALIZED (
        SELECT
            m.code,
            m.group_3digit,
            m.chapter_code,
            m.chapter_name_id,
            m.name_id,
            m.default_smf,
            lower(m.name_id) AS name_lower
        FROM aureka_quality.icd10_master_codes m
    ),
    rooms_lut AS MATERIALIZED (
        SELECT mr.id, mr.name
        FROM public.master_rooms mr
    ),
    base AS MATERIALIZED (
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
        LEFT JOIN rooms_lut mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND (
              qr.profile_year = v_year
              OR (qr.profile_year IS NULL AND EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_year)
          )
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
            FROM master_codes m
            WHERE d.explicit_code <> ''
              AND (m.code = d.explicit_code OR m.group_3digit = left(d.explicit_code, 3))
            ORDER BY (m.code = d.explicit_code) DESC, m.code ASC
            LIMIT 1
        ) mc_exp ON TRUE
        LEFT JOIN LATERAL (
            SELECT r.icd10_code
            FROM active_synonyms r
            WHERE mc_exp.code IS NULL
              AND d.norm_diag <> ''
              AND position(r.pat_lower IN d.norm_diag) > 0
            ORDER BY r.priority DESC, r.pat_len DESC
            LIMIT 1
        ) syn ON TRUE
        LEFT JOIN master_codes mc_syn ON mc_syn.code = syn.icd10_code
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
            FROM master_codes m
            WHERE m.name_lower OPERATOR(extensions.%) btrim(c.norm_diag)
              AND extensions.similarity(m.name_lower, btrim(c.norm_diag)) >= 0.45
            ORDER BY extensions.similarity(m.name_lower, btrim(c.norm_diag)) DESC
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
        'engine', 'deterministic_icd10_pgtrgm_v5',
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
$function$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_pola_perawatan_diagnosis(text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_pola_perawatan_diagnosis(text, jsonb) TO aureka_worksheet_runtime;
