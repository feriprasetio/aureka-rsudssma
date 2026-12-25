-- Read-only Patient Register & Care Pattern analytics RPCs derived directly from
-- aureka_quality.quality_records (+ LEFT JOIN aureka_quality.realcost_episodes).
-- Uses aureka_worksheet_runtime (WORKSHEET_HYPERDRIVE / WORKSHEET_DATABASE_URL).
-- Safety: additive CREATE OR REPLACE FUNCTION only; no DROP TABLE / DROP COLUMN.

CREATE OR REPLACE FUNCTION aureka_worksheets.patient_register_summary(
    p_hash text,
    p_year integer,
    p_room_id bigint DEFAULT NULL,
    p_month integer DEFAULT NULL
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
    v_month integer;
    v_overview jsonb;
    v_icd10 jsonb;
    v_los jsonb;
    v_readmission jsonb;
    v_visite jsonb;
    v_discharge jsonb;
    v_realcost jsonb;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF p_year IS NULL OR p_year NOT IN (2026, 2027) THEN
        RETURN '{"status":400}'::jsonb;
    END IF;
    IF p_room_id IS NOT NULL AND p_room_id NOT BETWEEN 1 AND 38 THEN
        RETURN '{"status":400}'::jsonb;
    END IF;
    IF p_month IS NOT NULL AND p_month NOT BETWEEN 1 AND 12 THEN
        RETURN '{"status":400}'::jsonb;
    END IF;

    SELECT i.uid, i.scope_room, r.code
      INTO actor, primary_room, v_role
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active;

    IF actor IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;

    IF NOT EXISTS (
        SELECT 1
          FROM aureka_governance.role_permissions g
         WHERE g.role_code = v_role
           AND g.permission = 'quality.read.aggregate'
           AND g.granted
    ) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    manage := v_role IN ('ADMIN', 'PMKP', 'SUPER_ADMIN');
    IF NOT manage AND p_room_id IS NOT NULL AND NOT (
        p_room_id = primary_room
        OR EXISTS (
            SELECT 1
              FROM aureka_system.user_room_assignments a
             WHERE a.user_id = actor
               AND a.room_id = p_room_id
               AND a.is_active
        )
    ) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    v_month := p_month;

    WITH scoped AS (
        SELECT
            q.id,
            q.room_id,
            coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
            coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date) AS ep_date,
            q.period_start,
            q.period_end,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'No. Rekam Medis'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'No. RM'), ''),
                NULLIF(btrim(q.core_data->>'mrn'), ''),
                NULLIF(btrim(q.subject_json->>'mrn'), ''),
                NULLIF(btrim(q.subject_key), '')
            ) AS rm_raw,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'No. Rekam Medis'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'No. RM'), ''),
                NULLIF(btrim(q.core_data->>'mrn'), ''),
                NULLIF(btrim(q.subject_json->>'mrn'), '')
            ) AS rm_explicit,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''),
                NULLIF(btrim(q.core_data->>'patient_name'), ''),
                NULLIF(btrim(q.subject_json->>'patient_name'), '')
            ) AS patient_name,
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
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'Length of Stay', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->'form_fields'->>'Length of Stay'))::numeric BETWEEN 0 AND 365
                    THEN (btrim(q.core_data->'form_fields'->>'Length of Stay'))::numeric
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'Lenght of Stay', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->'form_fields'->>'Lenght of Stay'))::numeric BETWEEN 0 AND 365
                    THEN (btrim(q.core_data->'form_fields'->>'Lenght of Stay'))::numeric
                WHEN rc.los IS NOT NULL AND rc.los BETWEEN 0 AND 365
                    THEN rc.los
                WHEN q.period_start IS NOT NULL AND q.period_end IS NOT NULL
                     AND (q.period_end - q.period_start) BETWEEN 0 AND 365
                    THEN (q.period_end - q.period_start)::numeric
                ELSE NULL
            END AS los_days,
            coalesce(
                NULLIF(btrim(rc.discharge_status), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Status Pulang'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Cara Pulang'), ''),
                NULLIF(btrim(q.core_data->>'discharge_status'), '')
            ) AS discharge_status,
            CASE
                WHEN btrim(coalesce(q.core_data->>'discharge_minutes', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->>'discharge_minutes'))::numeric BETWEEN 0 AND 1440
                    THEN (btrim(q.core_data->>'discharge_minutes'))::numeric
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'Waktu Pulang', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->'form_fields'->>'Waktu Pulang'))::numeric BETWEEN 0 AND 1440
                    THEN (btrim(q.core_data->'form_fields'->>'Waktu Pulang'))::numeric
                ELSE NULL
            END AS discharge_minutes,
            (
                NULLIF(btrim(coalesce(
                    q.core_data->'form_fields'->>'Dokter',
                    q.core_data->'form_fields'->>'DPJP',
                    q.core_data->>'dpjp',
                    q.subject_json->>'dpjp',
                    q.core_data->'form_fields'->>'Jam Visite',
                    q.core_data->'form_fields'->>'Waktu Visite',
                    q.core_data->'form_fields'->>'Visite Dokter'
                )), '') IS NOT NULL
            ) AS has_visite,
            rc.has_realcost,
            rc.inacbg_code,
            rc.inacbg_description,
            rc.tarif_rs,
            rc.tariff_inacbg,
            rc.total_tarif
          FROM aureka_quality.quality_records q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
          LEFT JOIN LATERAL (
              SELECT
                  true AS has_realcost,
                  r.los,
                  NULLIF(btrim(r.inacbg_code), '') AS inacbg_code,
                  NULLIF(btrim(r.inacbg_description), '') AS inacbg_description,
                  r.tarif_rs,
                  r.tariff_inacbg,
                  r.total_tarif,
                  r.discharge_status
                FROM aureka_quality.realcost_episodes r
               WHERE q.subject_key IS NOT NULL
                 AND r.episode_key_hash = q.subject_key
               ORDER BY r.created_at DESC
               LIMIT 1
          ) rc ON true
         WHERE q.profile_year = p_year
           AND q.archived_at IS NULL
           AND (
               q.status IN ('ready', 'validated', 'imported', 'submitted')
               OR (q.status = 'draft' AND q.entered_by = actor)
           )
           AND (p_room_id IS NULL OR q.room_id = p_room_id)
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
    norm AS (
        SELECT
            s.*,
            NULLIF(regexp_replace(upper(regexp_replace(coalesce(s.rm_raw, ''), '\.0+$', '')), '[^A-Z0-9]+', '', 'g'), '') AS rm_norm,
            NULLIF(regexp_replace(upper(regexp_replace(coalesce(s.rm_explicit, ''), '\.0+$', '')), '[^A-Z0-9]+', '', 'g'), '') AS rm_explicit_norm,
            coalesce(
                NULLIF(regexp_replace(upper(regexp_replace(coalesce(s.rm_raw, ''), '\.0+$', '')), '[^A-Z0-9]+', '', 'g'), ''),
                'NAME:' || upper(coalesce(s.patient_name, 'ANON')) || ':R' || s.room_id::text
            ) AS patient_key
          FROM scoped s
    ),
    monthly_counts AS (
        SELECT
            gs.m AS month,
            coalesce(c.episodes, 0)::bigint AS episodes,
            coalesce(c.unique_patients, 0)::bigint AS unique_patients
          FROM generate_series(1, 12) AS gs(m)
          LEFT JOIN (
              SELECT
                  EXTRACT(MONTH FROM ep_date)::integer AS m,
                  count(*)::bigint AS episodes,
                  count(DISTINCT patient_key)::bigint AS unique_patients
                FROM norm
               WHERE ep_date IS NOT NULL
               GROUP BY 1
          ) c ON c.m = gs.m
         ORDER BY gs.m
    ),
    unit_counts AS (
        SELECT
            room_id,
            room_name,
            count(*)::bigint AS episodes,
            count(DISTINCT patient_key)::bigint AS unique_patients
          FROM norm
         GROUP BY room_id, room_name
         ORDER BY episodes DESC, room_id ASC
    ),
    icd_grouped AS (
        SELECT
            coalesce(icd10, '') AS code,
            coalesce(max(diagnosis), coalesce(icd10, 'Tanpa Diagnosa')) AS diagnosis,
            count(*)::bigint AS cnt,
            count(los_days)::bigint AS los_cnt,
            round(avg(los_days), 2) AS los_avg
          FROM norm
         WHERE icd10 IS NOT NULL OR diagnosis IS NOT NULL
         GROUP BY coalesce(icd10, ''), CASE WHEN icd10 IS NULL THEN upper(coalesce(diagnosis, '')) ELSE '' END
         ORDER BY cnt DESC, code ASC
         LIMIT 25
    ),
    los_stats AS (
        SELECT
            count(los_days)::bigint AS cnt,
            round(avg(los_days), 2) AS mean_val,
            round((percentile_cont(0.5) WITHIN GROUP (ORDER BY los_days))::numeric, 2) AS median_val,
            round((percentile_cont(0.25) WITHIN GROUP (ORDER BY los_days))::numeric, 2) AS p25_val,
            round((percentile_cont(0.75) WITHIN GROUP (ORDER BY los_days))::numeric, 2) AS p75_val,
            count(*) FILTER (WHERE los_days = 0)::bigint AS b0,
            count(*) FILTER (WHERE los_days > 0 AND los_days <= 3)::bigint AS b1_3,
            count(*) FILTER (WHERE los_days > 3 AND los_days <= 7)::bigint AS b4_7,
            count(*) FILTER (WHERE los_days > 7)::bigint AS b8p
          FROM norm
         WHERE los_days IS NOT NULL
    ),
    readm_seq AS (
        SELECT
            rm_norm,
            ep_date,
            coalesce(period_end, ep_date) AS ep_end,
            lag(ep_date) OVER (PARTITION BY rm_norm ORDER BY ep_date, id) AS prev_date,
            lag(coalesce(period_end, ep_date)) OVER (PARTITION BY rm_norm ORDER BY ep_date, id) AS prev_end
          FROM norm
         WHERE rm_norm IS NOT NULL
           AND (rm_explicit_norm IS NOT NULL OR rm_raw !~* '^excel-')
           AND ep_date IS NOT NULL
    ),
    readm_stats AS (
        SELECT
            count(*)::bigint AS eligible_episodes,
            count(*) FILTER (
                WHERE prev_end IS NOT NULL
                  AND (ep_date - prev_end) BETWEEN 1 AND 30
            )::bigint AS repeat_30d,
            count(*) FILTER (
                WHERE prev_end IS NOT NULL
                  AND ep_date <= prev_end
            )::bigint AS same_day_or_overlap
          FROM readm_seq
    ),
    visite_units AS (
        SELECT
            room_id,
            room_name,
            count(*)::bigint AS obs_cnt
          FROM norm
         WHERE has_visite
         GROUP BY room_id, room_name
         ORDER BY obs_cnt DESC, room_id ASC
    ),
    discharge_dist AS (
        SELECT
            discharge_status AS status_label,
            count(*)::bigint AS cnt
          FROM norm
         WHERE discharge_status IS NOT NULL
         GROUP BY discharge_status
         ORDER BY cnt DESC, status_label ASC
    ),
    discharge_time AS (
        SELECT
            count(discharge_minutes)::bigint AS cnt,
            round(avg(discharge_minutes), 2) AS mean_min,
            round((percentile_cont(0.5) WITHIN GROUP (ORDER BY discharge_minutes))::numeric, 2) AS median_min
          FROM norm
         WHERE discharge_minutes IS NOT NULL
    ),
    rc_units AS (
        SELECT
            room_id,
            room_name,
            count(*)::bigint AS episodes,
            coalesce(sum(tarif_rs), 0)::numeric(20,2) AS sum_rs,
            coalesce(sum(tariff_inacbg), 0)::numeric(20,2) AS sum_ina,
            coalesce(sum(tariff_inacbg - tarif_rs), 0)::numeric(20,2) AS sum_diff
          FROM norm
         WHERE has_realcost IS TRUE
         GROUP BY room_id, room_name
         ORDER BY episodes DESC, room_id ASC
    ),
    rc_codes AS (
        SELECT
            coalesce(inacbg_code, 'UNKNOWN') AS code,
            coalesce(max(inacbg_description), '') AS description,
            count(*)::bigint AS episodes,
            coalesce(sum(tarif_rs), 0)::numeric(20,2) AS sum_rs,
            coalesce(sum(tariff_inacbg), 0)::numeric(20,2) AS sum_ina,
            coalesce(sum(tariff_inacbg - tarif_rs), 0)::numeric(20,2) AS sum_diff
          FROM norm
         WHERE has_realcost IS TRUE
         GROUP BY coalesce(inacbg_code, 'UNKNOWN')
         ORDER BY episodes DESC, code ASC
         LIMIT 20
    )
    SELECT
        jsonb_build_object(
            'total_episodes', (SELECT count(*)::bigint FROM norm),
            'unique_patients', (SELECT count(DISTINCT patient_key)::bigint FROM norm),
            'units_with_data', (SELECT count(DISTINCT room_id)::bigint FROM norm),
            'valid_mrn', (SELECT count(*)::bigint FROM norm WHERE rm_norm IS NOT NULL AND (rm_explicit_norm IS NOT NULL OR rm_raw !~* '^excel-')),
            'diagnosis_available', (SELECT count(*)::bigint FROM norm WHERE diagnosis IS NOT NULL),
            'icd10_coded', (SELECT count(*)::bigint FROM norm WHERE icd10 IS NOT NULL),
            'los_count', (SELECT cnt FROM los_stats),
            'los_mean', (SELECT mean_val FROM los_stats),
            'los_median', (SELECT median_val FROM los_stats),
            'monthly', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'month', m.month,
                    'episodes', m.episodes,
                    'unique_patients', m.unique_patients
                ) ORDER BY m.month)
                  FROM monthly_counts m
            ), '[]'::jsonb),
            'by_unit', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'room_id', u.room_id,
                    'room_name', u.room_name,
                    'episodes', u.episodes,
                    'unique_patients', u.unique_patients
                ))
                  FROM unit_counts u
            ), '[]'::jsonb)
        ),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'code', g.code,
                'diagnosis', g.diagnosis,
                'count', CASE WHEN g.cnt < 5 THEN NULL ELSE g.cnt END,
                'los_mean', CASE WHEN g.los_cnt >= 5 THEN g.los_avg ELSE NULL END,
                'suppressed', (g.cnt < 5)
            ))
              FROM icd_grouped g
        ), '[]'::jsonb),
        (
            SELECT jsonb_build_object(
                'count', l.cnt,
                'mean', l.mean_val,
                'median', l.median_val,
                'p25', l.p25_val,
                'p75', l.p75_val,
                'bands', jsonb_build_array(
                    jsonb_build_object('label', '0 hari', 'count', l.b0),
                    jsonb_build_object('label', '1–3 hari', 'count', l.b1_3),
                    jsonb_build_object('label', '4–7 hari', 'count', l.b4_7),
                    jsonb_build_object('label', '8+ hari', 'count', l.b8p)
                )
            )
              FROM los_stats l
        ),
        (
            SELECT jsonb_build_object(
                'eligible_episodes', r.eligible_episodes,
                'repeat_30d', r.repeat_30d,
                'rate_pct', CASE
                    WHEN r.eligible_episodes > 0
                    THEN round((r.repeat_30d::numeric * 100.0) / r.eligible_episodes::numeric, 2)
                    ELSE NULL
                END,
                'same_day_or_overlap', r.same_day_or_overlap
            )
              FROM readm_stats r
        ),
        jsonb_build_object(
            'total_observations', (SELECT count(*)::bigint FROM norm WHERE has_visite),
            'dpjp_count', (SELECT count(DISTINCT dpjp)::bigint FROM norm WHERE dpjp IS NOT NULL),
            'by_unit', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'room_id', v.room_id,
                    'room_name', v.room_name,
                    'observations', CASE WHEN v.obs_cnt < 5 THEN NULL ELSE v.obs_cnt END,
                    'suppressed', (v.obs_cnt < 5)
                ))
                  FROM visite_units v
            ), '[]'::jsonb)
        ),
        jsonb_build_object(
            'total_observations', (SELECT count(*)::bigint FROM norm WHERE discharge_status IS NOT NULL),
            'time_observations', (SELECT cnt FROM discharge_time),
            'mean_minutes', (SELECT CASE WHEN cnt >= 5 THEN mean_min ELSE NULL END FROM discharge_time),
            'median_minutes', (SELECT CASE WHEN cnt >= 5 THEN median_min ELSE NULL END FROM discharge_time),
            'distribution', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'status', d.status_label,
                    'count', CASE WHEN d.cnt < 5 THEN NULL ELSE d.cnt END,
                    'suppressed', (d.cnt < 5)
                ))
                  FROM discharge_dist d
            ), '[]'::jsonb)
        ),
        jsonb_build_object(
            'matched_episodes', (SELECT count(*)::bigint FROM norm WHERE has_realcost IS TRUE),
            'total_tarif_rs', coalesce((SELECT sum(tarif_rs)::numeric(20,2) FROM norm WHERE has_realcost IS TRUE), 0),
            'total_tariff_inacbg', coalesce((SELECT sum(tariff_inacbg)::numeric(20,2) FROM norm WHERE has_realcost IS TRUE), 0),
            'total_selisih', coalesce((SELECT sum(tariff_inacbg - tarif_rs)::numeric(20,2) FROM norm WHERE has_realcost IS TRUE), 0),
            'by_unit', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'room_id', u.room_id,
                    'room_name', u.room_name,
                    'episodes', u.episodes,
                    'total_tarif_rs', u.sum_rs,
                    'total_tariff_inacbg', u.sum_ina,
                    'total_selisih', u.sum_diff
                ))
                  FROM rc_units u
            ), '[]'::jsonb),
            'top_inacbg', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'code', c.code,
                    'description', c.description,
                    'episodes', CASE WHEN c.episodes < 5 THEN NULL ELSE c.episodes END,
                    'total_tarif_rs', CASE WHEN c.episodes < 5 THEN NULL ELSE c.sum_rs END,
                    'total_tariff_inacbg', CASE WHEN c.episodes < 5 THEN NULL ELSE c.sum_ina END,
                    'total_selisih', CASE WHEN c.episodes < 5 THEN NULL ELSE c.sum_diff END,
                    'suppressed', (c.episodes < 5)
                ))
                  FROM rc_codes c
            ), '[]'::jsonb)
        )
      INTO v_overview, v_icd10, v_los, v_readmission, v_visite, v_discharge, v_realcost;

    RETURN jsonb_build_object(
        'status', 200,
        'profile_year', p_year,
        'room_id', p_room_id,
        'month', v_month,
        'overview', v_overview,
        'icd10', v_icd10,
        'los', v_los,
        'readmission', v_readmission,
        'visite', v_visite,
        'discharge', v_discharge,
        'realcost', v_realcost
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.patient_register_summary(text, integer, bigint, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.patient_register_summary(text, integer, bigint, integer) TO aureka_worksheet_runtime;

CREATE OR REPLACE FUNCTION aureka_worksheets.patient_register_directory(
    p_hash text,
    p_year integer,
    p_room_id bigint DEFAULT NULL,
    p_month integer DEFAULT NULL,
    p_search text DEFAULT '',
    p_limit integer DEFAULT 50,
    p_offset integer DEFAULT 0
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
    v_month integer;
    v_search text;
    v_limit integer;
    v_offset integer;
    v_total bigint;
    v_rows jsonb;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF p_year IS NULL OR p_year NOT IN (2026, 2027) THEN
        RETURN '{"status":400}'::jsonb;
    END IF;
    IF p_room_id IS NOT NULL AND p_room_id NOT BETWEEN 1 AND 38 THEN
        RETURN '{"status":400}'::jsonb;
    END IF;
    IF p_month IS NOT NULL AND p_month NOT BETWEEN 1 AND 12 THEN
        RETURN '{"status":400}'::jsonb;
    END IF;

    SELECT i.uid, i.scope_room, r.code
      INTO actor, primary_room, v_role
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_system.user_profiles p ON p.user_id = i.uid
      JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active;

    IF actor IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;

    IF NOT EXISTS (
        SELECT 1
          FROM aureka_governance.role_permissions g
         WHERE g.role_code = v_role
           AND g.permission = 'quality.read.aggregate'
           AND g.granted
    ) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    manage := v_role IN ('ADMIN', 'PMKP', 'SUPER_ADMIN');
    IF NOT manage AND p_room_id IS NOT NULL AND NOT (
        p_room_id = primary_room
        OR EXISTS (
            SELECT 1
              FROM aureka_system.user_room_assignments a
             WHERE a.user_id = actor
               AND a.room_id = p_room_id
               AND a.is_active
        )
    ) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;

    v_month := p_month;
    v_search := btrim(coalesce(p_search, ''));
    v_limit := LEAST(GREATEST(coalesce(p_limit, 50), 1), 200);
    v_offset := GREATEST(coalesce(p_offset, 0), 0);

    WITH scoped AS (
        SELECT
            q.id,
            q.room_id,
            coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
            coalesce(q.record_date, q.period_start, q.period_end, q.created_at::date) AS ep_date,
            q.period_end,
            q.updated_at,
            CASE
                WHEN q.core_data ? 'source_import' THEN 'imported'
                ELSE q.status
            END AS ep_status,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'No. Rekam Medis'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'No. RM'), ''),
                NULLIF(btrim(q.core_data->>'mrn'), ''),
                NULLIF(btrim(q.subject_json->>'mrn'), ''),
                NULLIF(btrim(q.subject_key), '')
            ) AS rm_raw,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''),
                NULLIF(btrim(q.core_data->>'patient_name'), ''),
                NULLIF(btrim(q.subject_json->>'patient_name'), '')
            ) AS patient_name,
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
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'Length of Stay', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->'form_fields'->>'Length of Stay'))::numeric BETWEEN 0 AND 365
                    THEN (btrim(q.core_data->'form_fields'->>'Length of Stay'))::numeric
                WHEN btrim(coalesce(q.core_data->'form_fields'->>'Lenght of Stay', '')) ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (btrim(q.core_data->'form_fields'->>'Lenght of Stay'))::numeric BETWEEN 0 AND 365
                    THEN (btrim(q.core_data->'form_fields'->>'Lenght of Stay'))::numeric
                WHEN rc.los IS NOT NULL AND rc.los BETWEEN 0 AND 365
                    THEN rc.los
                WHEN q.period_start IS NOT NULL AND q.period_end IS NOT NULL
                     AND (q.period_end - q.period_start) BETWEEN 0 AND 365
                    THEN (q.period_end - q.period_start)::numeric
                ELSE NULL
            END AS los_days,
            coalesce(
                NULLIF(btrim(rc.discharge_status), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Status Pulang'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Cara Pulang'), ''),
                NULLIF(btrim(q.core_data->>'discharge_status'), '')
            ) AS discharge_status,
            rc.inacbg_code,
            rc.tarif_rs,
            rc.tariff_inacbg
          FROM aureka_quality.quality_records q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
          LEFT JOIN LATERAL (
              SELECT
                  r.los,
                  NULLIF(btrim(r.inacbg_code), '') AS inacbg_code,
                  r.tarif_rs,
                  r.tariff_inacbg,
                  r.discharge_status
                FROM aureka_quality.realcost_episodes r
               WHERE q.subject_key IS NOT NULL
                 AND r.episode_key_hash = q.subject_key
               ORDER BY r.created_at DESC
               LIMIT 1
          ) rc ON true
         WHERE q.profile_year = p_year
           AND q.archived_at IS NULL
           AND (
               q.status IN ('ready', 'validated', 'imported', 'submitted')
               OR (q.status = 'draft' AND q.entered_by = actor)
           )
           AND (p_room_id IS NULL OR q.room_id = p_room_id)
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
    norm AS (
        SELECT
            s.*,
            NULLIF(regexp_replace(upper(regexp_replace(coalesce(s.rm_raw, ''), '\.0+$', '')), '[^A-Z0-9]+', '', 'g'), '') AS rm_norm,
            coalesce(
                NULLIF(regexp_replace(upper(regexp_replace(coalesce(s.rm_raw, ''), '\.0+$', '')), '[^A-Z0-9]+', '', 'g'), ''),
                'NAME:' || upper(coalesce(s.patient_name, 'ANON')) || ':R' || s.room_id::text
            ) AS patient_key
          FROM scoped s
    ),
    ordered AS (
        SELECT
            n.*,
            row_number() OVER (PARTITION BY n.patient_key ORDER BY n.ep_date DESC NULLS LAST, n.updated_at DESC, n.id) AS rn_desc,
            lag(coalesce(n.period_end, n.ep_date)) OVER (PARTITION BY n.patient_key ORDER BY n.ep_date ASC NULLS LAST, n.id) AS prev_end
          FROM norm n
    ),
    grouped AS (
        SELECT
            o.patient_key,
            max(CASE WHEN o.rm_raw IS NOT NULL AND o.rm_raw !~* '^excel-' THEN regexp_replace(o.rm_raw, '\.0+$', '') END) AS mrn,
            coalesce(
                max(o.patient_name) FILTER (WHERE o.rn_desc = 1),
                max(o.patient_name)
            ) AS patient_name,
            count(*)::bigint AS episode_count,
            count(DISTINCT o.room_id)::bigint AS unit_count,
            array_agg(DISTINCT o.room_name ORDER BY o.room_name) AS units,
            min(o.ep_date) AS first_date,
            max(o.ep_date) AS last_date,
            coalesce(
                max(o.diagnosis) FILTER (WHERE o.rn_desc = 1),
                max(o.diagnosis)
            ) AS latest_diagnosis,
            coalesce(
                max(o.icd10) FILTER (WHERE o.rn_desc = 1),
                max(o.icd10)
            ) AS latest_icd10,
            coalesce(
                max(o.dpjp) FILTER (WHERE o.rn_desc = 1),
                max(o.dpjp)
            ) AS latest_dpjp,
            round(avg(o.los_days), 2) AS avg_los,
            bool_or(
                o.prev_end IS NOT NULL
                AND o.ep_date IS NOT NULL
                AND (o.ep_date - o.prev_end) BETWEEN 1 AND 30
            ) AS has_readmission_30d,
            coalesce(
                jsonb_agg(
                    jsonb_build_object(
                        'id', o.id,
                        'record_date', o.ep_date,
                        'room_id', o.room_id,
                        'room_name', o.room_name,
                        'diagnosis', o.diagnosis,
                        'icd10', o.icd10,
                        'dpjp', o.dpjp,
                        'los_days', o.los_days,
                        'discharge_status', o.discharge_status,
                        'inacbg_code', o.inacbg_code,
                        'tarif_rs', o.tarif_rs,
                        'tariff_inacbg', o.tariff_inacbg,
                        'status', o.ep_status
                    )
                    ORDER BY o.ep_date DESC NULLS LAST, o.updated_at DESC, o.id
                ) FILTER (WHERE o.rn_desc <= 10),
                '[]'::jsonb
            ) AS recent_episodes
          FROM ordered o
         GROUP BY o.patient_key
    ),
    filtered AS (
        SELECT g.*
          FROM grouped g
         WHERE v_search = ''
            OR coalesce(g.mrn, '') ILIKE '%' || v_search || '%'
            OR coalesce(g.patient_key, '') ILIKE '%' || v_search || '%'
            OR coalesce(g.patient_name, '') ILIKE '%' || v_search || '%'
            OR coalesce(g.latest_diagnosis, '') ILIKE '%' || v_search || '%'
            OR coalesce(g.latest_icd10, '') ILIKE '%' || v_search || '%'
            OR coalesce(g.latest_dpjp, '') ILIKE '%' || v_search || '%'
            OR array_to_string(g.units, ' ') ILIKE '%' || v_search || '%'
    ),
    paged AS (
        SELECT *
          FROM filtered
         ORDER BY last_date DESC NULLS LAST, episode_count DESC, patient_key ASC
         LIMIT v_limit
        OFFSET v_offset
    )
    SELECT
        (SELECT count(*)::bigint FROM filtered),
        coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'patient_key', p.patient_key,
                'mrn', p.mrn,
                'patient_name', p.patient_name,
                'episode_count', p.episode_count,
                'unit_count', p.unit_count,
                'units', to_jsonb(p.units),
                'first_date', p.first_date,
                'last_date', p.last_date,
                'latest_diagnosis', p.latest_diagnosis,
                'latest_icd10', p.latest_icd10,
                'latest_dpjp', p.latest_dpjp,
                'avg_los', p.avg_los,
                'has_readmission_30d', coalesce(p.has_readmission_30d, false),
                'recent_episodes', p.recent_episodes
            ))
              FROM paged p
        ), '[]'::jsonb)
      INTO v_total, v_rows;

    RETURN jsonb_build_object(
        'status', 200,
        'profile_year', p_year,
        'room_id', p_room_id,
        'month', v_month,
        'total', v_total,
        'limit', v_limit,
        'offset', v_offset,
        'rows', v_rows
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.patient_register_directory(text, integer, bigint, integer, text, integer, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.patient_register_directory(text, integer, bigint, integer, text, integer, integer) TO aureka_worksheet_runtime;
