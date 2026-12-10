-- Transitional read-only preparation candidates, derived from live source catalog.
-- No source data; no Supabase auth/RPC dependency; do not grant PUBLIC access.
-- Rust owns session checks, locking and all writes. STABLE functions cannot write.
BEGIN;
-- Apply part 1 before this file for shared helper.
CREATE FUNCTION aureka_quality.native_prepare_laboratorium_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO 'pg_catalog'
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_native_rows jsonb := '[]'::jsonb;
  v_user_id uuid := p_actor;
  v_role text := (SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=p_actor AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL);
  v_row jsonb;
  v_response jsonb;
  v_payload jsonb;
  v_responses jsonb;
  v_attributions jsonb;
  v_core jsonb;
  v_form jsonb;
  v_source jsonb;
  v_source_values jsonb;
  v_indicator_values jsonb;
  v_core_value jsonb;
  v_raw_value jsonb;
  v_options jsonb;
  v_auto_responses jsonb;
  v_auto_choice jsonb;
  v_auto_count bigint;
  v_auto_value jsonb;
  v_key text;
  v_source_row integer;
  v_record_id uuid;
  v_received integer;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_imported_ids jsonb := '[]'::jsonb;
  v_indicator_id uuid;
  v_seen_ids uuid[];
  v_seen_codes text[];
  v_code text;
  v_source_text text;
  v_response_label text;
  v_response_code text;
  v_match_status text;
  v_answer text;
  v_request_at timestamp without time zone;
  v_completed_at timestamp without time zone;
  v_record_date date;
  v_expected_codes text[] := ARRAY['9.1', '9.2', '9.3', '9.4', '9.5'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor logbook Instalasi Laboratorium.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Laboratorium hanya diizinkan bagi role ADMIN atau PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=9 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Instalasi Laboratorium tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor Laboratorium harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 500 THEN
    RAISE EXCEPTION 'Jumlah baris per batch harus antara 1 dan 500.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(*) FILTER (WHERE nullif(x.item->'payload'->>'subject_key', '') IS NULL)
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) > 0 OR (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Laboratorium berisi kunci baris Excel yang kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(*)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 9
       AND ip.profile_year = 2026
       AND ip.is_active
       AND ip.status = 'published'
       AND ip.code = ANY (v_expected_codes)
  ) <> 5 OR (
    SELECT count(DISTINCT ip.code)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 9
       AND ip.profile_year = 2026
       AND ip.is_active
       AND ip.status = 'published'
       AND ip.code = ANY (v_expected_codes)
  ) <> 5 THEN
    RAISE EXCEPTION 'Master indikator Laboratorium 9.1–9.5 harus aktif dan published.' USING ERRCODE = '23503';
  END IF;

  -- Validate every event and all five indicator responses before the first insert.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_attributions := coalesce(v_row->'attributions', '[]'::jsonb);

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_attributions), '') <> 'array'
       OR jsonb_array_length(v_attributions) <> 0 THEN
      RAISE EXCEPTION 'Payload event atau atribusi Laboratorium tidak valid.' USING ERRCODE = '22023';
    END IF;
    IF coalesce(jsonb_typeof(v_responses), '') <> 'array' THEN
      RAISE EXCEPTION 'Respons indikator Laboratorium harus berbentuk array.' USING ERRCODE = '22023';
    END IF;
    IF jsonb_array_length(v_responses) <> 5 THEN
      RAISE EXCEPTION 'Setiap event Laboratorium harus memuat tepat lima respons indikator.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '9'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'event'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true' THEN
      RAISE EXCEPTION 'Batch Laboratorium hanya menerima event profil 2026 berstatus Ready for Review.' USING ERRCODE = '22023';
    END IF;

    v_key := v_payload->>'subject_key';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_indicator_values := v_core->'indicator_values';

    IF v_key IS NULL
       OR v_key !~ '^excel-pmkp-laboratorium-2026:row:[0-9]+$'
       OR coalesce(jsonb_typeof(v_core), '') <> 'object'
       OR coalesce(jsonb_typeof(v_form), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_indicator_values), '') <> 'object'
       OR coalesce(v_source->>'source_sheet', '') <> 'Logbook'
       OR coalesce(v_source->>'source_excel_row', '') !~ '^[0-9]+$'
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL
       OR coalesce(jsonb_typeof(v_source->'source_warnings'), '') <> 'array'
       OR coalesce(v_source->>'idempotency_basis', '') <> 'physical_excel_row_number'
       OR v_source IS DISTINCT FROM v_core->'source_import'
       OR v_source IS DISTINCT FROM v_payload->'subject_json'->'source_import' THEN
      RAISE EXCEPTION 'Identitas sumber workbook/Logbook Laboratorium tidak valid.' USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_source_row := (v_source->>'source_excel_row')::integer;
    EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN
      RAISE EXCEPTION 'Nomor baris fisik Excel pada sumber Laboratorium tidak valid.' USING ERRCODE = '22023';
    END;

    IF v_source_row < 3
       OR v_source_row > 5003
       OR v_key <> 'excel-pmkp-laboratorium-2026:row:' || v_source_row THEN
      RAISE EXCEPTION 'Nomor baris fisik Excel tidak konsisten dengan kunci impor Laboratorium.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_core->>'unit_name', '') <> 'Instalasi Laboratorium'
       OR coalesce(v_core->>'room_id', '') <> '9'
       OR coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '') THEN
      RAISE EXCEPTION 'Identitas pasien/unit tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_form->>'Waktu Permintaan', '') !~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$'
       OR coalesce(v_payload->>'record_date', '') <> left(v_form->>'Waktu Permintaan', 10)
       OR coalesce(v_core->>'admission_at', '') <> (v_form->>'Waktu Permintaan') THEN
      RAISE EXCEPTION 'Waktu Permintaan atau record_date tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_request_at := (v_form->>'Waktu Permintaan')::timestamp without time zone;
      v_record_date := (v_payload->>'record_date')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Waktu Permintaan tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF to_char(v_request_at, 'YYYY-MM-DD"T"HH24:MI:SS') <> v_form->>'Waktu Permintaan'
       OR v_record_date::text <> left(v_form->>'Waktu Permintaan', 10)
       OR extract(year FROM v_record_date) <> 2026 THEN
      RAISE EXCEPTION 'Waktu Permintaan harus valid dan berada pada profil tahun 2026 (baris Excel %).', v_source_row USING ERRCODE = '22007';
    END IF;

    IF nullif(v_form->>'Waktu Selesai', '') IS NOT NULL
       AND v_form->>'Waktu Selesai' ~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$' THEN
      BEGIN
        v_completed_at := (v_form->>'Waktu Selesai')::timestamp without time zone;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        v_completed_at := NULL;
      END;
    ELSE
      v_completed_at := NULL;
    END IF;

    IF coalesce(v_source_values ? '9.1', false) IS NOT TRUE
       OR coalesce(v_source_values ? '9.2', false) IS NOT TRUE
       OR coalesce(v_source_values ? '9.3', false) IS NOT TRUE
       OR coalesce(v_source_values ? '9.4', false) IS NOT TRUE
       OR coalesce(v_source_values ? '9.5', false) IS NOT TRUE THEN
      RAISE EXCEPTION 'Provenance harus memuat nilai sumber untuk seluruh indikator 9.1–9.5 pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id', '') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID indikator tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;
      v_options := NULL;

      SELECT ip.code, ip.options_json
        INTO v_code, v_options
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 9
         AND ip.profile_year = 2026
         AND ip.is_active
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_indicator_id = ANY(v_seen_ids)
         OR v_code = ANY(v_seen_codes)
         OR coalesce(jsonb_typeof(v_options), '') <> 'array' THEN
        RAISE EXCEPTION 'ID/kode indikator Laboratorium tidak valid atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
      END IF;

      v_seen_ids := array_append(v_seen_ids, v_indicator_id);
      v_seen_codes := array_append(v_seen_codes, v_code);
      v_source_text := coalesce(v_source_values->>v_code, '');
      v_response_label := nullif(v_response->>'response_label', '');
      v_response_code := nullif(v_response->>'response_code', '');
      v_raw_value := v_response->'raw_value';
      v_core_value := v_indicator_values->v_code;
      v_match_status := coalesce(v_raw_value->>'match_status', '');
      v_answer := coalesce(v_raw_value->>'answer', '');

      IF coalesce(jsonb_typeof(v_raw_value), '') <> 'object'
         OR coalesce(jsonb_typeof(v_core_value), '') <> 'object'
         OR coalesce(v_raw_value->>'source_value', '') <> v_source_text
         OR coalesce(v_core_value->>'source_value', '') <> v_source_text
         OR coalesce(v_raw_value->>'answer', '') <> coalesce(v_core_value->>'answer', '')
         OR v_raw_value->>'code' IS DISTINCT FROM v_response_code
         OR v_core_value->>'code' IS DISTINCT FROM v_response_code
         OR coalesce(v_core_value->>'match_status', '') <> v_match_status
         OR coalesce(v_response->>'review_status', '') <> 'pending' THEN
        RAISE EXCEPTION 'Provenance atau respons indikator % tidak konsisten pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      IF v_source_text = '' THEN
        IF v_response_label IS NOT NULL
           OR v_response_code IS NOT NULL
           OR nullif(v_response->>'other_text', '') IS NOT NULL
           OR v_answer <> ''
           OR v_match_status <> 'missing' THEN
          RAISE EXCEPTION 'Respons kosong indikator % harus tetap kosong dan ditandai missing (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      ELSIF v_response_code IS NOT NULL THEN
        IF v_response_code !~ '^[1-3]$'
           OR v_response_label IS NULL
           OR v_match_status <> 'matched'
           OR v_answer <> v_response_label
           OR nullif(v_response->>'other_text', '') IS NOT NULL
           OR lower(regexp_replace(btrim(regexp_replace(v_source_text, '[[:space:]]*[(]code[[:space:]]*[0-9]+[)]$', '', 'i')), '[[:space:]]+', ' ', 'g'))
              <> lower(regexp_replace(btrim(v_response_label), '[[:space:]]+', ' ', 'g'))
           OR NOT EXISTS (
             SELECT 1
               FROM jsonb_array_elements(v_options) opt
              WHERE opt->>'label' = v_response_label
                AND opt->>'code' = v_response_code
           ) THEN
          RAISE EXCEPTION 'Pilihan respons indikator % tidak cocok dengan opsi master aktif pada baris Excel %.', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      ELSIF v_response_label IS NOT NULL THEN
        IF v_match_status <> 'needs_review'
           OR coalesce(v_response->>'other_text', '') <> v_source_text
           OR v_answer <> v_response_label
           OR lower(regexp_replace(btrim(v_source_text), '[[:space:]]+', ' ', 'g'))
              <> lower(regexp_replace(btrim(v_response_label), '[[:space:]]+', ' ', 'g'))
           OR NOT EXISTS (
             SELECT 1
               FROM jsonb_array_elements(v_options) opt
              WHERE opt->>'label' = v_response_label
                AND opt->'code' = 'null'::jsonb
                AND coalesce((opt->>'review_required')::boolean, false)
           ) THEN
          RAISE EXCEPTION 'Pilihan indikator % yang memerlukan review tidak cocok dengan master pada baris Excel %.', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      ELSE
        IF v_match_status <> 'unmatched'
           OR coalesce(v_response->>'other_text', '') <> v_source_text
           OR v_answer <> '' THEN
          RAISE EXCEPTION 'Nilai sumber indikator % yang tidak dikenal harus dipertahankan sebagai unmatched (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> 5
       OR NOT ('9.1' = ANY(v_seen_codes))
       OR NOT ('9.2' = ANY(v_seen_codes))
       OR NOT ('9.3' = ANY(v_seen_codes))
       OR NOT ('9.4' = ANY(v_seen_codes))
       OR NOT ('9.5' = ANY(v_seen_codes)) THEN
      RAISE EXCEPTION 'Setiap event Laboratorium harus memuat tepat satu respons untuk indikator 9.1–9.5.' USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Save only after the complete batch passes all checks. The existing RPC applies room access and audit rules.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 9
         AND qr.profile_year = 2026
         AND qr.subject_key = v_key
    ) THEN
      v_skipped := v_skipped + 1;
      CONTINUE;
    END IF;

    BEGIN
      
      WITH response_slots AS (
        SELECT item.response,
               item.source_order,
               profile.code,
               (
                 profile.code IS NOT NULL
                 AND item.response->>'review_status' = 'pending'
                 AND CASE WHEN jsonb_typeof(item.response->'raw_value') = 'object' THEN
                   (item.response->'raw_value') ?& ARRAY['answer','code','match_status','source_value']
                   AND (item.response->'raw_value') - ARRAY[
                     'answer','code','match_status','source_value','source_match_method'
                   ] = '{}'::jsonb
                 ELSE false END
                 AND item.response #>> '{raw_value,match_status}' = 'missing'
                 AND coalesce(item.response #>> '{raw_value,source_match_method}', 'unmapped') = 'unmapped'
                 AND nullif(btrim(item.response->>'response_label'), '') IS NULL
                 AND item.response->>'response_code' IS NULL
                 AND nullif(btrim(item.response->>'other_text'), '') IS NULL
                 AND item.response #>> '{raw_value,answer}' = ''
                 AND item.response #> '{raw_value,code}' = 'null'::jsonb
                 AND item.response #>> '{raw_value,source_value}' = ''
                 AND v_payload #>> ARRAY['core_data','source_import','source_indicator_values',profile.code] = ''
                 AND v_payload #> ARRAY['core_data','indicator_values',profile.code] = item.response->'raw_value'
               ) IS TRUE AS omit
          FROM jsonb_array_elements(v_row->'responses') WITH ORDINALITY AS item(response, source_order)
          LEFT JOIN aureka_quality.indicator_profiles AS profile
            ON profile.id = (item.response->>'indicator_id')::uuid
           AND profile.room_id = (v_payload->>'room_id')::bigint
           AND profile.profile_year = (v_payload->>'profile_year')::integer
      ), filtered AS (
        SELECT jsonb_agg(response ORDER BY source_order) FILTER (WHERE NOT omit) AS responses,
               array_agg(code) FILTER (WHERE omit) AS omitted_codes
          FROM response_slots
      )
      SELECT jsonb_set(v_row, '{responses}', coalesce(responses, '[]'::jsonb)),
             CASE WHEN omitted_codes IS NULL THEN v_payload ELSE
               jsonb_set(v_payload, '{core_data,indicator_values}',
                 (v_payload #> '{core_data,indicator_values}') - omitted_codes)
             END
        INTO v_row, v_payload
        FROM filtered;

      -- Exact, server-verified master responses need no additional mapping review.
      v_auto_responses := '[]'::jsonb;
      FOR v_response IN SELECT value FROM jsonb_array_elements(v_row->'responses')
      LOOP
        IF v_response->>'review_status'='pending' THEN
          IF v_response #>> '{raw_value,match_status}'='matched' THEN
            SELECT ip.code,ip.options_json INTO v_code,v_options
              FROM aureka_quality.indicator_profiles ip
             WHERE ip.id=(v_response->>'indicator_id')::uuid
               AND ip.room_id=(v_payload->>'room_id')::bigint
               AND ip.profile_year=(v_payload->>'profile_year')::integer
               AND ip.is_active AND ip.status='published';
            IF FOUND THEN
              SELECT count(*),jsonb_agg(opt)->0 INTO v_auto_count,v_auto_choice
                FROM jsonb_array_elements(v_options) opt
               WHERE opt->>'label'=v_response->>'response_label';
              IF v_auto_count=1 AND v_auto_choice->>'code'=v_response->>'response_code' AND coalesce(v_auto_choice->>'review_required','false')='false' THEN
                IF v_response->>'response_code' IN ('1','2','3') AND jsonb_typeof(v_auto_choice->'numerator')='boolean' AND jsonb_typeof(v_auto_choice->'denominator')='boolean' THEN
                  IF v_response->'raw_value'=v_payload #> ARRAY['core_data','indicator_values',v_code] AND v_response #>> '{raw_value,source_value}'=v_payload #>> ARRAY['core_data','source_import','source_indicator_values',v_code] THEN
                    v_auto_value:=(v_response->'raw_value')||jsonb_build_object('review_status','not_required','review_required',false,'master_review_required',false,'mapping_status','mapped_existing_master','numerator',v_auto_choice->'numerator','denominator',v_auto_choice->'denominator','eligible',coalesce((v_auto_choice->>'eligible')::boolean,true) AND (v_auto_choice->>'denominator')::boolean,'resolution_action','verified_master_at_import');
                    v_response:=v_response||jsonb_build_object('review_status','not_required','raw_value',v_auto_value);
                    v_payload:=jsonb_set(v_payload,ARRAY['core_data','indicator_values',v_code],v_auto_value,false);
                  END IF;
                END IF;
              END IF;
            END IF;
          END IF;
        END IF;
        v_auto_responses:=v_auto_responses||jsonb_build_array(v_response);
      END LOOP;
      v_row:=jsonb_set(v_row,'{responses}',v_auto_responses,false);

      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions',coalesce(v_row->'attributions', '[]'::jsonb)));
      v_record_id := NULL;
      v_imported := v_imported + 1;
      v_imported_ids := v_imported_ids || jsonb_build_array(
        jsonb_build_object('subject_key', v_key, 'record_id', v_record_id)
      );
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (
        SELECT 1
          FROM aureka_quality.quality_records qr
         WHERE qr.room_id = 9
           AND qr.profile_year = 2026
           AND qr.subject_key = v_key
      ) THEN
        v_skipped := v_skipped + 1;
      ELSE
        RAISE;
      END IF;
    END;
  END LOOP;

  RETURN jsonb_build_object('received_count',v_received,'prepared',v_native_rows,'skipped_existing_count',v_skipped);
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_laboratorium_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_nicu_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO 'pg_catalog'
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_native_rows jsonb := '[]'::jsonb;
  v_user_id uuid := p_actor;
  v_role text := (SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=p_actor AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL);
  v_row jsonb;
  v_payload jsonb;
  v_core jsonb;
  v_form jsonb;
  v_calc jsonb;
  v_source jsonb;
  v_source_values jsonb;
  v_unmapped jsonb;
  v_values jsonb;
  v_responses jsonb;
  v_response jsonb;
  v_indicator_id uuid;
  v_code text;
  v_seen_codes text[];
  v_seen_ids uuid[];
  v_source_row integer;
  v_admission_date date;
  v_discharge_date date;
  v_effective_date date;
  v_los integer;
  v_subject_key text;
  v_response_code smallint;
  v_option_count integer;
  v_record_id uuid;
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['18.1','18.2','18.3','18.4','18.5','18.6'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook NICU.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook NICU hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=18 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke Neonatal Intensive Care Unit & Pediatrics High Dependency Unit tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor NICU harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor NICU harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
    FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch NICU berisi kunci baris Excel yang kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 18
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY (v_expected_codes)
      AND jsonb_typeof(ip.options_json) = 'array'
      AND jsonb_array_length(ip.options_json) > 0
  ) <> 6 THEN
    RAISE EXCEPTION 'Lima master indikator NICU 18.1, 18.3, 18.4, 18.5, dan 18.6 harus aktif serta memiliki pilihan sumber.' USING ERRCODE = '23503';
  END IF;

  -- Validate the complete batch before creating any episode.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_calc := v_core->'calculated_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_unmapped := v_source->'unmapped_source_indicator';
    v_values := v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_core), '') <> 'object'
       OR coalesce(jsonb_typeof(v_form), '') <> 'object'
       OR coalesce(jsonb_typeof(v_calc), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_unmapped), '') <> 'object'
       OR coalesce(jsonb_typeof(v_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_responses), '') <> 'array'
       OR jsonb_array_length(v_responses) > 6
       OR coalesce(jsonb_typeof(v_row->'attributions'), '') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload NICU tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '18'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true'
       OR coalesce(v_core->>'room_id', '') <> '18'
       OR coalesce(v_core->>'unit_name', '') <> 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit'
       OR coalesce(v_core->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_core->>'status', '') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status', '') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet', '') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL THEN
      RAISE EXCEPTION 'Payload hanya menerima episode NICU 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row', '') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no', '') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber NICU tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5010 THEN
      RAISE EXCEPTION 'Nomor baris Excel NICU harus berada pada rentang 3–5010.' USING ERRCODE = '22023';
    END IF;

    v_subject_key := 'excel-pmkp-nicu-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key', '') <> v_subject_key
       OR coalesce(v_source->>'idempotency_basis', '') <> 'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi NICU harus menggunakan nomor baris Excel fisik.' USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := (v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk NICU tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> coalesce(v_form->>'Tanggal Masuk', '')
       OR extract(year FROM v_admission_date)::integer NOT IN (2025, 2026)
       OR coalesce(v_core->>'admission_at', '') <> v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk harus konsisten dan berada pada tahun sumber 2025–2026 pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_discharge_date := NULL;
    IF nullif(v_form->>'Tanggal Keluar', '') IS NOT NULL THEN
      BEGIN
        v_discharge_date := (v_form->>'Tanggal Keluar')::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        RAISE EXCEPTION 'Tanggal Keluar NICU tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
      END;
      IF v_discharge_date::text <> v_form->>'Tanggal Keluar'
         OR extract(year FROM v_discharge_date)::integer <> 2026
         OR v_discharge_date < v_admission_date THEN
        RAISE EXCEPTION 'Tanggal Keluar NICU harus valid, tidak lebih awal dari tanggal masuk, dan berada pada 2026 (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;
    ELSE
      IF v_form->'Tanggal Keluar' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'Tanggal Keluar kosong harus disimpan sebagai null pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    END IF;

    IF (v_discharge_date IS NULL AND v_core->>'discharge_at' IS NOT NULL)
       OR (v_discharge_date IS NOT NULL AND coalesce(v_core->>'discharge_at', '') <> v_discharge_date::text) THEN
      RAISE EXCEPTION 'Tanggal Keluar pada core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_effective_date := coalesce(v_discharge_date, v_admission_date);
    IF extract(year FROM v_effective_date)::integer <> 2026
       OR coalesce(v_payload->>'record_date', '') <> v_effective_date::text THEN
      RAISE EXCEPTION 'Tanggal pencatatan harus tahun 2026 dan mengikuti tanggal keluar bila tersedia (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    v_los := CASE WHEN v_discharge_date IS NULL THEN NULL ELSE v_discharge_date - v_admission_date END;
    IF v_los IS NULL THEN
      IF v_form->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb
         OR v_calc->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'LOS harus null bila Tanggal Keluar belum tersedia pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    ELSE
      IF coalesce(v_form->>'Lenght of Stay', '') !~ '^[0-9]+$'
         OR coalesce(v_calc->>'Lenght of Stay', '') <> v_los::text
         OR coalesce(v_form->>'Lenght of Stay', '') <> v_los::text THEN
        RAISE EXCEPTION 'LOS harus sama dengan selisih tanggal masuk dan keluar pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'), '') IS NULL
       OR nullif(btrim(v_form->>'No. Rekam Medis'), '') IS NULL
       OR nullif(btrim(v_form->>'Perawat Penerima'), '') IS NULL
       OR nullif(btrim(v_form->>'DPJP'), '') IS NULL
       OR coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '') THEN
      RAISE EXCEPTION 'Identitas pasien, perawat, dan DPJP wajib lengkap/konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_unmapped->>'source_header', '') <> 'Kekosongan BHP/Linen'
       OR coalesce(v_unmapped->>'mapping_status', '') <> 'mapped_as_combined_stockout'
       OR coalesce(v_unmapped->>'source_value', '') <> coalesce(v_form->>'Kekosongan BHP/Linen', '')
       OR coalesce(jsonb_typeof(v_unmapped->'target_profiles'), '') <> 'array'
       OR jsonb_array_length(v_unmapped->'target_profiles') <> 1
       OR coalesce(v_unmapped->>'source_value','') <> coalesce(v_source_values->>'18.2','') THEN
      RAISE EXCEPTION 'Sumber gabungan BHP/Linen/penunjang harus sesuai respons 18.2.' USING ERRCODE = '22023';
    END IF;

    IF (
      SELECT count(*) FROM jsonb_object_keys(v_source_values)
    ) <> jsonb_array_length(v_responses)
       OR (
      SELECT count(*) FROM jsonb_object_keys(v_values)
    ) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Jumlah sumber indikator, nilai inti, dan respons tidak sama pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id', '') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator NICU tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;

      SELECT ip.code
        INTO v_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 18
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_code = ANY(v_seen_codes)
         OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator NICU yang tidak aktif, salah unit/tahun, atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
      END IF;

      v_seen_ids := array_append(v_seen_ids, v_indicator_id);
      v_seen_codes := array_append(v_seen_codes, v_code);

      IF nullif(v_response->>'response_label', '') IS NULL
         OR coalesce(v_source_values->>v_code, '') = ''
         OR coalesce(v_response->'raw_value'->>'source_value', '') <> coalesce(v_source_values->>v_code, '')
         OR coalesce(v_response->'raw_value'->>'answer', '') <> coalesce(v_response->>'response_label', '')
         OR coalesce(v_values->v_code->>'source_value', '') <> coalesce(v_source_values->>v_code, '')
         OR coalesce(v_values->v_code->>'answer', '') <> coalesce(v_response->>'response_label', '')
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code THEN
        RAISE EXCEPTION 'Nilai sumber/inti/respons indikator % tidak konsisten pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      PERFORM aureka_quality.native_prepare_assert_workbook_response(v_indicator_id,v_response);
    END LOOP;

    IF cardinality(v_seen_codes) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Kode indikator NICU berulang pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Write only after every row in this batch has passed all validations.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 18
         AND qr.profile_year = 2026
         AND qr.measurement_grain = 'patient_episode'
         AND qr.subject_key = v_subject_key
         AND qr.status <> 'archived'
    ) THEN
      v_skipped := v_skipped + 1;
      CONTINUE;
    END IF;

    BEGIN
      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions','[]'::jsonb));
      v_record_id := NULL;
      
      v_imported := v_imported + 1;
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (
        SELECT 1
          FROM aureka_quality.quality_records qr
         WHERE qr.room_id = 18
           AND qr.profile_year = 2026
           AND qr.measurement_grain = 'patient_episode'
           AND qr.subject_key = v_subject_key
           AND qr.status <> 'archived'
      ) THEN
        v_skipped := v_skipped + 1;
      ELSE
        RAISE;
      END IF;
    END;
  END LOOP;

  RETURN jsonb_build_object('received_count',v_received,'prepared',v_native_rows,'skipped_existing_count',v_skipped);
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_nicu_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_nifas_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO 'pg_catalog'
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_native_rows jsonb := '[]'::jsonb;
  v_user_id uuid := p_actor;
  v_role text := (SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=p_actor AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL);
  v_row jsonb;
  v_payload jsonb;
  v_core jsonb;
  v_form jsonb;
  v_calc jsonb;
  v_source jsonb;
  v_source_values jsonb;
  v_source_cells jsonb;
  v_unmapped jsonb;
  v_values jsonb;
  v_responses jsonb;
  v_response jsonb;
  v_indicator_id uuid;
  v_code text;
  v_header text;
  v_seen_codes text[];
  v_seen_ids uuid[];
  v_source_row integer;
  v_admission_date date;
  v_discharge_date date;
  v_effective_date date;
  v_los integer;
  v_subject_key text;
  v_response_code smallint;
  v_source_code smallint;
  v_option_count integer;
  v_match_count integer;
  v_record_id uuid;
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['19.1','19.2','19.3','19.4','19.5','19.6','19.7','19.8','19.9','19.10'];
  v_expected_headers text[] := ARRAY[
    'Antibiotik Profilaksis',
    'IMD',
    'Anestesi Regional',
    'Hemostasis',
    'Indikasi SC POGI',
    'Transfer IGD',
    'Visite Spesialis',
    'Validitas Asesmen Kebidanan',
    'LOS Post SC <3'
  ];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Nifas.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Nifas hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=19 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Nifas Obstetrics & Gynecology tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor Nifas harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor Nifas harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Nifas berisi kunci baris Excel kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 19
       AND ip.profile_year = 2026
       AND ip.is_active = true
       AND ip.status = 'published'
       AND ip.code = ANY (v_expected_codes)
       AND jsonb_typeof(ip.options_json) = 'array'
       AND jsonb_array_length(ip.options_json) > 0
  ) <> 10 THEN
    RAISE EXCEPTION 'Sembilan master indikator Nifas 19.1–19.5 dan 19.7–19.10 harus aktif serta memiliki pilihan sumber.' USING ERRCODE = '23503';
  END IF;

  -- Validate every row in the batch before writing the first episode.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_calc := v_core->'calculated_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_source_cells := v_source->'source_indicator_cells';
    v_unmapped := v_source->'unmapped_source_indicator';
    v_values := v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_core), '') <> 'object'
       OR coalesce(jsonb_typeof(v_form), '') <> 'object'
       OR coalesce(jsonb_typeof(v_calc), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_cells), '') <> 'object'
       OR coalesce(jsonb_typeof(v_unmapped), '') <> 'object'
       OR coalesce(jsonb_typeof(v_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_responses), '') <> 'array'
       OR jsonb_array_length(v_responses) > 10
       OR coalesce(jsonb_typeof(v_row->'attributions'), '') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload Nifas tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '19'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true'
       OR coalesce(v_core->>'room_id', '') <> '19'
       OR coalesce(v_core->>'unit_name', '') <> 'Nifas Obstetrics & Gynecology'
       OR coalesce(v_core->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_core->>'status', '') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status', '') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet', '') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL THEN
      RAISE EXCEPTION 'Payload hanya menerima episode Nifas 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row', '') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no', '') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber Nifas tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5010 THEN
      RAISE EXCEPTION 'Nomor baris Excel Nifas harus berada pada rentang 3–5010.' USING ERRCODE = '22023';
    END IF;

    v_subject_key := 'excel-pmkp-nifas-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key', '') <> v_subject_key
       OR coalesce(v_source->>'idempotency_basis', '') <> 'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi Nifas harus menggunakan nomor baris Excel fisik.' USING ERRCODE = '22023';
    END IF;

    IF nullif(v_form->>'Tanggal Masuk', '') IS NULL
       OR nullif(v_form->>'Nama Pasien', '') IS NULL
       OR nullif(v_form->>'No. Rekam Medis', '') IS NULL
       OR nullif(v_form->>'Diagnosa Tegak', '') IS NULL
       OR nullif(v_form->>'Status Pulang', '') IS NULL
       OR nullif(v_form->>'DPJP', '') IS NULL THEN
      RAISE EXCEPTION 'Identitas episode, Tanggal Masuk, diagnosis, Status Pulang, dan DPJP wajib diisi pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := (v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk Nifas tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> coalesce(v_form->>'Tanggal Masuk', '')
       OR extract(year FROM v_admission_date)::integer NOT IN (2025, 2026)
       OR coalesce(v_core->>'admission_at', '') <> v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk harus konsisten dan berada pada tahun sumber 2025–2026 pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_discharge_date := NULL;
    IF nullif(v_form->>'Tanggal Keluar', '') IS NOT NULL THEN
      BEGIN
        v_discharge_date := (v_form->>'Tanggal Keluar')::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        RAISE EXCEPTION 'Tanggal Keluar Nifas tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
      END;
      IF v_discharge_date::text <> v_form->>'Tanggal Keluar'
         OR extract(year FROM v_discharge_date)::integer <> 2026
         OR v_discharge_date < v_admission_date THEN
        RAISE EXCEPTION 'Tanggal Keluar harus valid, tidak lebih awal dari Tanggal Masuk, dan berada pada 2026 (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;
    ELSE
      IF v_form->'Tanggal Keluar' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'Tanggal Keluar kosong harus disimpan sebagai null pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    END IF;

    IF (v_discharge_date IS NULL AND v_core->>'discharge_at' IS NOT NULL)
       OR (v_discharge_date IS NOT NULL AND coalesce(v_core->>'discharge_at', '') <> v_discharge_date::text) THEN
      RAISE EXCEPTION 'Tanggal Keluar pada core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_effective_date := coalesce(v_discharge_date, v_admission_date);
    IF extract(year FROM v_effective_date)::integer <> 2026
       OR coalesce(v_payload->>'record_date', '') <> v_effective_date::text THEN
      RAISE EXCEPTION 'Tanggal pencatatan harus tahun 2026 dan memakai Tanggal Keluar bila tersedia (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    v_los := CASE WHEN v_discharge_date IS NULL THEN NULL ELSE v_discharge_date - v_admission_date END;
    IF v_los IS NULL THEN
      IF v_form->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb
         OR v_calc->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'LOS harus null bila Tanggal Keluar belum tersedia pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    ELSE
      IF coalesce(v_form->>'Lenght of Stay', '') !~ '^[0-9]+$'
         OR coalesce(v_calc->>'Lenght of Stay', '') <> v_los::text
         OR coalesce(v_form->>'Lenght of Stay', '') <> v_los::text THEN
        RAISE EXCEPTION 'LOS harus sama dengan selisih Tanggal Masuk dan Tanggal Keluar pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    END IF;

    IF coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '') THEN
      RAISE EXCEPTION 'Identitas pasien pada core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF (
      SELECT count(*) FROM jsonb_object_keys(v_source_cells)
    ) <> 10 THEN
      RAISE EXCEPTION 'Sembilan nilai sumber indikator Nifas harus dipertahankan pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    FOREACH v_code IN ARRAY v_expected_codes
    LOOP
      SELECT header
        INTO v_header
        FROM (VALUES
          ('19.1','Antibiotik Profilaksis'),
          ('19.2','IMD'),
          ('19.3','Anestesi Regional'),
          ('19.4','Hemostasis'),
          ('19.5','Indikasi SC POGI'),('19.6','Kekosongan BHP/Linen'),
          ('19.7','Transfer IGD'),
          ('19.8','Visite Spesialis'),
          ('19.9','Validitas Asesmen Kebidanan'),
          ('19.10','LOS Post SC <3')
        ) AS headers(code, header)
       WHERE headers.code = v_code;

      IF v_header IS NULL
         OR NOT (v_source_cells ? v_code)
         OR coalesce(v_form->>v_header, '') <> coalesce(v_source_cells->>v_code, '') THEN
        RAISE EXCEPTION 'Kolom sumber % tidak konsisten dengan form_fields pada baris Excel %.', v_header, v_source_row USING ERRCODE = '22023';
      END IF;

      IF coalesce(v_source_cells->>v_code, '') <> ''
         AND NOT (v_source_values ? v_code) THEN
        RAISE EXCEPTION 'Respons indikator % hilang dari payload meskipun nilai sumber terisi pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      IF coalesce(v_source_cells->>v_code, '') = ''
         AND (v_source_values ? v_code) THEN
        RAISE EXCEPTION 'Respons indikator % tidak boleh dibuat untuk sel sumber kosong pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;
    END LOOP;

    IF coalesce(v_unmapped->>'source_header', '') <> 'Kekosongan BHP/Linen'
       OR coalesce(v_unmapped->>'mapping_status', '') <> 'mapped_as_combined_stockout'
       OR coalesce(v_unmapped->>'source_value', '') <> coalesce(v_form->>'Kekosongan BHP/Linen', '')
       OR v_unmapped->'target_profiles' IS DISTINCT FROM
         '["19.6 Kekosongan BHP/Linen"]'::jsonb
       OR coalesce(v_unmapped->>'source_value','') <> coalesce(v_source_values->>'19.6','') THEN
      RAISE EXCEPTION 'Sumber gabungan BHP/Linen wajib dipertahankan dan tidak boleh dipaksakan ke 19.6/19.11.' USING ERRCODE = '22023';
    END IF;

    IF (
      SELECT count(*) FROM jsonb_object_keys(v_source_values)
    ) <> jsonb_array_length(v_responses)
       OR (
      SELECT count(*) FROM jsonb_object_keys(v_values)
    ) <> jsonb_array_length(v_responses)
       OR (
      SELECT count(*) FROM jsonb_object_keys(v_source_cells) AS cells(code)
       WHERE coalesce(v_source_cells->>code, '') <> ''
    ) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Jumlah sel sumber, sumber indikator, nilai inti, dan respons tidak sama pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id', '') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator Nifas tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;

      SELECT ip.code
        INTO v_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 19
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_code = ANY(v_seen_codes)
         OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator Nifas tidak aktif, salah unit/tahun, atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
      END IF;

      v_seen_ids := array_append(v_seen_ids, v_indicator_id);
      v_seen_codes := array_append(v_seen_codes, v_code);

      IF nullif(v_response->>'response_label', '') IS NULL
         OR coalesce(v_source_values->>v_code, '') = ''
         OR coalesce(v_response->'raw_value'->>'source_value', '') <> coalesce(v_source_values->>v_code, '')
         OR coalesce(v_response->'raw_value'->>'answer', '') <> coalesce(v_response->>'response_label', '')
         OR coalesce(v_values->v_code->>'source_value', '') <> coalesce(v_source_values->>v_code, '')
         OR coalesce(v_values->v_code->>'answer', '') <> coalesce(v_response->>'response_label', '')
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code
      THEN
        RAISE EXCEPTION 'Nilai sumber/inti/respons indikator % tidak konsisten pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      PERFORM aureka_quality.native_prepare_assert_workbook_response(v_indicator_id,v_response);
    END LOOP;

    IF cardinality(v_seen_codes) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Kode indikator Nifas berulang pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Write only after all rows in this batch have passed every validation.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 19
         AND qr.profile_year = 2026
         AND qr.measurement_grain = 'patient_episode'
         AND qr.subject_key = v_subject_key
         AND qr.status <> 'archived'
    ) THEN
      v_skipped := v_skipped + 1;
      CONTINUE;
    END IF;

    BEGIN
      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions','[]'::jsonb));
      v_record_id := NULL;
      
      v_imported := v_imported + 1;
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (
        SELECT 1
          FROM aureka_quality.quality_records qr
         WHERE qr.room_id = 19
           AND qr.profile_year = 2026
           AND qr.measurement_grain = 'patient_episode'
           AND qr.subject_key = v_subject_key
           AND qr.status <> 'archived'
      ) THEN
        v_skipped := v_skipped + 1;
      ELSE
        RAISE;
      END IF;
    END;
  END LOOP;

  RETURN jsonb_build_object('received_count',v_received,'prepared',v_native_rows,'skipped_existing_count',v_skipped);
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_nifas_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_pediatric_inpatient_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO 'pg_catalog'
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_native_rows jsonb := '[]'::jsonb;
  v_user_id uuid := p_actor;
  v_role text := (SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=p_actor AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL);
  v_row jsonb; v_payload jsonb; v_core jsonb; v_form jsonb; v_calc jsonb;
  v_source jsonb; v_source_values jsonb; v_source_cells jsonb; v_source_only jsonb;
  v_values jsonb; v_responses jsonb; v_response jsonb; v_map record;
  v_indicator_id uuid; v_code text; v_source_row integer; v_admission_date date;
  v_discharge_date date; v_birth_date date; v_subject_key text;
  v_response_code smallint; v_source_code smallint; v_option_count integer; v_match_count integer;
  v_record_id uuid; v_seen_codes text[]; v_seen_ids uuid[];
  v_received integer := 0; v_imported integer := 0; v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['22.1','22.2','22.3','22.4','22.5','22.6','22.7','22.8'];
BEGIN
  IF v_user_id IS NULL THEN RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Rawat Inap Anak.' USING ERRCODE='28000'; END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN RAISE EXCEPTION 'Impor Rawat Inap Anak hanya untuk Admin/PMKP.' USING ERRCODE='42501'; END IF;
  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=22 AND m.is_active)) THEN RAISE EXCEPTION 'Akses ke unit Rawat Inap Anak tidak tersedia.' USING ERRCODE='42501'; END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN RAISE EXCEPTION 'Batch Rawat Inap Anak harus berupa array.' USING ERRCODE='22023'; END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN RAISE EXCEPTION 'Batch harus berisi 1–20 episode.' USING ERRCODE='22023'; END IF;
  IF (SELECT count(DISTINCT x.item->'payload'->>'subject_key') FROM jsonb_array_elements(p_rows) x(item)) <> v_received THEN
    RAISE EXCEPTION 'Kunci baris Excel kosong atau duplikat dalam batch.' USING ERRCODE='22023';
  END IF;
  IF (SELECT count(DISTINCT ip.code) FROM aureka_quality.indicator_profiles ip
       WHERE ip.room_id=22 AND ip.profile_year=2026 AND ip.is_active=true AND ip.status='published'
         AND ip.code=ANY(v_expected_codes) AND jsonb_typeof(ip.options_json)='array'
         AND jsonb_array_length(ip.options_json)>0) <> 8 THEN
    RAISE EXCEPTION 'Enam master indikator 22.1, 22.2, 22.3, 22.6, 22.7, 22.8 harus aktif dan memiliki pilihan.' USING ERRCODE='23503';
  END IF;

  -- Validate the entire batch before the first write.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows) LOOP
    v_payload:=v_row->'payload'; v_responses:=v_row->'responses';
    v_core:=v_payload->'core_data'; v_form:=v_core->'form_fields'; v_calc:=v_core->'calculated_fields';
    v_source:=v_core->'source_import'; v_source_values:=v_source->'source_indicator_values';
    v_source_cells:=v_source->'source_indicator_cells'; v_source_only:=v_source->'source_only_fields';
    v_values:=v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload),'')<>'object' OR coalesce(jsonb_typeof(v_core),'')<>'object'
       OR coalesce(jsonb_typeof(v_form),'')<>'object' OR coalesce(jsonb_typeof(v_calc),'')<>'object'
       OR coalesce(jsonb_typeof(v_source),'')<>'object' OR coalesce(jsonb_typeof(v_source_values),'')<>'object'
       OR coalesce(jsonb_typeof(v_source_cells),'')<>'object' OR coalesce(jsonb_typeof(v_source_only),'')<>'array'
       OR coalesce(jsonb_typeof(v_values),'')<>'object' OR coalesce(jsonb_typeof(v_responses),'')<>'array'
       OR jsonb_array_length(v_responses)>8 OR jsonb_array_length(v_source_only)<>4
       OR coalesce(jsonb_typeof(v_row->'attributions'),'')<>'array' OR jsonb_array_length(v_row->'attributions')<>0 THEN
      RAISE EXCEPTION 'Struktur payload Rawat Inap Anak tidak valid.' USING ERRCODE='22023';
    END IF;

    IF coalesce(v_payload->>'room_id','')<>'22' OR coalesce(v_payload->>'profile_year','')<>'2026'
       OR coalesce(v_payload->>'measurement_grain','')<>'patient_episode' OR coalesce(v_payload->>'status','')<>'ready'
       OR coalesce(v_payload->>'review_required','false')<>'true'
       OR coalesce(v_core->>'room_id','')<>'22' OR coalesce(v_core->>'unit_name','')<>'Rawat Inap Anak'
       OR coalesce(v_core->>'measurement_grain','')<>'patient_episode'
       OR coalesce(v_core->>'status','')<>'Ready for Review' OR coalesce(v_core->>'workflow_status','')<>'Ready for Review'
       OR coalesce(v_source->>'source_sheet','')<>'Logbook' OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL THEN
      RAISE EXCEPTION 'Payload harus berasal dari Logbook Rawat Inap Anak 2026 dan berstatus Ready for Review.' USING ERRCODE='22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$' OR coalesce(v_source->>'source_excel_no','') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber tidak valid.' USING ERRCODE='22023';
    END IF;
    v_source_row:=(v_source->>'source_excel_row')::integer;
    IF v_source_row<3 OR v_source_row>5002 THEN RAISE EXCEPTION 'Nomor baris Excel harus 3–5002.' USING ERRCODE='22023'; END IF;
    v_subject_key:='excel-pmkp-rawat-inap-anak-2026:row:'||v_source_row;
    IF coalesce(v_payload->>'subject_key','')<>v_subject_key OR coalesce(v_source->>'idempotency_basis','')<>'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi harus memakai nomor baris Excel fisik.' USING ERRCODE='22023';
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'),'') IS NULL OR nullif(btrim(v_form->>'No. Rekam Medis'),'') IS NULL
       OR nullif(btrim(v_form->>'Tanggal Masuk'),'') IS NULL THEN
      RAISE EXCEPTION 'Nama, No. RM dan Tanggal Masuk wajib tersedia pada baris Excel %.',v_source_row USING ERRCODE='22023';
    END IF;

    BEGIN v_admission_date:=(v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk tidak valid pada baris Excel %.',v_source_row USING ERRCODE='22007';
    END;
    IF v_admission_date::text<>coalesce(v_form->>'Tanggal Masuk','') OR extract(year FROM v_admission_date)::integer<>2026
       OR coalesce(v_core->>'admission_at','')<>v_admission_date::text OR coalesce(v_payload->>'record_date','')<>v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk harus konsisten dan berada pada 2026 (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    v_discharge_date:=NULL;
    IF nullif(v_form->>'Tanggal Keluar','') IS NOT NULL THEN
      BEGIN v_discharge_date:=(v_form->>'Tanggal Keluar')::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        RAISE EXCEPTION 'Tanggal Keluar tidak valid pada baris Excel %.',v_source_row USING ERRCODE='22007';
      END;
      IF v_discharge_date::text<>v_form->>'Tanggal Keluar' OR v_discharge_date<v_admission_date
         THEN
        RAISE EXCEPTION 'Tanggal Keluar harus valid dan tidak sebelum Tanggal Masuk (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    ELSIF v_form->'Tanggal Keluar' IS DISTINCT FROM 'null'::jsonb THEN
      RAISE EXCEPTION 'Tanggal Keluar kosong harus disimpan sebagai null (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;
    IF (v_discharge_date IS NULL AND v_core->>'discharge_at' IS NOT NULL)
       OR (v_discharge_date IS NOT NULL AND coalesce(v_core->>'discharge_at','')<>v_discharge_date::text) THEN
      RAISE EXCEPTION 'Tanggal Keluar pada core_data tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    IF v_discharge_date IS NULL THEN
      IF v_form->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb OR v_calc->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'LOS turunan harus null untuk episode ongoing (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    ELSE
      IF coalesce(v_form->>'Lenght of Stay','')<>(v_discharge_date-v_admission_date)::text
         OR coalesce(v_calc->>'Lenght of Stay','')<>(v_discharge_date-v_admission_date)::text THEN
        RAISE EXCEPTION 'LOS turunan harus sama dengan selisih tanggal (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    END IF;

    IF nullif(v_form->>'Tanggal Lahir','') IS NOT NULL THEN
      BEGIN v_birth_date:=(v_form->>'Tanggal Lahir')::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        RAISE EXCEPTION 'Tanggal Lahir tidak valid pada baris Excel %.',v_source_row USING ERRCODE='22007';
      END;
      IF v_birth_date::text<>v_form->>'Tanggal Lahir' OR v_birth_date>v_admission_date THEN
        RAISE EXCEPTION 'Tanggal Lahir harus valid dan tidak setelah Tanggal Masuk (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    END IF;

    IF coalesce(v_core->>'patient_name','')<>coalesce(v_form->>'Nama Pasien','')
       OR coalesce(v_core->>'medical_record_no','')<>coalesce(v_form->>'No. Rekam Medis','') THEN
      RAISE EXCEPTION 'Identitas pasien pada core_data tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_cells))<>12 THEN
      RAISE EXCEPTION 'Delapan kolom indikator dan empat kolom sumber Dengue wajib dipertahankan (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    FOR v_map IN SELECT * FROM (VALUES
      ('22.1','Assessment Stunting Wasting2'),('22.2','Ketenangan Pasien'),
      ('22.3','Infus Vena Perifer'),('22.4','Kekosongan Linen'),('22.5','Kekosongan Obat'),('22.6','Transfer IGD'),
      ('22.7','Visite Spesialis'),('22.8','Validitas Asesmen Keperawatan')
    ) AS mapping(code,header)
    LOOP
      IF NOT (v_source_cells ? v_map.code) OR coalesce(v_form->>v_map.header,'')<>coalesce(v_source_cells->>v_map.code,'') THEN
        RAISE EXCEPTION 'Kolom sumber % tidak konsisten pada baris Excel %.',v_map.header,v_source_row USING ERRCODE='22023';
      END IF;
      IF coalesce(v_source_cells->>v_map.code,'')<>'' AND NOT (v_source_values ? v_map.code) THEN
        RAISE EXCEPTION 'Respons indikator % hilang walau sel sumber terisi (baris Excel %).',v_map.code,v_source_row USING ERRCODE='22023';
      END IF;
      IF coalesce(v_source_cells->>v_map.code,'')='' AND (v_source_values ? v_map.code) AND v_map.code<>'22.5' THEN
        RAISE EXCEPTION 'Respons indikator % tidak boleh dibuat dari sel kosong (baris Excel %).',v_map.code,v_source_row USING ERRCODE='22023';
      END IF;
    END LOOP;


    IF coalesce(v_source_only->0->>'code','')<>'22.9' OR coalesce(v_source_only->0->>'source_header','')<>'Demam 2–7H + Trombositopenia + ↑Ht'
       OR coalesce(v_source_only->0->>'source_value','')<>coalesce(v_form->>'Demam 2–7H + Trombositopenia + ↑Ht','')
       OR coalesce(v_source_only->0->>'mapping_status','')<>'clinical_definition_pending_source_only'
       OR coalesce(v_source_only->1->>'code','')<>'22.10' OR coalesce(v_source_only->1->>'source_header','')<>'DR ≥1×/Hari'
       OR coalesce(v_source_only->1->>'source_value','')<>coalesce(v_form->>'DR ≥1×/Hari','')
       OR coalesce(v_source_only->1->>'mapping_status','')<>'clinical_definition_pending_source_only'
       OR coalesce(v_source_only->2->>'code','')<>'22.11' OR coalesce(v_source_only->2->>'source_header','')<>'Kristaloid ≥500 cc/8J'
       OR coalesce(v_source_only->2->>'source_value','')<>coalesce(v_form->>'Kristaloid ≥500 cc/8J','')
       OR coalesce(v_source_only->2->>'mapping_status','')<>'clinical_definition_pending_source_only'
       OR coalesce(v_source_only->3->>'code','')<>'22.12' OR coalesce(v_source_only->3->>'source_header','')<>'Tidak DSS'
       OR coalesce(v_source_only->3->>'source_value','')<>coalesce(v_form->>'Tidak DSS','')
       OR coalesce(v_source_only->3->>'mapping_status','')<>'clinical_definition_pending_source_only'
 THEN
      RAISE EXCEPTION 'Sumber Dengue tidak lengkap atau tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_values))<>jsonb_array_length(v_responses)
       OR (SELECT count(*) FROM jsonb_object_keys(v_values))<>jsonb_array_length(v_responses)
       OR (SELECT count(*) FROM jsonb_each_text(v_source_cells) AS c(k,val)
           WHERE k=ANY(v_expected_codes) AND k<>'22.5' AND nullif(btrim(val),'') IS NOT NULL) + 1 <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Jumlah sel indikator terisi dan respons tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    v_seen_codes:=ARRAY[]::text[]; v_seen_ids:=ARRAY[]::uuid[];
    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses) LOOP
      IF coalesce(v_response->>'indicator_id','') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator tidak valid (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
      v_indicator_id:=(v_response->>'indicator_id')::uuid; v_code:=NULL;
      SELECT ip.code INTO v_code FROM aureka_quality.indicator_profiles ip
       WHERE ip.id=v_indicator_id AND ip.room_id=22 AND ip.profile_year=2026
         AND ip.is_active=true AND ip.status='published' AND ip.code=ANY(v_expected_codes);
      IF v_code IS NULL OR v_code=ANY(v_seen_codes) OR v_indicator_id=ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator tidak aktif, salah unit/tahun, atau duplikat (baris Excel %).',v_source_row USING ERRCODE='23503';
      END IF;
      v_seen_codes:=array_append(v_seen_codes,v_code); v_seen_ids:=array_append(v_seen_ids,v_indicator_id);

      IF nullif(v_response->>'response_label','') IS NULL
         OR coalesce(v_source_values->>v_code,'')=''
         OR coalesce(v_response->'raw_value'->>'source_value','')<>coalesce(v_source_values->>v_code,'')
         OR coalesce(v_response->'raw_value'->>'answer','')<>coalesce(v_response->>'response_label','')
         OR coalesce(v_values->v_code->>'source_value','')<>coalesce(v_source_values->>v_code,'')
         OR coalesce(v_values->v_code->>'answer','')<>coalesce(v_response->>'response_label','')
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code
         OR NOT (
           (coalesce(v_response->'raw_value'->>'review_required','false')='true'
             AND coalesce(v_response->>'review_status','')='pending'
             AND coalesce(v_response->'raw_value'->>'mapping_status','') IN ('mapped_pending_classification','not_in_master','ambiguous_master','source_code_conflict'))
           OR
           (coalesce(v_response->'raw_value'->>'review_required','true')='false'
             AND coalesce(v_response->>'review_status','')='not_required'
             AND coalesce(v_response->'raw_value'->>'mapping_status','')='mapped')
         ) THEN
        RAISE EXCEPTION 'Nilai sumber/respons indikator % tidak konsisten atau belum pending (baris Excel %).',v_code,v_source_row USING ERRCODE='22023';
      END IF;

      IF v_code='22.5' AND (
           coalesce(v_response->>'response_code','') NOT IN ('1','3')
           OR upper(btrim(coalesce(v_form->>'Kekosongan Obat',''))) IN
              ('#VALUE!','#NUM!','#REF!','#DIV/0!','#N/A','#NAME?','#NULL!','#SPILL!','#CALC!')
           OR v_response->>'review_status'<>'not_required'
         ) THEN
        RAISE EXCEPTION 'Nilai Kekosongan Obat tidak valid (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
      v_response_code:=NULL;
      IF nullif(v_response->>'response_code','') IS NOT NULL THEN
        v_response_code:=(v_response->>'response_code')::smallint;
        IF v_response_code NOT BETWEEN 1 AND 3 OR coalesce(v_response->'raw_value'->>'code','')<>v_response_code::text
           OR coalesce(v_response->'raw_value'->>'mapping_status','') NOT IN ('mapped_pending_classification','mapped')
           OR (nullif(v_response->'raw_value'->>'source_code','') IS NOT NULL AND (v_response->'raw_value'->>'source_code')::smallint<>v_response_code) THEN
          RAISE EXCEPTION 'Kode sumber indikator % tidak konsisten (baris Excel %).',v_code,v_source_row USING ERRCODE='22023';
        END IF;
        IF v_response->'raw_value'->>'mapping_status'='mapped' THEN
          SELECT count(*) INTO v_option_count FROM aureka_quality.indicator_profiles ip
            CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
           WHERE ip.id=v_indicator_id AND opt->>'label'=v_response->>'response_label'
             AND opt->>'code'=v_response_code::text
             AND opt->'numerator' IS NOT DISTINCT FROM v_response->'raw_value'->'numerator'
             AND opt->>'denominator'='true' AND opt->>'review_required'='false'
             AND v_response->'raw_value'->>'denominator'='true';
        ELSE
          SELECT count(*) INTO v_option_count FROM aureka_quality.indicator_profiles ip
            CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
           WHERE ip.id=v_indicator_id AND opt->>'label'=v_response->>'response_label'
             AND opt->>'code'=v_response_code::text AND opt->'numerator'='null'::jsonb
             AND opt->>'denominator'='true' AND opt->>'review_required'='true';
        END IF;
        IF v_option_count<>1 THEN RAISE EXCEPTION 'Pilihan indikator % tidak cocok unik dengan master (baris Excel %).',v_code,v_source_row USING ERRCODE='23503'; END IF;
        IF v_code='22.5' AND (
             coalesce(v_response->'raw_value'->>'free_text','')<>coalesce(v_form->>'Kekosongan Obat','')
             OR (coalesce(v_form->>'Kekosongan Obat','')<>'' AND
                 (v_response_code<>3 OR v_response->>'response_label'<>'Terjadi kekosongan obat'))
             OR (coalesce(v_form->>'Kekosongan Obat','')='' AND
                 (v_response_code<>1 OR v_response->>'response_label'<>'Tidak terjadi kekosongan obat'))
           ) THEN
          RAISE EXCEPTION 'Nama obat yang diisi wajib menjadi code 3; tanpa nama obat wajib menjadi code 1 (baris Excel %).',v_source_row USING ERRCODE='22023';
        END IF;
      ELSE
        IF v_response->'raw_value'->'code' IS DISTINCT FROM 'null'::jsonb THEN
          RAISE EXCEPTION 'Kode indikator null tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
        END IF;
        SELECT count(*) INTO v_match_count FROM aureka_quality.indicator_profiles ip
          CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
         WHERE ip.id=v_indicator_id AND opt->>'label'=v_response->>'response_label';

        IF v_response->'raw_value'->>'mapping_status'='mapped_pending_classification' THEN
          SELECT count(*) INTO v_option_count FROM aureka_quality.indicator_profiles ip
            CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
           WHERE ip.id=v_indicator_id AND opt->>'label'=v_response->>'response_label'
             AND opt->'code'='null'::jsonb AND opt->'numerator'='null'::jsonb
             AND opt->>'denominator'='true' AND opt->>'review_required'='true';
          IF v_option_count<>1 THEN RAISE EXCEPTION 'Pilihan tanpa kode indikator % tidak cocok unik (baris Excel %).',v_code,v_source_row USING ERRCODE='23503'; END IF;
        ELSIF v_response->'raw_value'->>'mapping_status'='source_code_conflict' THEN
          IF nullif(v_response->'raw_value'->>'source_code','') IS NULL THEN RAISE EXCEPTION 'Konflik kode indikator tanpa kode sumber (baris Excel %).',v_source_row USING ERRCODE='22023'; END IF;
          v_source_code:=(v_response->'raw_value'->>'source_code')::smallint;
          SELECT count(*) INTO v_option_count FROM aureka_quality.indicator_profiles ip
            CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
           WHERE ip.id=v_indicator_id AND opt->>'label'=v_response->>'response_label'
             AND opt->'code' IS DISTINCT FROM to_jsonb(v_source_code)
             AND opt->'numerator'='null'::jsonb AND opt->>'denominator'='true' AND opt->>'review_required'='true';
          IF v_option_count<>1 THEN RAISE EXCEPTION 'Konflik kode indikator % tidak cocok master (baris Excel %).',v_code,v_source_row USING ERRCODE='23503'; END IF;
        ELSIF v_response->'raw_value'->>'mapping_status'='not_in_master' THEN
          IF v_match_count<>0 THEN RAISE EXCEPTION 'Respons % ditandai not-in-master tetapi label ditemukan (baris Excel %).',v_code,v_source_row USING ERRCODE='22023'; END IF;
        ELSIF v_response->'raw_value'->>'mapping_status'='ambiguous_master' THEN
          IF v_match_count<2 THEN RAISE EXCEPTION 'Respons % ditandai ambigu tanpa pasangan ganda (baris Excel %).',v_code,v_source_row USING ERRCODE='22023'; END IF;
        END IF;
      END IF;
    END LOOP;
    IF cardinality(v_seen_codes)<>jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Kode indikator berulang pada baris Excel %.',v_source_row USING ERRCODE='22023';
    END IF;
  END LOOP;

  -- Write only after all rows in the batch have passed validation.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows) LOOP
    v_payload:=v_row->'payload'; v_subject_key:=v_payload->>'subject_key';
    IF EXISTS (SELECT 1 FROM aureka_quality.quality_records qr
       WHERE qr.room_id=22 AND qr.profile_year=2026 AND qr.measurement_grain='patient_episode'
         AND qr.subject_key=v_subject_key AND qr.status<>'archived') THEN
      v_skipped:=v_skipped+1; CONTINUE;
    END IF;
    BEGIN
      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions','[]'::jsonb));
      v_record_id := NULL;
      
      v_imported:=v_imported+1;
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (SELECT 1 FROM aureka_quality.quality_records qr
        WHERE qr.room_id=22 AND qr.profile_year=2026 AND qr.measurement_grain='patient_episode'
          AND qr.subject_key=v_subject_key AND qr.status<>'archived') THEN
        v_skipped:=v_skipped+1;
      ELSE RAISE;
      END IF;
    END;
  END LOOP;
  RETURN jsonb_build_object('received_count',v_received,'prepared',v_native_rows,'skipped_existing_count',v_skipped);
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_pediatric_inpatient_logbook_batch(uuid,jsonb) FROM PUBLIC;
COMMIT;
