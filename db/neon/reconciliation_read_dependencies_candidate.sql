-- Read-only reconciliation grouping, exact source provenance, no direct browser grants.
BEGIN;
CREATE FUNCTION aureka_quality.quality_reconciliation_normalize_label(p_value text)
 RETURNS text
 LANGUAGE sql
 IMMUTABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
  SELECT pg_catalog.btrim(
    pg_catalog.regexp_replace(
      pg_catalog.lower(
        pg_catalog.regexp_replace(
          COALESCE(p_value, ''),
          '\s*\(\s*code\s*[0-9]+\s*\)\s*$',
          '',
          'i'
        )
      ),
      '[^[:alnum:]]+',
      ' ',
      'g'
    )
  );
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.quality_reconciliation_normalize_label(text) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_quality_reconciliation_list(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_profile_year integer,p_room_id bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '45s'
AS $function$
DECLARE
  v_user_id uuid := p_native_actor;
  v_role text := p_native_role;
  v_rooms bigint[];
  v_response_groups jsonb := '[]'::jsonb;
  v_warning_groups jsonb := '[]'::jsonb;
  v_recent_audit jsonb := '[]'::jsonb;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk membuka Pusat Rekonsiliasi Data.' USING ERRCODE = '28000';
  END IF;
  IF COALESCE(v_role,'') NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Pusat Rekonsiliasi Data hanya dapat dikelola Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;
  IF p_profile_year IS NULL OR p_profile_year < 2000 OR p_profile_year > 2100 THEN
    RAISE EXCEPTION 'Tahun profil tidak valid.' USING ERRCODE = '22023';
  END IF;
  IF p_room_id IS NOT NULL AND NOT (p_room_id=ANY(p_native_rooms)) THEN
    RAISE EXCEPTION 'Akses rekonsiliasi ke unit yang dipilih tidak diberikan.' USING ERRCODE = '42501';
  END IF;

  SELECT COALESCE(pg_catalog.array_agg(r.id ORDER BY r.sort_order), '{}'::bigint[])
    INTO v_rooms
  FROM public.master_rooms r
  WHERE r.is_active = true
    AND (r.id=ANY(p_native_rooms))
    AND (p_room_id IS NULL OR r.id = p_room_id);

  IF pg_catalog.cardinality(v_rooms) = 0 THEN
    RAISE EXCEPTION 'Tidak ada unit yang dapat diakses untuk rekonsiliasi.' USING ERRCODE = '42501';
  END IF;

  WITH pending AS (
    SELECT
      qr.room_id,
      qr.profile_year,
      rr.indicator_id,
       COALESCE(NULLIF(pg_catalog.btrim(rr.raw_value->>'source_value'), ''), rr.response_label, '') AS source_label,
      NULLIF(pg_catalog.btrim(rr.raw_value->>'source_code'), '') AS source_code,
      COALESCE(NULLIF(rr.raw_value->>'mapping_status',''), 'unknown') AS mapping_status,
      rr.id AS response_id
    FROM aureka_quality.quality_record_responses rr
    JOIN aureka_quality.quality_records qr ON qr.id = rr.record_id
     WHERE qr.room_id = ANY(v_rooms)
      AND qr.profile_year = p_profile_year
      AND qr.status <> 'archived'
      AND rr.review_status = 'pending'
  ),
  grouped AS (
    SELECT
      room_id, profile_year, indicator_id, source_label, source_code, mapping_status,
      pg_catalog.count(*)::integer AS affected_count
    FROM pending
    GROUP BY room_id, profile_year, indicator_id, source_label, source_code, mapping_status
  ),
  with_suggestions AS (
    SELECT
      g.*,
      ip.code AS indicator_code,
      ip.title AS indicator_title,
      ip.options_json,
      r.name AS room_name,
      candidate.match_count,
      candidate.target_label,
      candidate.target_code,
      (
        candidate.match_count = 1
        AND candidate.target_code BETWEEN 1 AND 3
        AND (g.source_code IS NULL OR g.source_code = candidate.target_code::text)
        AND g.mapping_status NOT IN ('source_master_conflict','source_code_conflict','ambiguous_master','not_in_master')
      ) AS auto_fixable
    FROM grouped g
    JOIN aureka_quality.indicator_profiles ip ON ip.id = g.indicator_id
    JOIN public.master_rooms r ON r.id = g.room_id
    LEFT JOIN LATERAL (
      SELECT
        pg_catalog.count(*)::integer AS match_count,
        pg_catalog.min(opt.value->>'label') AS target_label,
        pg_catalog.min((opt.value->>'code')::smallint) AS target_code
      FROM pg_catalog.jsonb_array_elements(
        CASE WHEN pg_catalog.jsonb_typeof(ip.options_json) = 'array' THEN ip.options_json ELSE '[]'::jsonb END
      ) AS opt(value)
      WHERE aureka_quality.quality_reconciliation_normalize_label(g.source_label)
          = aureka_quality.quality_reconciliation_normalize_label(opt.value->>'label')
        AND (opt.value->>'code') ~ '^[1-3]$'
    ) candidate ON true
  )
  SELECT COALESCE(
    pg_catalog.jsonb_agg(
      pg_catalog.jsonb_build_object(
        'room_id', room_id,
        'room_name', room_name,
        'profile_year', profile_year,
        'indicator_id', indicator_id,
        'indicator_code', indicator_code,
        'indicator_title', indicator_title,
        'source_label', source_label,
        'source_code', source_code,
        'mapping_status', mapping_status,
        'affected_count', affected_count,
        'auto_fixable', COALESCE(auto_fixable, false),
        'suggested_target_label', CASE WHEN auto_fixable THEN target_label ELSE NULL END,
        'suggested_target_code', CASE WHEN auto_fixable THEN target_code ELSE NULL END,
        'options', CASE WHEN pg_catalog.jsonb_typeof(options_json) = 'array' THEN options_json ELSE '[]'::jsonb END
      )
      ORDER BY room_name, indicator_code, source_label
    ),
    '[]'::jsonb
  )
  INTO v_response_groups
  FROM with_suggestions;

  WITH warning_records AS MATERIALIZED (
    SELECT qr.id, qr.room_id, qr.profile_year, qr.core_data->'source_import'->'source_warnings' AS warnings
    FROM aureka_quality.quality_records qr
    WHERE qr.room_id = ANY(v_rooms)
      AND qr.profile_year = p_profile_year
      AND qr.status <> 'archived'
      AND pg_catalog.jsonb_typeof(qr.core_data->'source_import'->'source_warnings') = 'array'
      AND qr.core_data->'source_import'->'source_warnings' <> '[]'::jsonb
  ),
  warning_items AS (
    SELECT DISTINCT
      qr.id AS record_id,
      qr.room_id,
      qr.profile_year,
      pg_catalog.btrim(w.warning_text) AS warning_text,
      pg_catalog.md5(pg_catalog.btrim(w.warning_text)) AS warning_hash,
      wr.review_state
    FROM warning_records qr
    CROSS JOIN LATERAL pg_catalog.jsonb_array_elements_text(qr.warnings) AS w(warning_text)
    LEFT JOIN aureka_quality.quality_reconciliation_warning_reviews wr
      ON wr.record_id = qr.id
     AND wr.warning_hash = pg_catalog.md5(pg_catalog.btrim(w.warning_text))
    WHERE pg_catalog.btrim(w.warning_text) <> ''
      AND wr.review_state IS DISTINCT FROM 'resolved'
  ),
  grouped_warnings AS (
    SELECT
      wi.room_id,
      r.name AS room_name,
      wi.profile_year,
      wi.warning_hash,
      wi.warning_text,
      pg_catalog.count(DISTINCT wi.record_id)::integer AS affected_count,
      pg_catalog.count(DISTINCT wi.record_id) FILTER (WHERE wi.review_state IS NULL)::integer AS pending_count,
      pg_catalog.count(DISTINCT wi.record_id) FILTER (WHERE wi.review_state = 'needs_source_correction')::integer AS needs_source_correction_count,
      (
        wi.warning_text ~* '(cache formula|formula.*error|los.*berbeda|nilai.*los.*sumber)'
        AND wi.warning_text ~* '(dihitung ulang|nilai turunan|memakai tanggal)'
      ) AS safe_derived_value
    FROM warning_items wi
    JOIN public.master_rooms r ON r.id = wi.room_id
    GROUP BY wi.room_id, r.name, wi.profile_year, wi.warning_hash, wi.warning_text
  )
  SELECT COALESCE(
    pg_catalog.jsonb_agg(
      pg_catalog.jsonb_build_object(
        'room_id', room_id,
        'room_name', room_name,
        'profile_year', profile_year,
        'warning_hash', warning_hash,
        'warning_text', warning_text,
        'affected_count', affected_count,
        'pending_count', pending_count,
        'needs_source_correction_count', needs_source_correction_count,
        'safe_derived_value', safe_derived_value
      )
      ORDER BY room_name, warning_text
    ),
    '[]'::jsonb
  )
  INTO v_warning_groups
  FROM grouped_warnings;

  SELECT COALESCE(
    pg_catalog.jsonb_agg(
      pg_catalog.jsonb_build_object(
        'id', a.id,
        'room_id', a.room_id,
        'profile_year', a.profile_year,
        'action_type', a.action_type,
        'source_label', a.source_label,
        'source_code', a.source_code,
        'target_label', a.target_label,
        'target_code', a.target_code,
        'decision_note', a.decision_note,
        'affected_record', a.record_id,
        'created_at', a.created_at
      )
      ORDER BY a.created_at DESC
    ),
    '[]'::jsonb
  )
  INTO v_recent_audit
  FROM (
    SELECT *
    FROM aureka_quality.quality_reconciliation_audit
    WHERE room_id = ANY(v_rooms)
      AND profile_year = p_profile_year
    ORDER BY created_at DESC
    LIMIT 30
  ) a;

  RETURN pg_catalog.jsonb_build_object(
    'profile_year', p_profile_year,
    'room_scope', p_room_id,
    'response_groups', v_response_groups,
    'warning_groups', v_warning_groups,
    'recent_audit', v_recent_audit,
    'summary', pg_catalog.jsonb_build_object(
      'response_group_count', pg_catalog.jsonb_array_length(v_response_groups),
      'response_record_count', COALESCE((
        SELECT pg_catalog.sum((item->>'affected_count')::integer)
        FROM pg_catalog.jsonb_array_elements(v_response_groups) AS item
      ), 0),
      'auto_fixable_group_count', COALESCE((
        SELECT pg_catalog.count(*) FROM pg_catalog.jsonb_array_elements(v_response_groups) AS item
        WHERE (item->>'auto_fixable')::boolean = true
      ), 0),
      'auto_fixable_record_count', COALESCE((
        SELECT pg_catalog.sum((item->>'affected_count')::integer)
        FROM pg_catalog.jsonb_array_elements(v_response_groups) AS item
        WHERE (item->>'auto_fixable')::boolean = true
      ), 0),
      'warning_group_count', pg_catalog.jsonb_array_length(v_warning_groups),
      'warning_record_count', COALESCE((
        SELECT pg_catalog.sum((item->>'affected_count')::integer)
        FROM pg_catalog.jsonb_array_elements(v_warning_groups) AS item
      ), 0)
    )
  );
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_quality_reconciliation_list(uuid,text,bigint[],integer,bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_quality_reconciliation_list_v2(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_profile_year integer,p_room_id bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '45s'
AS $function$
DECLARE
  v_base jsonb;
  v_group jsonb;
  v_groups jsonb := '[]'::jsonb;
  v_room bigint;
  v_warning text;
  v_total integer;
  v_verified integer;
BEGIN
  v_base := aureka_private.native_read_quality_reconciliation_list(p_native_actor,p_native_role,p_native_rooms,p_profile_year,p_room_id);

  FOR v_group IN
    SELECT item
    FROM pg_catalog.jsonb_array_elements(
      CASE WHEN pg_catalog.jsonb_typeof(v_base->'warning_groups')='array'
        THEN v_base->'warning_groups' ELSE '[]'::jsonb END
    ) AS x(item)
  LOOP
    v_room := (v_group->>'room_id')::bigint;
    v_warning := v_group->>'warning_text';

    IF v_room = 14
       AND v_warning = 'Kolom gabungan BHP/Linen kosong; tidak ada asumsi pemetaan ke indikator 14.1 atau 14.10.' THEN
      SELECT
        pg_catalog.count(*)::integer,
        pg_catalog.count(*) FILTER (
          WHERE
            nullif(pg_catalog.btrim(qr.core_data->'indicator_values'->'14.1'->>'source_value'), '') IS NOT NULL
            AND nullif(pg_catalog.btrim(qr.core_data->'form_fields'->>'Kekosongan BHP/Linen'), '') IS NOT NULL
            AND nullif(pg_catalog.btrim(qr.core_data->'source_import'->'source_bhp_linen'->>'source_value'), '') IS NOT NULL
            AND nullif(pg_catalog.btrim(qr.core_data->'source_import'->>'source_excel_row'), '') ~ '^[0-9]+$'
            AND nullif(pg_catalog.btrim(qr.core_data->'source_import'->'source_indicator_columns'->>'14.1'), '') IS NOT NULL
        )::integer
      INTO v_total, v_verified
      FROM aureka_quality.quality_records qr
      WHERE qr.room_id = v_room
        AND qr.profile_year = p_profile_year
        AND qr.status <> 'archived'
        AND EXISTS (
          SELECT 1
          FROM pg_catalog.jsonb_array_elements_text(
            CASE
              WHEN pg_catalog.jsonb_typeof(qr.core_data->'source_import'->'source_warnings')='array'
              THEN qr.core_data->'source_import'->'source_warnings'
              ELSE '[]'::jsonb
            END
          ) AS warning_item(warning_text)
          WHERE pg_catalog.btrim(warning_item.warning_text) = v_warning
        );

      v_group := v_group || pg_catalog.jsonb_build_object(
        'safe_existing_data', v_total > 0 AND v_verified = v_total,
        'verified_count', v_verified,
        'verification_total', v_total
      );
    ELSE
      v_group := v_group || pg_catalog.jsonb_build_object('safe_existing_data', false);
    END IF;

    v_groups := v_groups || pg_catalog.jsonb_build_array(v_group);
  END LOOP;

  RETURN pg_catalog.jsonb_set(v_base, '{warning_groups}', v_groups, true);
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_quality_reconciliation_list_v2(uuid,text,bigint[],integer,bigint) FROM PUBLIC;
COMMIT;
