-- Scoped, paginated logbook records reader with full-dataset aggregates for all 38 units (2026 & 2027).
-- Uses aureka_worksheet_runtime (WORKSHEET_HYPERDRIVE / WORKSHEET_DATABASE_URL).
DROP FUNCTION IF EXISTS aureka_worksheets.list_logbook_records(text, bigint, integer, text, integer, integer);

CREATE OR REPLACE FUNCTION aureka_worksheets.list_logbook_records(
    p_hash text,
    p_room_id bigint,
    p_year integer,
    p_search text DEFAULT '',
    p_limit integer DEFAULT 100,
    p_offset integer DEFAULT 0,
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
    v_limit integer;
    v_offset integer;
    v_search text;
    v_month integer;
    v_total bigint;
    v_rows jsonb;
    v_aggregates jsonb;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF p_room_id IS NULL OR p_room_id NOT BETWEEN 1 AND 38
       OR p_year IS NULL OR p_year NOT IN (2026, 2027) THEN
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
    IF NOT (
        manage
        OR p_room_id = primary_room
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

    v_limit := LEAST(GREATEST(coalesce(p_limit, 100), 1), 200);
    v_offset := GREATEST(coalesce(p_offset, 0), 0);
    v_search := btrim(coalesce(p_search, ''));
    v_month := p_month;

    -- Total matching rows (with optional month & search filter).
    SELECT count(*)
      INTO v_total
      FROM aureka_quality.quality_records q
     WHERE q.room_id = p_room_id
       AND q.profile_year = p_year
       AND q.archived_at IS NULL
       AND (
           q.status IN ('ready', 'validated', 'imported', 'submitted')
           OR (q.status = 'draft' AND q.entered_by = actor)
       )
       AND (v_month IS NULL OR EXTRACT(MONTH FROM q.record_date)::integer = v_month)
       AND (
           v_search = ''
           OR coalesce(q.subject_key, '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->>'patient_name', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Nama Pasien', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'No. Rekam Medis', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'No. RM', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Diagnosa Tegak', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Diagnosa', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Diagnosa IGD', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Dokter', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Klinik', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Alur layanan', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Gangguan IT', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Nama Mahasiswa', '') ILIKE '%' || v_search || '%'
           OR coalesce(q.core_data->'form_fields'->>'Insiden yang Terjadi', '') ILIKE '%' || v_search || '%'
       );

    -- Full-dataset aggregates across all active rows for room_id + profile_year (+ optional month).
    WITH active_rows AS (
        SELECT coalesce(q.core_data->'indicator_values', '{}'::jsonb) AS iv
          FROM aureka_quality.quality_records q
         WHERE q.room_id = p_room_id
           AND q.profile_year = p_year
           AND q.archived_at IS NULL
           AND (
               q.status IN ('ready', 'validated', 'imported', 'submitted')
               OR (q.status = 'draft' AND q.entered_by = actor)
           )
           AND (v_month IS NULL OR EXTRACT(MONTH FROM q.record_date)::integer = v_month)
    ),
    parsed AS (
        SELECT
            kv.key AS ind_code,
            CASE
                WHEN jsonb_typeof(kv.value) = 'object'
                     AND kv.value ? 'numerator'
                     AND kv.value ? 'denominator'
                     AND (kv.value->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (kv.value->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$'
                THEN round((kv.value->>'numerator')::numeric)::bigint
                WHEN jsonb_typeof(kv.value) = 'object' AND (kv.value->>'code') = '1' THEN 1
                WHEN jsonb_typeof(kv.value) = 'string'
                     AND (kv.value #>> '{}' = '1' OR kv.value #>> '{}' ILIKE '%(Code 1)%') THEN 1
                ELSE 0
            END AS add_c1,
            CASE
                WHEN jsonb_typeof(kv.value) = 'object' AND (kv.value->>'code') = '2' THEN 1
                WHEN jsonb_typeof(kv.value) = 'string'
                     AND (kv.value #>> '{}' = '2' OR kv.value #>> '{}' ILIKE '%(Code 2)%') THEN 1
                ELSE 0
            END AS add_c2,
            CASE
                WHEN jsonb_typeof(kv.value) = 'object'
                     AND kv.value ? 'numerator'
                     AND kv.value ? 'denominator'
                     AND (kv.value->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (kv.value->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$'
                THEN round((kv.value->>'numerator')::numeric)::bigint
                WHEN jsonb_typeof(kv.value) = 'object' AND (kv.value->>'code') = '3' THEN 1
                WHEN jsonb_typeof(kv.value) = 'string'
                     AND (kv.value #>> '{}' = '3' OR kv.value #>> '{}' ILIKE '%(Code 3)%') THEN 1
                ELSE 0
            END AS add_c3,
            CASE
                WHEN jsonb_typeof(kv.value) = 'object'
                     AND kv.value ? 'numerator'
                     AND kv.value ? 'denominator'
                     AND (kv.value->>'numerator') ~ '^[0-9]+(\.[0-9]+)?$'
                     AND (kv.value->>'denominator') ~ '^[0-9]+(\.[0-9]+)?$'
                THEN round((kv.value->>'denominator')::numeric)::bigint
                WHEN jsonb_typeof(kv.value) = 'object' AND (kv.value->>'code') IN ('1', '2', '3') THEN 1
                WHEN jsonb_typeof(kv.value) = 'string'
                     AND (
                         kv.value #>> '{}' IN ('1', '2', '3')
                         OR kv.value #>> '{}' ILIKE '%(Code 1)%'
                         OR kv.value #>> '{}' ILIKE '%(Code 2)%'
                         OR kv.value #>> '{}' ILIKE '%(Code 3)%'
                     ) THEN 1
                ELSE 0
            END AS add_den
          FROM active_rows r
          CROSS JOIN LATERAL jsonb_each(r.iv) AS kv(key, value)
         WHERE jsonb_typeof(r.iv) = 'object'
    ),
    grouped AS (
        SELECT
            ind_code,
            sum(add_c1)::bigint AS c1,
            sum(add_c2)::bigint AS c2,
            sum(add_c3)::bigint AS c3,
            sum(add_den)::bigint AS den
          FROM parsed
         GROUP BY ind_code
    )
    SELECT coalesce(
        jsonb_object_agg(
            ind_code,
            jsonb_build_object('c1', c1, 'c2', c2, 'c3', c3, 'den', den)
        ),
        '{}'::jsonb
    )
      INTO v_aggregates
      FROM grouped;

    -- Paginated rows.
    SELECT coalesce(jsonb_agg(row_obj), '[]'::jsonb)
      INTO v_rows
      FROM (
          SELECT jsonb_build_object(
              'id', q.id,
              'record_date', q.record_date,
              'status', CASE
                  WHEN q.core_data ? 'source_import' THEN 'imported'
                  ELSE q.status
              END,
              'fields', coalesce(q.core_data->'form_fields', '{}'::jsonb),
              'answers', coalesce(q.core_data->'indicator_values', '{}'::jsonb),
              'revision', coalesce(
                  CASE
                      WHEN (q.core_data->>'revision') ~ '^[0-9]+$' THEN (q.core_data->>'revision')::integer
                      ELSE 0
                  END,
                  0
              )
          ) AS row_obj
            FROM aureka_quality.quality_records q
           WHERE q.room_id = p_room_id
             AND q.profile_year = p_year
             AND q.archived_at IS NULL
             AND (
                 q.status IN ('ready', 'validated', 'imported', 'submitted')
                 OR (q.status = 'draft' AND q.entered_by = actor)
             )
             AND (v_month IS NULL OR EXTRACT(MONTH FROM q.record_date)::integer = v_month)
             AND (
                 v_search = ''
                 OR coalesce(q.subject_key, '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->>'patient_name', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Nama Pasien', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'No. Rekam Medis', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'No. RM', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Diagnosa Tegak', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Diagnosa', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Diagnosa IGD', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Dokter', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Klinik', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Alur layanan', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Gangguan IT', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Nama Mahasiswa', '') ILIKE '%' || v_search || '%'
                 OR coalesce(q.core_data->'form_fields'->>'Insiden yang Terjadi', '') ILIKE '%' || v_search || '%'
             )
           ORDER BY q.record_date DESC NULLS LAST, q.updated_at DESC, q.id
           LIMIT v_limit
          OFFSET v_offset
      ) sub;

    RETURN jsonb_build_object(
        'status', 200,
        'room_id', p_room_id,
        'profile_year', p_year,
        'month', v_month,
        'total', v_total,
        'limit', v_limit,
        'offset', v_offset,
        'aggregates', v_aggregates,
        'rows', v_rows
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.list_logbook_records(text, bigint, integer, text, integer, integer, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.list_logbook_records(text, bigint, integer, text, integer, integer, integer) TO aureka_worksheet_runtime;
