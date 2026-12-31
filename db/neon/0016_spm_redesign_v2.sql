-- 0016_spm_redesign_v2.sql
-- Additive, idempotent migration for SPM Engine v2, 11 Excel master fixes,
-- Auto-Sync Indikator Mutu (Tier 1 & Tier 2), real Neon schema alignment,
-- and atomic batch Excel import RPCs.

BEGIN;

-- 1. Unique index for idempotent monthly upserts (room_id is bigint on Neon)
CREATE UNIQUE INDEX IF NOT EXISTS spm_monthly_measurements_ind_yr_mo_room_uidx
    ON aureka_quality.spm_monthly_measurements (
        indicator_id,
        profile_year,
        period_month,
        coalesce(room_id, 0::bigint)
    );

-- 2. Master 98 Indicators: Fix 11 Excel Target & Unit Bugs + Normalize Ratios
-- Keep 0..1 scale with multiplier=1 for ratios, 100 for SPM-066, 1000 for SPM-007,
-- minutes for SPM-087, and tim for SPM-004.
UPDATE aureka_quality.spm_indicators
   SET target_operator = '≥',
       target_value = 1,
       target_text = '100%',
       unit_of_measure = 'persen',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"ratio","multiplier":1,"aggregation":"weighted_ratio","result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-092';

UPDATE aureka_quality.spm_indicators
   SET target_operator = '≤',
       target_value = 120,
       target_text = '≤ 2 Jam',
       unit_of_measure = 'minutes',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"time_average","input_unit":"minutes","multiplier":1,"aggregation":"weighted_mean","result_unit":"minutes"}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-087';

UPDATE aureka_quality.spm_indicators
   SET target_operator = '≤',
       target_value = 2,
       target_text = '≤ 2‰',
       unit_of_measure = 'per_mille',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"ratio","multiplier":1000,"aggregation":"weighted_ratio","result_unit":"per_mille"}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-007';

UPDATE aureka_quality.spm_indicators
   SET target_operator = '≥',
       target_value = 1,
       target_text = '1 Tim',
       unit_of_measure = 'tim',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"manual_value","multiplier":1,"aggregation":"monthly_average","result_unit":"tim"}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-004';

UPDATE aureka_quality.spm_indicators
   SET target_operator = '≥',
       target_value = 1,
       target_text = '100% (4 Layanan)',
       unit_of_measure = 'persen',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"ratio","multiplier":1,"aggregation":"weighted_ratio","result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE code IN ('SPM-010', 'SPM-011', 'SPM-018', 'SPM-027');

UPDATE aureka_quality.spm_indicators
   SET target_operator = '≥',
       target_value = 1,
       target_text = 'Tersedia (100%)',
       unit_of_measure = 'persen',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"ratio","multiplier":1,"aggregation":"weighted_ratio","result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-040';

UPDATE aureka_quality.spm_indicators
   SET target_operator = '=',
       target_value = 0,
       target_text = '0%',
       unit_of_measure = 'persen',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"ratio","multiplier":1,"aggregation":"weighted_ratio","result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE code IN ('SPM-033', 'SPM-034', 'SPM-035', 'SPM-036');

UPDATE aureka_quality.spm_indicators
   SET target_operator = '≤',
       target_value = 20,
       target_text = '≤ 20%',
       unit_of_measure = 'persen',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"ratio","multiplier":100,"aggregation":"weighted_ratio","result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-066';

UPDATE aureka_quality.spm_indicators
   SET unit_of_measure = 'persen',
       target_operator = '≥',
       target_value = 1,
       target_text = '100%',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"method":"lab_thresholds","multiplier":1,"thresholds":{"bod_max":30,"cod_max":80,"tss_max":30,"ph_min":6.0,"ph_max":9.0}}'::jsonb,
       updated_at = now()
 WHERE code = 'SPM-073';

-- Normalize all remaining target_value = 1 ratio indicators (including unit_of_measure = 'nilai')
UPDATE aureka_quality.spm_indicators
   SET unit_of_measure = 'persen',
       target_operator = '≥',
       target_value = 1,
       target_text = '100%',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"multiplier":1,"result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE code NOT IN ('SPM-004', 'SPM-010', 'SPM-011', 'SPM-018', 'SPM-027', 'SPM-040', 'SPM-073', 'SPM-092')
   AND target_value = 1
   AND lower(coalesce(unit_of_measure, '')) IN ('', 'nilai', 'rasio', 'proporsi', 'proportion', 'persen', 'percentage', '%');

-- Normalize all remaining decimal proporsi indicators (0 < target_value < 1)
UPDATE aureka_quality.spm_indicators
   SET unit_of_measure = 'persen',
       target_text = coalesce(target_operator, '≤') || ' '
           || rtrim(to_char(target_value * 100, 'FM999990.9999'), '.')
           || '%',
       calculation_config = coalesce(calculation_config, '{}'::jsonb)
           || '{"multiplier":1,"result_unit":"persen"}'::jsonb,
       updated_at = now()
 WHERE target_value > 0
   AND target_value < 1
   AND lower(coalesce(unit_of_measure, '')) IN ('proporsi', 'proportion', 'rasio', 'persen', 'percentage', '%', 'nilai');

-- Format SKM target_text cleanly when stored as bare number (e.g. 70, 80, 90)
UPDATE aureka_quality.spm_indicators
   SET target_text = coalesce(target_operator, '≥') || ' '
           || rtrim(to_char(target_value, 'FM999990.9999'), '.'),
       updated_at = now()
 WHERE calculation_config->>'method' = 'score_to_percent'
   AND target_value IS NOT NULL
   AND coalesce(target_text, '') ~ '^[0-9]+(\.[0-9]+)?$';

-- 3. Configure Auto-Sync Indikator Mutu (Tier 1 active default + Tier 2 hybrid optional)
-- Merge source_config to preserve existing keys (e.g. source_room_ids on SPM-019/SPM-022).
-- Guard on NOT (source_config ? 'tier') so admin toggles persist across re-runs.
UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1,
           'enabled', true,
           'transform', 'weighted_multi_unit',
           'quality_codes', jsonb_build_array('14.4','18.4','19.8','20.8','22.7','23.5','24.8','25.12','26.7','27.9','37.6'),
           'label', 'Jam Visite Spesialis (11 Unit)'
       ),
       updated_at = now()
 WHERE code = 'SPM-019' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'time_average',
           'quality_codes', jsonb_build_array('6.7'), 'label', 'Waktu Tanggap Dokter IGD (6.7)'
       ),
       updated_at = now()
 WHERE code = 'SPM-005' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'time_average',
           'quality_codes', jsonb_build_array('11.1'), 'label', 'Waktu Tunggu Rawat Jalan (11.1 INM)'
       ),
       updated_at = now()
 WHERE code = 'SPM-013' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'direct_ratio',
           'quality_codes', jsonb_build_array('10.4'), 'label', 'Pengulangan Radiologi Rontgen (10.4)'
       ),
       updated_at = now()
 WHERE code = 'SPM-051' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'direct_ratio',
           'quality_codes', jsonb_build_array('12.2'), 'label', 'Drop Out Rehab Medik (12.2)'
       ),
       updated_at = now()
 WHERE code = 'SPM-057' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'complement_ratio',
           'quality_codes', jsonb_build_array('12.4'), 'label', 'Kejadian Salah Tindakan Rehab (12.4)'
       ),
       updated_at = now()
 WHERE code = 'SPM-058' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'direct_ratio',
           'quality_codes', jsonb_build_array('5.4'),
           'selected_code', '5.4',
           'options', jsonb_build_array('5.4', '5.5'),
           'label', 'Resep Sesuai Formularium (5.4 Fornas / 5.5 ForRS)'
       ),
       updated_at = now()
 WHERE code = 'SPM-064' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'complement_ratio',
           'quality_codes', jsonb_build_array('13.2'), 'label', 'Ketidaklengkapan Catatan Medis (13.2)'
       ),
       updated_at = now()
 WHERE code = 'SPM-069' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 1, 'enabled', true, 'transform', 'complement_ratio',
           'quality_codes', jsonb_build_array('3.1'), 'label', 'Keterlambatan Ambulance (3.1)'
       ),
       updated_at = now()
 WHERE code = 'SPM-086' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_mode = 'quality_denominator_linked',
       source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 2, 'enabled', false, 'transform', 'denominator_only',
           'quality_codes', jsonb_build_array('14.4','18.4','19.8','20.8','22.7','23.5','24.8','25.12','26.7','27.9','37.6'),
           'ikp_crosscheck', true, 'label', 'Pasien Jatuh Cacat/Mati (Hybrid IKP)'
       ),
       updated_at = now()
 WHERE code = 'SPM-022' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 2, 'enabled', false, 'transform', 'direct_ratio',
           'quality_codes', jsonb_build_array('4.4'),
           'ikp_crosscheck', true, 'label', 'Operasi Salah Sisi (4.4 IBS + IKP)'
       ),
       updated_at = now()
 WHERE code = 'SPM-033' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

UPDATE aureka_quality.spm_indicators
   SET source_config = coalesce(source_config, '{}'::jsonb) || jsonb_build_object(
           'tier', 2, 'enabled', false, 'transform', 'skm_linked',
           'quality_codes', jsonb_build_array('17.1'), 'label', 'Kepuasan Pelanggan (17.1 INM)'
       ),
       updated_at = now()
 WHERE code = 'SPM-006' AND NOT (coalesce(source_config, '{}'::jsonb) ? 'tier');

-- 4. Upgraded rpc_ops_spm_list: real quality_records join & per-code metric extraction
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
    v_year integer := CASE WHEN (p_payload->>'profile_year') ~ '^[0-9]{4}$' THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_ind_year integer;
    v_rows jsonb;
    v_quality_live jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF EXISTS (SELECT 1 FROM aureka_quality.spm_indicators WHERE is_active AND profile_year = v_year) THEN
        v_ind_year := v_year;
    ELSE
        SELECT coalesce(max(profile_year), v_year) INTO v_ind_year
          FROM aureka_quality.spm_indicators
         WHERE is_active;
    END IF;

    -- Read-only live bridge from Indikator Mutu (quality_records + quality_record_responses)
    WITH q_monthly AS (
        SELECT
            p.code AS q_code,
            p.room_id,
            coalesce(rm.code, '') AS room_code,
            coalesce(rm.name, 'Unit') AS room_name,
            EXTRACT(MONTH FROM coalesce(qr.record_date, qr.created_at::date))::integer AS month,
            CASE
                WHEN p.code IN ('10.4', '5.4', '5.5') THEN
                    coalesce(sum((r.raw_value->>'numerator')::numeric) FILTER (
                        WHERE (r.raw_value->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$'
                          AND (r.raw_value->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$'
                    ), 0)
                WHEN p.code = '11.1' THEN
                    coalesce(sum((r.raw_value->>'minutes')::numeric) FILTER (
                        WHERE (r.raw_value->>'minutes') ~ '^[0-9]+(\.[0-9]+)?$'
                    ), 0)
                WHEN p.code IN ('12.2', '12.4', '13.2', '3.1') THEN
                    count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (2, 3))::numeric
                ELSE
                    count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) = 1)::numeric
            END AS num,
            CASE
                WHEN p.code IN ('10.4', '5.4', '5.5') THEN
                    coalesce(sum((r.raw_value->>'denominator')::numeric) FILTER (
                        WHERE (r.raw_value->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$'
                          AND (r.raw_value->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$'
                    ), 0)
                WHEN p.code = '11.1' THEN
                    count(r.id) FILTER (
                        WHERE (r.raw_value->>'minutes') ~ '^[0-9]+(\.[0-9]+)?$'
                    )::numeric
                ELSE
                    count(r.id) FILTER (WHERE coalesce(r.classified_code, r.response_code) IN (1, 2, 3))::numeric
            END AS den,
            CASE
                WHEN p.code IN ('10.4', '5.4', '5.5') THEN 'raw_ratio'
                WHEN p.code = '11.1' THEN 'time_average'
                WHEN p.code IN ('12.2', '12.4', '13.2', '3.1') THEN 'event_ratio'
                WHEN p.code = '6.7' THEN 'compliance_ratio'
                ELSE 'code1_ratio'
            END AS metric_kind
          FROM aureka_quality.indicator_profiles p
          JOIN aureka_quality.quality_record_responses r ON r.indicator_id = p.id
          JOIN aureka_quality.quality_records qr ON qr.id = r.record_id
          LEFT JOIN public.master_rooms rm ON rm.id = p.room_id
         WHERE p.profile_year = v_year
           AND qr.status IN ('ready', 'validated')
           AND qr.archived_at IS NULL
           AND p.code IN (
               '14.4','18.4','19.8','20.8','22.7','23.5','24.8','25.12','26.7','27.9','37.6',
               '6.7','11.1','10.4','12.2','12.4','5.4','5.5','13.2','3.1','4.4','17.1'
           )
         GROUP BY p.code, p.room_id, rm.code, rm.name, EXTRACT(MONTH FROM coalesce(qr.record_date, qr.created_at::date))::integer
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'code', q_code,
        'room_id', room_id,
        'room_code', room_code,
        'room_name', room_name,
        'month', month,
        'numerator', num,
        'denominator', den,
        'metric_kind', metric_kind
    )), '[]'::jsonb)
      INTO v_quality_live
      FROM q_monthly
     WHERE den > 0;

    WITH meas_by_ind AS (
        SELECT
            m.indicator_id,
            jsonb_agg(jsonb_build_object(
                'id', m.id,
                'month', m.period_month,
                'room_id', m.room_id,
                'room_code', coalesce(rm.code, ''),
                'room_name', coalesce(rm.name, ''),
                'input_json', m.input_json,
                'status', m.status,
                'notes', coalesce(m.notes, '')
            ) ORDER BY m.period_month, m.room_id NULLS FIRST) AS measurements
          FROM aureka_quality.spm_monthly_measurements m
          LEFT JOIN public.master_rooms rm ON rm.id = m.room_id
         WHERE m.profile_year = v_year
         GROUP BY m.indicator_id
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'code', s.code,
        'group_order', s.group_order,
        'indicator_order', s.indicator_order,
        'group_name', s.group_name,
        'title', s.title,
        'target_operator', coalesce(s.target_operator, '≥'),
        'target_value', s.target_value,
        'target_text', coalesce(s.target_text, ''),
        'unit_of_measure', coalesce(s.unit_of_measure, 'persen'),
        'calculation_config', coalesce(s.calculation_config, '{}'::jsonb),
        'source_mode', s.source_mode,
        'source_config', coalesce(s.source_config, '{}'::jsonb),
        'owner_room_id', s.owner_room_id,
        'room_name', coalesce(rm.name, 'Lintas Unit'),
        'measurements', coalesce(mb.measurements, '[]'::jsonb)
    ) ORDER BY s.group_order, s.indicator_order), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.spm_indicators s
      LEFT JOIN public.master_rooms rm ON rm.id = s.owner_room_id
      LEFT JOIN meas_by_ind mb ON mb.indicator_id = s.id
     WHERE s.is_active
       AND s.profile_year = v_ind_year;

    RETURN jsonb_build_object(
        'status', 200,
        'profile_year', v_year,
        'rows', v_rows,
        'quality_live', v_quality_live
    );
END
$fn$;

-- 5. Upgraded rpc_ops_spm_save: bigint room_id / room_code lookup + Auto-Sync lock + upsert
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
    v_ind record;
    v_year integer := CASE WHEN (p_payload->>'profile_year') ~ '^[0-9]{4}$' THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_month int2 := CASE WHEN (p_payload->>'period_month') ~ '^[0-9]+$' THEN LEAST(GREATEST((p_payload->>'period_month')::smallint, 1), 12) ELSE EXTRACT(MONTH FROM CURRENT_DATE)::smallint END;
    v_room_id bigint := NULL;
    v_room_code text := NULLIF(btrim(coalesce(p_payload->>'room_code', '')), '');
    v_input jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF (p_payload->>'indicator_id') ~ '^[0-9a-f-]{36}$' THEN
        SELECT * INTO v_ind FROM aureka_quality.spm_indicators WHERE id = (p_payload->>'indicator_id')::uuid LIMIT 1;
    ELSIF NULLIF(btrim(coalesce(p_payload->>'code', '')), '') IS NOT NULL THEN
        SELECT * INTO v_ind
          FROM aureka_quality.spm_indicators
         WHERE code = btrim(p_payload->>'code')
           AND is_active
         ORDER BY (profile_year = v_year) DESC, profile_year DESC
         LIMIT 1;
    END IF;
    IF v_ind.id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Indikator SPM wajib dipilih.');
    END IF;

    IF v_ind.source_mode = 'quality_linked'
       AND coalesce((v_ind.source_config->>'enabled')::boolean, true) THEN
        RETURN jsonb_build_object('status', 409, 'error', 'Indikator terkunci oleh Auto-Sync Indikator Mutu. Nonaktifkan sync di Tab Konfigurasi untuk input manual.');
    END IF;

    IF (p_payload->>'room_id') ~ '^[0-9]+$' THEN
        v_room_id := (p_payload->>'room_id')::bigint;
    ELSIF v_room_code IS NOT NULL THEN
        SELECT id INTO v_room_id
          FROM public.master_rooms
         WHERE upper(code) = upper(v_room_code)
         LIMIT 1;
    END IF;

    IF jsonb_typeof(p_payload->'input_json') = 'object' THEN
        v_input := p_payload->'input_json';
    ELSE
        v_input := jsonb_strip_nulls(jsonb_build_object(
            'numerator', CASE WHEN (p_payload->>'numerator') ~ '^-?[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'numerator')::numeric ELSE NULL END,
            'denominator', CASE WHEN (p_payload->>'denominator') ~ '^-?[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'denominator')::numeric ELSE NULL END,
            'value', CASE WHEN (p_payload->>'value') ~ '^-?[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'value')::numeric ELSE NULL END,
            'score_mean', CASE WHEN (p_payload->>'score_mean') ~ '^-?[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'score_mean')::numeric ELSE NULL END,
            'respondents', CASE WHEN (p_payload->>'respondents') ~ '^-?[0-9]+(\.[0-9]+)?$' THEN (p_payload->>'respondents')::numeric ELSE NULL END,
            'lab_params', CASE WHEN jsonb_typeof(p_payload->'lab_params') = 'object' THEN p_payload->'lab_params' ELSE NULL END,
            'causes', CASE WHEN jsonb_typeof(p_payload->'causes') = 'object' THEN p_payload->'causes' ELSE NULL END
        ));
    END IF;

    INSERT INTO aureka_quality.spm_monthly_measurements (
        indicator_id, profile_year, period_month, room_id, input_json, status, notes, entered_by, updated_by
    ) VALUES (
        v_ind.id, v_year, v_month, v_room_id, v_input,
        'submitted', coalesce(p_payload->>'notes', ''), ctx.actor_id, ctx.actor_id
    )
    ON CONFLICT (indicator_id, profile_year, period_month, coalesce(room_id, 0::bigint))
    DO UPDATE SET
        input_json = EXCLUDED.input_json,
        status = 'submitted',
        notes = EXCLUDED.notes,
        updated_by = EXCLUDED.updated_by,
        updated_at = now()
    RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'message', 'Pengukuran SPM bulanan berhasil disimpan.');
END
$fn$;

-- 6. Atomic Batch Excel Import RPC (bigint room_id / room_code lookup + skips Auto-Sync)
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_spm_import(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year integer := CASE WHEN (p_payload->>'profile_year') ~ '^[0-9]{4}$' THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_item jsonb;
    v_ind record;
    v_room_id bigint;
    v_room_code text;
    v_month int2;
    v_imported integer := 0;
    v_skipped integer := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF jsonb_typeof(p_payload->'items') <> 'array' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Payload items impor tidak valid.');
    END IF;

    FOR v_item IN SELECT * FROM jsonb_array_elements(p_payload->'items') LOOP
        SELECT * INTO v_ind
          FROM aureka_quality.spm_indicators
         WHERE code = btrim(coalesce(v_item->>'code', ''))
           AND is_active
         ORDER BY (profile_year = v_year) DESC, profile_year DESC
         LIMIT 1;
        IF v_ind.id IS NULL THEN
            CONTINUE;
        END IF;

        IF v_ind.source_mode = 'quality_linked'
           AND coalesce((v_ind.source_config->>'enabled')::boolean, true) THEN
            v_skipped := v_skipped + 1;
            CONTINUE;
        END IF;

        v_month := LEAST(GREATEST(coalesce((v_item->>'period_month')::smallint, 1), 1), 12);
        v_room_id := NULL;
        v_room_code := NULLIF(btrim(coalesce(v_item->>'room_code', v_item->'input_json'->>'room_code', '')), '');
        IF (v_item->>'room_id') ~ '^[0-9]+$' THEN
            v_room_id := (v_item->>'room_id')::bigint;
        ELSIF v_room_code IS NOT NULL THEN
            SELECT id INTO v_room_id
              FROM public.master_rooms
             WHERE upper(code) = upper(v_room_code)
             LIMIT 1;
        END IF;

        INSERT INTO aureka_quality.spm_monthly_measurements (
            indicator_id, profile_year, period_month, room_id, input_json, status, notes, entered_by, updated_by
        ) VALUES (
            v_ind.id, v_year, v_month, v_room_id,
            coalesce(v_item->'input_json', '{}'::jsonb),
            'submitted', coalesce(v_item->>'notes', 'Impor Excel SPM'), ctx.actor_id, ctx.actor_id
        )
        ON CONFLICT (indicator_id, profile_year, period_month, coalesce(room_id, 0::bigint))
        DO UPDATE SET
            input_json = EXCLUDED.input_json,
            notes = EXCLUDED.notes,
            updated_by = EXCLUDED.updated_by,
            updated_at = now();

        v_imported := v_imported + 1;
    END LOOP;

    RETURN jsonb_build_object(
        'status', 200,
        'imported', v_imported,
        'skipped_autosync', v_skipped,
        'message', format('Impor selesai: %s nilai tersimpan, %s dilewati (proteksi Auto-Sync).', v_imported, v_skipped)
    );
END
$fn$;

-- 7. Auto-Sync Configuration Toggle RPC (Tier 1 & Tier 2 + SPM-064 5.4/5.5 selector)
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_spm_sync_config(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_code text := btrim(coalesce(p_payload->>'code', ''));
    v_enabled boolean := CASE
        WHEN p_payload ? 'enabled' AND jsonb_typeof(p_payload->'enabled') = 'boolean'
            THEN (p_payload->>'enabled')::boolean
        ELSE NULL
    END;
    v_selected text := NULLIF(btrim(coalesce(p_payload->>'selected_code', '')), '');
    v_ind record;
    v_cfg jsonb;
    v_mode text;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT * INTO v_ind
      FROM aureka_quality.spm_indicators
     WHERE code = v_code
     ORDER BY is_active DESC, profile_year DESC
     LIMIT 1;
    IF v_ind.id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Indikator SPM tidak ditemukan.');
    END IF;

    v_cfg := coalesce(v_ind.source_config, '{}'::jsonb);
    IF v_enabled IS NOT NULL THEN
        v_cfg := jsonb_set(v_cfg, '{enabled}', to_jsonb(v_enabled), true);
    END IF;
    IF v_code = 'SPM-064' AND v_selected IN ('5.4', '5.5') THEN
        v_cfg := jsonb_set(v_cfg, '{selected_code}', to_jsonb(v_selected), true);
        v_cfg := jsonb_set(v_cfg, '{quality_codes}', jsonb_build_array(v_selected), true);
    END IF;

    v_mode := CASE
        WHEN coalesce((v_cfg->>'enabled')::boolean, false) = false THEN 'standalone'
        WHEN v_code = 'SPM-022' THEN 'quality_denominator_linked'
        ELSE 'quality_linked'
    END;

    UPDATE aureka_quality.spm_indicators
       SET source_mode = v_mode,
           source_config = v_cfg,
           updated_at = now()
     WHERE id = v_ind.id;

    RETURN jsonb_build_object('status', 200, 'code', v_code, 'source_mode', v_mode, 'source_config', v_cfg);
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_ops_spm_list(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_ops_spm_save(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_ops_spm_import(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_ops_spm_sync_config(text, jsonb) FROM PUBLIC;

GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_spm_list(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_spm_save(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_spm_import(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_spm_sync_config(text, jsonb) TO aureka_worksheet_runtime;

COMMIT;
