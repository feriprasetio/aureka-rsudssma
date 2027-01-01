-- Transitional read-only preparation candidates, derived from live source catalog.
-- No source data; no Supabase auth/RPC dependency; do not grant PUBLIC access.
-- Rust owns session checks, locking and all writes. STABLE functions cannot write.
BEGIN;
CREATE FUNCTION aureka_quality.native_prepare_assert_workbook_response(p_indicator_id uuid, p_response jsonb)
 RETURNS void
 LANGUAGE plpgsql
 STABLE
 SET search_path TO ''
AS $function$
DECLARE
  v_status text := coalesce(p_response->>'review_status','');
  v_raw jsonb := p_response->'raw_value';
  v_mapping text := coalesce(v_raw->>'mapping_status','');
  v_code text := p_response->>'response_code';
  v_source_code text := v_raw->>'source_code';
  v_options integer;
BEGIN
  IF v_raw->'code' IS DISTINCT FROM p_response->'response_code'
     OR (v_code IS NOT NULL AND v_code !~ '^[1-3]$') THEN
    RAISE EXCEPTION 'Kode respons workbook tidak konsisten.' USING ERRCODE='22023';
  END IF;

  IF v_mapping IN ('not_in_master','ambiguous_master','source_code_conflict') THEN
    IF v_code IS NOT NULL OR v_status <> 'pending' OR v_raw->'numerator' IS DISTINCT FROM 'null'::jsonb
       OR coalesce(v_raw->>'review_required','false') <> 'true'
       OR nullif(btrim(v_raw->>'source_value'),'') IS NULL THEN
      RAISE EXCEPTION 'Respons sumber yang belum terpetakan harus disimpan untuk ditinjau.' USING ERRCODE='22023';
    END IF;
    RETURN;
  END IF;

  IF (v_source_code IS NOT NULL AND v_source_code IS DISTINCT FROM v_code)
     OR NOT (
       (v_mapping = 'mapped_existing_master' AND v_status = 'not_required' AND coalesce(v_raw->>'review_required','') = 'false')
       OR (v_mapping = 'mapped_pending_classification' AND v_status = 'pending' AND coalesce(v_raw->>'review_required','') = 'true')
     ) THEN
    RAISE EXCEPTION 'Status atau kode sumber workbook tidak konsisten dengan master.' USING ERRCODE='22023';
  END IF;
  SELECT count(*) INTO v_options
  FROM aureka_quality.indicator_profiles p
  CROSS JOIN LATERAL jsonb_array_elements(p.options_json) opt
  WHERE p.id = p_indicator_id AND p.is_active AND p.status = 'published'
    AND opt->>'label' = p_response->>'response_label'
    AND opt->>'code' IS NOT DISTINCT FROM v_code
    AND (
      v_status = 'pending' OR (
        jsonb_typeof(opt->'numerator') = 'boolean'
        AND coalesce(opt->>'review_required','false') = 'false'
        AND opt->'numerator' IS NOT DISTINCT FROM v_raw->'numerator'
        AND opt->'denominator' IS NOT DISTINCT FROM v_raw->'denominator'
      )
    );
  IF v_options <> 1 THEN
    RAISE EXCEPTION 'Pilihan workbook tidak cocok secara unik dengan master aktif.' USING ERRCODE='23503';
  END IF;
END
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_assert_workbook_response(uuid,jsonb) FROM PUBLIC;
CREATE FUNCTION aureka_quality.native_prepare_gizi_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_raw_value jsonb;
  v_options jsonb;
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
  v_request_date date;
  v_expected_codes text[] := ARRAY['7.1', '7.2'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor logbook Instalasi Gizi.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Instalasi Gizi hanya diizinkan bagi role ADMIN atau PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=7 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Instalasi Gizi tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor Gizi harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 500 THEN
    RAISE EXCEPTION 'Jumlah baris per batch harus antara 1 dan 500.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Gizi berisi kunci baris Excel yang kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(*)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 7
       AND ip.profile_year = 2026
       AND ip.is_active
       AND ip.status = 'published'
       AND ip.code = ANY (v_expected_codes)
  ) <> 2 OR (
    SELECT count(DISTINCT ip.code)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 7
       AND ip.profile_year = 2026
       AND ip.is_active
       AND ip.status = 'published'
       AND ip.code = ANY (v_expected_codes)
  ) <> 2 THEN
    RAISE EXCEPTION 'Master indikator Gizi 7.1 dan 7.2 harus aktif dan published sebelum impor.' USING ERRCODE = '23503';
  END IF;

  -- Validate every record and its two indicator responses before the first insert.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_attributions := coalesce(v_row->'attributions', '[]'::jsonb);

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_responses), '') <> 'array'
       OR jsonb_array_length(v_responses) <> 2
       OR coalesce(jsonb_typeof(v_attributions), '') <> 'array'
       OR jsonb_array_length(v_attributions) <> 0 THEN
      RAISE EXCEPTION 'Bentuk payload, dua respons indikator, atau atribusi Gizi tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '7'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true' THEN
      RAISE EXCEPTION 'Batch Gizi hanya menerima episode pasien profil 2026 berstatus Ready for Review.' USING ERRCODE = '22023';
    END IF;

    v_key := v_payload->>'subject_key';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_indicator_values := v_core->'indicator_values';

    IF v_key IS NULL
       OR v_key !~ '^excel-pmkp-gizi-2026:row:[0-9]+$'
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
       OR v_source IS DISTINCT FROM v_payload->'subject_json'->'source_import'
       OR NOT (v_source_values ? '7.1' AND v_source_values ? '7.2') THEN
      RAISE EXCEPTION 'Identitas sumber workbook/Logbook Gizi tidak valid.' USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_source_row := (v_source->>'source_excel_row')::integer;
    EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN
      RAISE EXCEPTION 'Nomor baris fisik Excel pada sumber Gizi tidak valid.' USING ERRCODE = '22023';
    END;

    IF v_source_row < 3
       OR v_source_row > 5003
       OR v_key <> 'excel-pmkp-gizi-2026:row:' || v_source_row THEN
      RAISE EXCEPTION 'Nomor baris fisik Excel tidak konsisten dengan kunci impor Gizi.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_core->>'unit_name', '') <> 'Instalasi Gizi'
       OR coalesce(v_core->>'room_id', '') <> '7'
       OR coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '')
       OR coalesce(v_form->>'Instruksi', '') <> coalesce(v_source_values->>'7.2', '') THEN
      RAISE EXCEPTION 'Identitas pasien/unit atau nilai Instruksi DPJP tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_form->>'Tanggal Masuk', '') !~ '^\d{4}-\d{2}-\d{2}$'
       OR coalesce(v_payload->>'record_date', '') <> coalesce(v_form->>'Tanggal Masuk', '')
       OR coalesce(v_core->>'admission_at', '') <> coalesce(v_form->>'Tanggal Masuk', '') THEN
      RAISE EXCEPTION 'Tanggal masuk atau record_date tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_request_date := (v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal masuk tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_request_date::text <> (v_form->>'Tanggal Masuk')
       OR (v_payload->>'record_date')::date <> v_request_date
       OR extract(year FROM v_request_date) <> 2026 THEN
      RAISE EXCEPTION 'Tanggal masuk harus valid dan berada pada profil tahun 2026 (baris Excel %).', v_source_row USING ERRCODE = '22007';
    END IF;

    IF coalesce(v_source_values->>'7.1', '') <> coalesce(v_indicator_values->'7.1'->>'source_value', '')
       OR coalesce(v_source_values->>'7.2', '') <> coalesce(v_indicator_values->'7.2'->>'source_value', '') THEN
      RAISE EXCEPTION 'Nilai sumber indikator dan core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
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
         AND ip.room_id = 7
         AND ip.profile_year = 2026
         AND ip.is_active
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_indicator_id = ANY(v_seen_ids)
         OR v_code = ANY(v_seen_codes)
         OR coalesce(jsonb_typeof(v_options), '') <> 'array' THEN
        RAISE EXCEPTION 'ID/kode indikator Gizi tidak valid atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
      END IF;

      v_seen_ids := array_append(v_seen_ids, v_indicator_id);
      v_seen_codes := array_append(v_seen_codes, v_code);
      v_source_text := coalesce(v_source_values->>v_code, '');
      v_response_label := nullif(v_response->>'response_label', '');
      v_response_code := nullif(v_response->>'response_code', '');
      v_raw_value := v_response->'raw_value';
      v_match_status := coalesce(v_raw_value->>'match_status', '');

      IF coalesce(jsonb_typeof(v_raw_value), '') <> 'object'
         OR coalesce(v_raw_value->>'source_value', '') <> v_source_text
         OR coalesce(v_response->>'review_status', '') <> 'pending'
         OR coalesce(v_indicator_values->v_code->>'source_value', '') <> v_source_text
         OR coalesce(v_indicator_values->v_code->>'answer', '') <> coalesce(v_raw_value->>'answer', '') THEN
        RAISE EXCEPTION 'Provenance atau respons indikator % tidak konsisten pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      IF v_source_text = '' THEN
        IF v_response_label IS NOT NULL
           OR v_response_code IS NOT NULL
           OR nullif(v_response->>'other_text', '') IS NOT NULL
           OR coalesce(v_raw_value->>'answer', '') <> ''
           OR v_match_status <> 'missing'
           OR coalesce(v_indicator_values->v_code->>'match_status', '') <> 'missing' THEN
          RAISE EXCEPTION 'Respons kosong indikator % harus tetap kosong dan ditandai untuk review (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      ELSIF v_response_code IS NOT NULL THEN
        IF v_response_code !~ '^[1-3]$'
           OR v_response_label IS NULL
           OR v_match_status NOT IN ('matched', 'needs_review')
           OR coalesce(v_raw_value->>'answer', '') <> v_response_label
           OR coalesce(v_raw_value->>'code', '') <> v_response_code
           OR coalesce(v_indicator_values->v_code->>'code', '') <> v_response_code
           OR coalesce(v_indicator_values->v_code->>'answer', '') <> v_response_label
           OR (v_source_text ~* '[(]code[[:space:]]*[0-9]+[)]$' AND v_source_text !~* ('[(]code[[:space:]]*' || v_response_code || '[)]$'))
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
           OR nullif(v_response->>'other_text', '') IS NULL
           OR coalesce(v_response->>'other_text', '') <> v_source_text
           OR coalesce(v_raw_value->>'answer', '') <> v_response_label
           OR coalesce(v_raw_value->>'code', '') <> ''
           OR coalesce(v_indicator_values->v_code->>'answer', '') <> v_response_label
           OR coalesce(v_indicator_values->v_code->>'match_status', '') <> 'needs_review'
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
           OR coalesce(v_raw_value->>'answer', '') <> ''
           OR coalesce(v_raw_value->>'code', '') <> ''
           OR coalesce(v_indicator_values->v_code->>'answer', '') <> ''
           OR coalesce(v_indicator_values->v_code->>'match_status', '') <> 'unmatched' THEN
          RAISE EXCEPTION 'Nilai sumber indikator % yang tidak dikenal harus dipertahankan sebagai unmatched dan menunggu klasifikasi (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> 2
       OR NOT ('7.1' = ANY(v_seen_codes))
       OR NOT ('7.2' = ANY(v_seen_codes)) THEN
      RAISE EXCEPTION 'Setiap episode Gizi harus memuat tepat satu respons untuk indikator 7.1 dan 7.2.' USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Save only after the complete batch passes all checks. The existing RPC enforces authenticated room access and audit handling.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 7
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
         WHERE qr.room_id = 7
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_gizi_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_icu_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_source_columns jsonb;
  v_bhp_source jsonb;
  v_values jsonb;
  v_responses jsonb;
  v_response jsonb;
  v_option_count integer;
  v_indicator_id uuid;
  v_code text;
  v_seen_codes text[];
  v_seen_ids uuid[];
  v_source_row integer;
  v_admission_date date;
  v_discharge_date date;
  v_los integer;
  v_subject_key text;
  v_response_code smallint;
  v_review_status text;
  v_record_id uuid;
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['14.1','14.2','14.3','14.4','14.5','14.6','14.7','14.8','14.9'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook ICU.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook ICU hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=14 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke Intensive Care Unit & High Care Unit tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor ICU harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor ICU harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
    FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch ICU berisi kunci baris Excel yang kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 14
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY (v_expected_codes)
  ) <> 9 THEN
    RAISE EXCEPTION 'Sembilan master indikator ICU 14.1–14.9 harus aktif dan terbit sebelum impor.' USING ERRCODE = '23503';
  END IF;

  -- Validate the entire batch before the first write.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_calc := v_core->'calculated_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_source_columns := v_source->'source_indicator_columns';
    v_bhp_source := v_source->'source_bhp_linen';
    v_values := v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_core), '') <> 'object'
       OR coalesce(jsonb_typeof(v_form), '') <> 'object'
       OR coalesce(jsonb_typeof(v_calc), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_columns), '') <> 'object'
       OR coalesce(jsonb_typeof(v_bhp_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_responses), '') <> 'array'
       OR jsonb_array_length(v_responses) <> 9
       OR coalesce(jsonb_typeof(v_row->'attributions'), '') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload ICU harus memiliki delapan respons indikator dan tanpa atribusi otomatis.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '14'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true'
       OR coalesce(v_core->>'room_id', '') <> '14'
       OR coalesce(v_core->>'unit_name', '') <> 'Intensive Care Unit & High Care Unit'
       OR coalesce(v_core->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_core->>'status', '') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status', '') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet', '') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL
       OR coalesce(v_source->>'source_mode', '') <> 'data_only'
       OR coalesce(v_source->>'source_file_sha256', '') !~ '^[a-f0-9]{64}$'
       OR nullif(btrim(v_source->>'source_storage_bucket'), '') IS NOT NULL
       OR nullif(btrim(v_source->>'source_storage_path'), '') IS NOT NULL THEN
      RAISE EXCEPTION 'Payload hanya menerima episode ICU/HCU 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row', '') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no', '') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber ICU tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5003 THEN
      RAISE EXCEPTION 'Nomor baris Excel ICU harus berada pada rentang 3–5003.' USING ERRCODE = '22023';
    END IF;

    v_subject_key := 'excel-pmkp-icu-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key', '') <> v_subject_key
       OR coalesce(v_source->>'idempotency_basis', '') <> 'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi ICU harus menggunakan nomor baris sumber Excel.' USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := (v_form->>'Tanggal Masuk')::date;
      v_discharge_date := (v_form->>'Tanggal Keluar')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal masuk/keluar ICU tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> coalesce(v_form->>'Tanggal Masuk', '')
       OR v_discharge_date::text <> coalesce(v_form->>'Tanggal Keluar', '')
       OR extract(year FROM v_admission_date)::integer <> 2026
       OR v_discharge_date < v_admission_date
       OR coalesce(v_payload->>'record_date', '') <> v_admission_date::text
       OR coalesce(v_core->>'admission_at', '') <> v_admission_date::text
       OR coalesce(v_core->>'discharge_at', '') <> v_discharge_date::text THEN
      RAISE EXCEPTION 'Tanggal episode ICU harus konsisten, tidak terbalik, dan memiliki tanggal masuk tahun 2026 pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_los := v_discharge_date - v_admission_date;
    IF coalesce(v_form->>'Lenght of Stay', '') !~ '^[0-9]+$'
       OR coalesce(v_calc->>'Lenght of Stay', '') <> v_los::text
       OR coalesce(v_form->>'Lenght of Stay', '') <> v_los::text THEN
      RAISE EXCEPTION 'LOS ICU harus sama dengan selisih tanggal masuk dan keluar pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'), '') IS NULL
       OR nullif(btrim(v_form->>'No. Rekam Medis'), '') IS NULL
       OR nullif(btrim(v_form->>'Diagnosa Tegak'), '') IS NULL
       OR nullif(btrim(v_form->>'Status Pulang'), '') IS NULL
       OR nullif(btrim(v_form->>'Perawat Penerima'), '') IS NULL
       OR nullif(btrim(v_form->>'DPJP'), '') IS NULL
       OR coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '') THEN
      RAISE EXCEPTION 'Identitas dan informasi episode pada form_fields ICU tidak lengkap/konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF nullif(btrim(v_bhp_source->>'source_header'), '') IS NULL
       OR coalesce(v_bhp_source->>'indicator_code', '') <> '14.1'
       OR nullif(btrim(v_bhp_source->>'source_value'), '') IS NULL
       OR coalesce(v_bhp_source->>'source_value', '') <> coalesce(v_form->>'Kekosongan BHP/Linen', '')
       OR coalesce(v_bhp_source->>'source_value', '') <> coalesce(v_source_values->>'14.1', '')
       OR coalesce(v_source_columns->>'14.1', '') <> coalesce(v_bhp_source->>'source_header', '')
       OR coalesce(v_values->'14.1'->>'source_value', '') <> coalesce(v_bhp_source->>'source_value', '') THEN
      RAISE EXCEPTION 'Kolom Excel Kekosongan BHP/Linen harus dipetakan ke indikator 14.1 dengan nilai dan header sumber yang konsisten.' USING ERRCODE = '22023';
    END IF;

    IF (
      SELECT count(*)
      FROM jsonb_object_keys(v_source_values)
    ) <> 9
       OR (
         SELECT count(*)
         FROM jsonb_object_keys(v_values)
       ) <> 9 THEN
      RAISE EXCEPTION 'Sumber dan nilai inti ICU harus memuat tepat sembilan indikator 14.1–14.9.' USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id', '') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator ICU tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;

      SELECT ip.code
      INTO v_code
      FROM aureka_quality.indicator_profiles ip
      WHERE ip.id = v_indicator_id
        AND ip.room_id = 14
        AND ip.profile_year = 2026
        AND ip.is_active = true
        AND ip.status = 'published'
        AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_code = ANY(v_seen_codes)
         OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada master indikator ICU yang tidak aktif, bukan milik unit/tahun, atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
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

      v_review_status := coalesce(v_response->>'review_status', '');
      IF nullif(v_response->>'response_code', '') IS NULL THEN
        IF v_review_status <> 'pending'
           OR coalesce(v_response->'raw_value'->>'review_required', 'false') <> 'true'
           OR coalesce(v_response->'raw_value'->>'mapping_status', '') NOT IN ('master_pending', 'source_master_conflict', 'not_in_master', 'ambiguous_master') THEN
          RAISE EXCEPTION 'Respons indikator % tanpa kode master harus berstatus pending dengan alasan pemetaan pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      ELSE
        v_response_code := (v_response->>'response_code')::smallint;
        IF v_response_code NOT BETWEEN 1 AND 3
           OR (v_review_status = 'pending') <>
              (coalesce(v_response->'raw_value'->>'review_required', 'false') = 'true')
           OR coalesce(v_response->'raw_value'->>'mapping_status', '') <> 'mapped'
           OR coalesce(v_response->'raw_value'->>'code', '') <> v_response_code::text THEN
          RAISE EXCEPTION 'Respons indikator % memiliki kode atau status telaah yang tidak valid pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*)
        INTO v_option_count
        FROM aureka_quality.indicator_profiles ip
        CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
        WHERE ip.id = v_indicator_id
          AND opt->>'label' = v_response->>'response_label'
          AND opt->>'code' = v_response_code::text
          AND jsonb_typeof(opt->'numerator') = 'boolean'
          AND jsonb_typeof(opt->'denominator') = 'boolean'
          AND coalesce((opt->>'review_required')::boolean, false) =
              coalesce((v_response->'raw_value'->>'review_required')::boolean, false);

        IF v_option_count <> 1 THEN
          RAISE EXCEPTION 'Pilihan indikator % tidak ditemukan secara unik pada master aktif untuk baris Excel %.', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> 9
       OR NOT ('14.1' = ANY(v_seen_codes))
       OR NOT ('14.2' = ANY(v_seen_codes))
       OR NOT ('14.3' = ANY(v_seen_codes))
       OR NOT ('14.4' = ANY(v_seen_codes))
       OR NOT ('14.5' = ANY(v_seen_codes))
       OR NOT ('14.6' = ANY(v_seen_codes))
       OR NOT ('14.7' = ANY(v_seen_codes))
       OR NOT ('14.8' = ANY(v_seen_codes))
       OR NOT ('14.9' = ANY(v_seen_codes)) THEN
      RAISE EXCEPTION 'Setiap episode ICU wajib memiliki tepat satu respons untuk indikator 14.1–14.9.' USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Write only after every row in this batch passes all validations.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
      FROM aureka_quality.quality_records qr
      WHERE qr.room_id = 14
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
        WHERE qr.room_id = 14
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_icu_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_igd_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_source jsonb;
  v_source_values jsonb;
  v_indicator_values jsonb;
  v_response jsonb;
  v_options jsonb;
  v_auto_responses jsonb;
  v_auto_choice jsonb;
  v_auto_count bigint;
  v_auto_value jsonb;
  v_key text;
  v_hash text;
  v_source_row integer;
  v_received integer;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_record_id uuid;
  v_indicator_id uuid;
  v_code text;
  v_response_label text;
  v_response_code text;
  v_source_text text;
  v_match_status text;
  v_raw_value jsonb;
  v_core_value jsonb;
  v_answer text;
  v_record_date date;
  v_admission_at timestamp without time zone;
  v_seen_codes text[];
  v_seen_ids uuid[];
  v_expected_codes text[] := ARRAY['6.1','6.2','6.3','6.4','6.5','6.6','6.7'];
  v_mappings jsonb := '[]'::jsonb;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor logbook IGD.' USING ERRCODE = '28000';
  END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Impor workbook IGD hanya diizinkan bagi role ADMIN atau PMKP.' USING ERRCODE = '42501';
  END IF;
  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=6 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Instalasi Gawat Darurat tidak tersedia.' USING ERRCODE = '42501';
  END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch logbook IGD harus berupa array JSON.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 500 THEN
    RAISE EXCEPTION 'Jumlah baris per batch IGD harus 1–500.' USING ERRCODE = '22023';
  END IF;
  IF (
    SELECT count(*) FILTER (WHERE nullif(x.item->'payload'->>'subject_key','') IS NULL)
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) > 0 OR (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch IGD memiliki subject_key kosong atau berulang.' USING ERRCODE = '22023';
  END IF;
  IF (
    SELECT count(*)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id=6 AND ip.profile_year=2026
       AND ip.status='published' AND ip.is_active
       AND ip.code=ANY(v_expected_codes)
  ) <> 7 THEN
    RAISE EXCEPTION 'Tujuh profil indikator IGD harus aktif dan published.' USING ERRCODE = '23503';
  END IF;

  -- Validate the entire batch before any insert.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_indicator_values := v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload),'') <> 'object'
       OR coalesce(jsonb_typeof(v_core),'') <> 'object'
       OR coalesce(jsonb_typeof(v_form),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values),'') <> 'object'
       OR coalesce(jsonb_typeof(v_indicator_values),'') <> 'object'
       OR coalesce(jsonb_typeof(v_row->'responses'),'') <> 'array'
       OR jsonb_array_length(v_row->'responses') <> 7
       OR coalesce(jsonb_typeof(v_row->'attributions'),'') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload/response/attribution IGD tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id','') <> '6'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_payload->>'status','') <> 'ready'
       OR coalesce(v_payload->>'review_required','false') <> 'true'
       OR coalesce(v_core->>'unit_name','') <> 'Instalasi Gawat Darurat'
       OR coalesce(v_core->>'room_id','') <> '6'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR coalesce(v_source->>'idempotency_basis','') <> 'sha256_plus_physical_excel_row'
       OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL
       OR coalesce(v_source->>'source_file_sha256','') !~ '^[0-9a-f]{64}$'
       OR coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_warnings','') = ''
       OR jsonb_typeof(v_source->'source_warnings') <> 'array'
       OR coalesce(v_core->>'patient_name','') <> coalesce(v_form->>'Nama Pasien','')
       OR coalesce(v_core->>'medical_record_no','') <> coalesce(v_form->>'No. Rekam Medis','')
       OR v_source IS DISTINCT FROM v_core->'source_import'
       OR v_source IS DISTINCT FROM v_payload->'subject_json'->'source_import' THEN
      RAISE EXCEPTION 'Provenance/identitas payload workbook IGD tidak konsisten.' USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_source_row := (v_source->>'source_excel_row')::integer;
    EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN
      RAISE EXCEPTION 'Nomor baris Excel IGD tidak valid.' USING ERRCODE = '22023';
    END;
    v_hash := v_source->>'source_file_sha256';
    v_key := v_payload->>'subject_key';
    IF v_source_row < 4 OR v_source_row > 25000
       OR v_key <> 'excel-pmkp-igd-2026:' || v_hash || ':row:' || v_source_row THEN
      RAISE EXCEPTION 'Kunci impor IGD tidak cocok dengan hash dan nomor baris fisik Excel.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_form->>'Waktu Masuk','') !~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$'
       OR coalesce(v_payload->>'record_date','') <> left(v_form->>'Waktu Masuk',10)
       OR coalesce(v_core->>'admission_at','') <> v_form->>'Waktu Masuk' THEN
      RAISE EXCEPTION 'Waktu Masuk/record_date IGD tidak konsisten.' USING ERRCODE = '22023';
    END IF;
    BEGIN
      v_admission_at := (v_form->>'Waktu Masuk')::timestamp without time zone;
      v_record_date := (v_payload->>'record_date')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Waktu Masuk IGD tidak valid.' USING ERRCODE = '22007';
    END;
    IF to_char(v_admission_at,'YYYY-MM-DD"T"HH24:MI:SS') <> v_form->>'Waktu Masuk'
       OR v_record_date::text <> left(v_form->>'Waktu Masuk',10)
       OR extract(year FROM v_record_date) <> 2026 THEN
      RAISE EXCEPTION 'Waktu Masuk harus valid pada tahun profil 2026.' USING ERRCODE = '22007';
    END IF;

    IF coalesce(v_source_values ? '6.1',false) IS NOT TRUE
       OR coalesce(v_source_values ? '6.2',false) IS NOT TRUE
       OR coalesce(v_source_values ? '6.3',false) IS NOT TRUE
       OR coalesce(v_source_values ? '6.4',false) IS NOT TRUE
       OR coalesce(v_source_values ? '6.5',false) IS NOT TRUE
       OR coalesce(v_source_values ? '6.6',false) IS NOT TRUE
       OR coalesce(v_source_values ? '6.7',false) IS NOT TRUE THEN
      RAISE EXCEPTION 'Provenance IGD harus mempertahankan seluruh nilai sumber 6.1–6.7.' USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];
    FOR v_response IN SELECT value FROM jsonb_array_elements(v_row->'responses')
    LOOP
      IF coalesce(v_response->>'indicator_id','') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID indikator IGD tidak valid.' USING ERRCODE = '22023';
      END IF;
      v_indicator_id := (v_response->>'indicator_id')::uuid;
      SELECT ip.code, ip.options_json
        INTO v_code, v_options
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id=v_indicator_id
         AND ip.room_id=6 AND ip.profile_year=2026
         AND ip.status='published' AND ip.is_active
         AND ip.code=ANY(v_expected_codes);
      IF v_code IS NULL OR v_indicator_id=ANY(v_seen_ids) OR v_code=ANY(v_seen_codes)
         OR coalesce(jsonb_typeof(v_options),'') <> 'array' THEN
        RAISE EXCEPTION 'ID/kode indikator IGD tidak aktif atau berulang.' USING ERRCODE = '23503';
      END IF;
      v_seen_ids := array_append(v_seen_ids,v_indicator_id);
      v_seen_codes := array_append(v_seen_codes,v_code);

      v_source_text := coalesce(v_source_values->>v_code,'');
      v_response_label := nullif(v_response->>'response_label','');
      v_response_code := nullif(v_response->>'response_code','');
      v_raw_value := v_response->'raw_value';
      v_core_value := v_indicator_values->v_code;
      v_match_status := coalesce(v_raw_value->>'match_status','');
      v_answer := coalesce(v_raw_value->>'answer','');

      IF coalesce(jsonb_typeof(v_raw_value),'') <> 'object'
         OR coalesce(jsonb_typeof(v_core_value),'') <> 'object'
         OR coalesce(v_raw_value->>'source_value','') <> v_source_text
         OR coalesce(v_core_value->>'source_value','') <> v_source_text
         OR v_raw_value->>'code' IS DISTINCT FROM v_response_code
         OR v_core_value->>'code' IS DISTINCT FROM v_response_code
         OR coalesce(v_raw_value->>'answer','') <> coalesce(v_core_value->>'answer','')
         OR coalesce(v_raw_value->>'match_status','') <> coalesce(v_core_value->>'match_status','')
         OR coalesce(v_response->>'review_status','') <> 'pending' THEN
        RAISE EXCEPTION 'Respons/provenance indikator % tidak konsisten.',v_code USING ERRCODE = '22023';
      END IF;

      IF v_source_text = '' THEN
        IF v_response_label IS NOT NULL OR v_response_code IS NOT NULL
           OR nullif(v_response->>'other_text','') IS NOT NULL
           OR v_answer <> '' OR v_match_status <> 'missing' THEN
          RAISE EXCEPTION 'Respons kosong indikator % harus ditandai missing.',v_code USING ERRCODE = '22023';
        END IF;
      ELSIF v_response_code IS NOT NULL THEN
        IF v_response_code !~ '^[1-3]$' OR v_response_label IS NULL
           OR v_match_status <> 'matched' OR v_answer <> v_response_label
           OR nullif(v_response->>'other_text','') IS NOT NULL
           OR lower(regexp_replace(btrim(regexp_replace(v_source_text, '[[:space:]]*[(]code[[:space:]]*[0-9]+[)][[:space:]]*$', '', 'i')), '[[:space:]]+', ' ', 'g'))
              <> lower(regexp_replace(btrim(v_response_label), '[[:space:]]+', ' ', 'g'))
           OR (v_source_text ~* '[(]code[[:space:]]*[0-9]+[)][[:space:]]*$'
               AND substring(v_source_text from '[(]code[[:space:]]*([0-9]+)[)][[:space:]]*$') <> v_response_code)
           OR NOT EXISTS (
             SELECT 1 FROM jsonb_array_elements(v_options) opt
              WHERE opt->>'label'=v_response_label AND opt->>'code'=v_response_code
           ) THEN
          RAISE EXCEPTION 'Pilihan indikator % tidak cocok dengan opsi master aktif.',v_code USING ERRCODE = '23503';
        END IF;
      ELSIF v_response_label IS NOT NULL THEN
        IF v_match_status <> 'needs_review'
           OR coalesce(v_response->>'other_text','') <> v_source_text
           OR v_answer <> v_response_label
           OR lower(regexp_replace(btrim(regexp_replace(v_source_text, '[[:space:]]*[(]code[[:space:]]*[0-9]+[)][[:space:]]*$', '', 'i')), '[[:space:]]+', ' ', 'g'))
              <> lower(regexp_replace(btrim(v_response_label), '[[:space:]]+', ' ', 'g'))
           OR NOT EXISTS (
             SELECT 1 FROM jsonb_array_elements(v_options) opt
              WHERE opt->>'label'=v_response_label
                AND opt->'code'='null'::jsonb
                AND coalesce((opt->>'review_required')::boolean,false)
           ) THEN
          RAISE EXCEPTION 'Opsi indikator % yang memerlukan review tidak cocok dengan master.',v_code USING ERRCODE = '23503';
        END IF;
      ELSE
        IF v_match_status <> 'unmatched'
           OR coalesce(v_response->>'other_text','') <> v_source_text
           OR v_answer <> '' THEN
          RAISE EXCEPTION 'Nilai sumber indikator % yang tidak cocok harus dipertahankan sebagai unmatched.',v_code USING ERRCODE = '22023';
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> 7 OR NOT ('6.1'=ANY(v_seen_codes))
       OR NOT ('6.2'=ANY(v_seen_codes)) OR NOT ('6.3'=ANY(v_seen_codes))
       OR NOT ('6.4'=ANY(v_seen_codes)) OR NOT ('6.5'=ANY(v_seen_codes))
       OR NOT ('6.6'=ANY(v_seen_codes)) OR NOT ('6.7'=ANY(v_seen_codes)) THEN
      RAISE EXCEPTION 'Setiap episode IGD harus memuat tepat satu response untuk kode 6.1–6.7.' USING ERRCODE = '22023';
    END IF;
  END LOOP;

  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_key := v_payload->>'subject_key';
    SELECT qr.id INTO v_record_id
      FROM aureka_quality.quality_records qr
     WHERE qr.room_id=6 AND qr.profile_year=2026 AND qr.subject_key=v_key;
    IF v_record_id IS NOT NULL THEN
      v_skipped := v_skipped + 1;
    ELSE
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

      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions',coalesce(v_row->'attributions','[]'::jsonb)));
      v_record_id := NULL;
        v_imported := v_imported + 1;
      EXCEPTION WHEN unique_violation THEN
        SELECT qr.id INTO v_record_id
          FROM aureka_quality.quality_records qr
         WHERE qr.room_id=6 AND qr.profile_year=2026 AND qr.subject_key=v_key;
        IF v_record_id IS NULL THEN RAISE; END IF;
        v_skipped := v_skipped + 1;
      END;
    END IF;
    v_mappings := v_mappings || jsonb_build_array(jsonb_build_object('subject_key',v_key,'record_id',v_record_id));
  END LOOP;

  RETURN jsonb_build_object('received_count',v_received,'prepared',v_native_rows,'skipped_existing_count',v_skipped, 'existing_mappings', (SELECT coalesce(jsonb_agg(x), '[]'::jsonb) FROM jsonb_array_elements(v_mappings) x WHERE x->>'record_id' IS NOT NULL));
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_igd_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_isolasi_inpatient_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_values jsonb;
  v_responses jsonb;
  v_response jsonb;
  v_map record;
  v_indicator_id uuid;
  v_code text;
  v_subject_key text;
  v_source_row integer;
  v_admission_date date;
  v_discharge_date date;
  v_start_date_text text;
  v_end_date_text text;
  v_source_code smallint;
  v_response_code smallint;
  v_source_cell_count integer;
  v_response_count integer;
  v_option_count integer;
  v_record_id uuid;
  v_seen_codes text[];
  v_seen_ids uuid[];
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['24.1','24.2','24.3','24.4','24.5','24.6','24.8','24.9','24.10'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Rawat Inap Isolasi.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Rawat Inap Isolasi hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=24 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Rawat Inap Isolasi tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch Rawat Inap Isolasi harus berupa array baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor Rawat Inap Isolasi harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
    FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Rawat Inap Isolasi berisi kunci baris Excel kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 24
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY(v_expected_codes)
  ) <> 9 THEN
    RAISE EXCEPTION 'Sembilan profil indikator Rawat Inap Isolasi 24.1–24.6 dan 24.8–24.10 harus aktif dan terbit.' USING ERRCODE = '23503';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 24
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY(ARRAY['24.5','24.6'])
      AND jsonb_typeof(ip.options_json) = 'array'
      AND jsonb_array_length(ip.options_json) > 0
  ) <> 2 THEN
    RAISE EXCEPTION 'Pilihan master Kekosongan Linen 24.5 dan Kekosongan Obat 24.6 harus tersedia.' USING ERRCODE = '23503';
  END IF;

  -- Validate the complete batch before the first write. Invalid source rows are
  -- disclosed by the preview parser and are not sent in this batch.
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
    v_values := v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload),'') <> 'object'
       OR coalesce(jsonb_typeof(v_core),'') <> 'object'
       OR coalesce(jsonb_typeof(v_form),'') <> 'object'
       OR coalesce(jsonb_typeof(v_calc),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source_cells),'') <> 'object'
       OR coalesce(jsonb_typeof(v_values),'') <> 'object'
       OR coalesce(jsonb_typeof(v_responses),'') <> 'array'
       OR coalesce(jsonb_typeof(v_row->'attributions'),'') <> 'array' THEN
      RAISE EXCEPTION 'Struktur payload episode Rawat Inap Isolasi tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Atribusi episode Isolasi tidak diizinkan pada impor workbook.' USING ERRCODE = '22023';
    END IF;

    IF jsonb_array_length(v_responses) > 9 THEN
      RAISE EXCEPTION 'Respons indikator melebihi sembilan indikator Rawat Inap Isolasi.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id','') <> '24'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_payload->>'status','') <> 'ready'
       OR coalesce(v_payload->>'review_required','false') <> 'true'
       OR coalesce(v_payload->>'entered_by','') <> v_user_id::text
       OR v_payload->'subject_json'->'source_import' IS DISTINCT FROM v_source
       OR coalesce(v_core->>'room_id','') <> '24'
       OR coalesce(v_core->>'unit_name','') <> 'Rawat Inap Isolasi'
       OR coalesce(v_core->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_core->>'status','') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status','') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL
       OR coalesce(v_source->>'idempotency_basis','') <> 'room_year_source_excel_row'
       OR coalesce(jsonb_typeof(v_source->'source_warnings'),'') <> 'array' THEN
      RAISE EXCEPTION 'Payload hanya menerima episode Rawat Inap Isolasi 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no','') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber Rawat Inap Isolasi tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    v_subject_key := 'excel-pmkp-rawat-inap-isolasi-2026:row:' || v_source_row::text;

    IF v_source_row < 3 OR v_source_row > 5102
       OR coalesce(v_payload->>'subject_key','') <> v_subject_key
       OR coalesce(v_form->>'No.','') <> coalesce(v_source->>'source_excel_no','') THEN
      RAISE EXCEPTION 'Kunci idempotensi harus memakai nomor baris fisik Excel 3–5102.' USING ERRCODE = '22023';
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'),'') IS NULL
       OR nullif(btrim(v_form->>'No. Rekam Medis'),'') IS NULL
       OR nullif(btrim(v_form->>'Diagnosa Tegak'),'') IS NULL
       OR nullif(btrim(v_form->>'Tanggal Masuk'),'') IS NULL THEN
      RAISE EXCEPTION 'Nama Pasien, No. Rekam Medis, Diagnosa Tegak, dan Tanggal Masuk wajib tersedia (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    v_start_date_text := v_form->>'Tanggal Masuk';
    IF v_start_date_text !~ '^\d{4}-\d{2}-\d{2}$' THEN
      RAISE EXCEPTION 'Tanggal Masuk harus ISO YYYY-MM-DD (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := v_start_date_text::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk tidak valid (baris Excel %).', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> v_start_date_text
       OR extract(year FROM v_admission_date)::integer <> 2026
       OR coalesce(v_payload->>'record_date','') <> v_admission_date::text
       OR coalesce(v_core->>'admission_at','') <> v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk harus konsisten dan berada pada profil 2026 (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    v_end_date_text := nullif(btrim(v_form->>'Tanggal Keluar'),'');
    v_discharge_date := NULL;

    IF v_end_date_text IS NOT NULL THEN
      IF v_end_date_text !~ '^\d{4}-\d{2}-\d{2}$' THEN
        RAISE EXCEPTION 'Tanggal Keluar terisi tetapi bukan ISO YYYY-MM-DD (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;

      BEGIN
        v_discharge_date := v_end_date_text::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        RAISE EXCEPTION 'Tanggal Keluar tidak valid (baris Excel %).', v_source_row USING ERRCODE = '22007';
      END;

      IF v_discharge_date::text <> v_end_date_text
         OR extract(year FROM v_discharge_date)::integer <> 2026
         OR v_discharge_date < v_admission_date
         OR coalesce(v_core->>'discharge_at','') <> v_discharge_date::text THEN
        RAISE EXCEPTION 'Tanggal Keluar harus valid, tidak sebelum Tanggal Masuk, dan konsisten pada profil 2026 (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;

      IF coalesce(v_form->>'Lenght of Stay','') <> (v_discharge_date - v_admission_date)::text
         OR coalesce(v_calc->>'Lenght of Stay','') <> (v_discharge_date - v_admission_date)::text THEN
        RAISE EXCEPTION 'LOS turunan harus sama dengan selisih tanggal sumber (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;
    ELSE
      IF v_core->'discharge_at' IS DISTINCT FROM 'null'::jsonb
         OR v_form->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb
         OR v_calc->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'Episode ongoing harus mempertahankan Tanggal Keluar dan LOS sebagai null (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;
    END IF;

    IF coalesce(v_core->>'patient_name','') <> coalesce(v_form->>'Nama Pasien','')
       OR coalesce(v_core->>'medical_record_no','') <> coalesce(v_form->>'No. Rekam Medis','') THEN
      RAISE EXCEPTION 'Identitas pasien pada core_data tidak konsisten (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_cells)) <> 9 THEN
      RAISE EXCEPTION 'Sembilan sel sumber indikator Rawat Inap Isolasi harus dipertahankan (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    FOR v_map IN
      SELECT * FROM (VALUES
        ('24.8','Visite Spesialis'),
        ('24.10','Validitas Asesmen Keperawatan'),
        ('24.9','Oksigen Transfer IGD'),
        ('24.6','Kekosongan Obat'),
        ('24.5','Kekosongan Linen'),
        ('24.1','Terapi OAT'),
        ('24.2','Sputum/TCM'),
        ('24.3','SITB Pencatatan'),
        ('24.4','Gejala TB Hilang')
      ) AS mapping(code, header)
    LOOP
      IF NOT (v_source_cells ? v_map.code)
         OR coalesce(v_form->>v_map.header,'') <> coalesce(v_source_cells->>v_map.code,'') THEN
        RAISE EXCEPTION 'Sel sumber indikator % tidak konsisten dengan form_fields (baris Excel %).', v_map.header, v_source_row USING ERRCODE = '22023';
      END IF;

      IF nullif(btrim(v_source_cells->>v_map.code),'') IS NOT NULL
         AND (
           NOT (v_source_values ? v_map.code)
           OR coalesce(v_source_values->>v_map.code,'') <> coalesce(v_source_cells->>v_map.code,'')
         ) THEN
        RAISE EXCEPTION 'Nilai sumber indikator % hilang/tidak konsisten (baris Excel %).', v_map.code, v_source_row USING ERRCODE = '22023';
      END IF;

      IF nullif(btrim(v_source_cells->>v_map.code),'') IS NULL
         AND (v_source_values ? v_map.code) THEN
        RAISE EXCEPTION 'Respons indikator % dibuat dari sel sumber kosong (baris Excel %).', v_map.code, v_source_row USING ERRCODE = '22023';
      END IF;
    END LOOP;

    SELECT count(*) INTO v_source_cell_count
    FROM jsonb_each_text(v_source_cells) AS cell(key,value)
    WHERE key = ANY(v_expected_codes)
      AND nullif(btrim(value),'') IS NOT NULL;

    v_response_count := jsonb_array_length(v_responses);
    IF (SELECT count(*) FROM jsonb_object_keys(v_source_values)) <> v_response_count
       OR (SELECT count(*) FROM jsonb_object_keys(v_values)) <> v_response_count
       OR v_source_cell_count <> v_response_count THEN
      RAISE EXCEPTION 'Jumlah sel indikator terisi, source values, indicator values, dan respons tidak sama (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_codes := ARRAY[]::text[];
    v_seen_ids := ARRAY[]::uuid[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id','') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator tidak valid (baris Excel %).', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;

      SELECT ip.code INTO v_code
      FROM aureka_quality.indicator_profiles ip
      WHERE ip.id = v_indicator_id
        AND ip.room_id = 24
        AND ip.profile_year = 2026
        AND ip.is_active = true
        AND ip.status = 'published'
        AND ip.code = ANY(v_expected_codes);

      IF v_code IS NULL
         OR v_code = ANY(v_seen_codes)
         OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator tidak aktif, salah unit/tahun, atau duplikat (baris Excel %).', v_source_row USING ERRCODE = '23503';
      END IF;

      v_seen_codes := array_append(v_seen_codes,v_code);
      v_seen_ids := array_append(v_seen_ids,v_indicator_id);

      IF nullif(btrim(v_response->>'response_label'),'') IS NULL
         OR NOT (
           (v_response->'raw_value'->>'mapping_status' = 'mapped_existing_master'
            AND coalesce(v_response->>'review_status','') = 'not_required'
            AND coalesce(v_response->'raw_value'->>'review_required','') = 'false')
           OR
           (coalesce(v_response->'raw_value'->>'mapping_status','') <> 'mapped_existing_master'
            AND coalesce(v_response->>'review_status','') = 'pending'
            AND coalesce(v_response->'raw_value'->>'review_required','') = 'true')
         )
         OR coalesce(v_response->'raw_value'->>'answer','') <> coalesce(v_response->>'response_label','')
         OR coalesce(v_response->'raw_value'->>'source_value','') <> coalesce(v_source_values->>v_code,'')
         OR v_response->'raw_value'->'code' IS DISTINCT FROM v_response->'response_code'
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code
         OR coalesce(v_response->>'other_text','') <> coalesce(v_source_values->>v_code,'') THEN
        RAISE EXCEPTION 'Nilai sumber, respons, provenance, atau status review indikator % tidak konsisten (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      IF coalesce(v_response->'raw_value'->>'mapping_status','') NOT IN (
        'mapped_pending_classification',
        'mapped_existing_master',
        'not_in_master',
        'ambiguous_master',
        'source_code_conflict'
      ) THEN
        RAISE EXCEPTION 'Status pemetaan indikator % tidak didukung (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      v_response_code := NULL;
      v_source_code := NULL;

      IF nullif(v_response->>'response_code','') IS NOT NULL THEN
        v_response_code := (v_response->>'response_code')::smallint;
        IF v_response_code NOT BETWEEN 1 AND 3 THEN
          RAISE EXCEPTION 'Kode respons indikator % di luar rentang yang diizinkan (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      END IF;

      IF nullif(v_response->'raw_value'->>'source_code','') IS NOT NULL THEN
        IF coalesce(v_response->'raw_value'->>'source_code','') !~ '^[1-3]$' THEN
          RAISE EXCEPTION 'Kode sumber indikator % tidak valid (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
        v_source_code := (v_response->'raw_value'->>'source_code')::smallint;
      END IF;

      IF v_response->'raw_value'->>'mapping_status' = 'mapped_existing_master' THEN
        IF v_response_code IS NULL OR (v_source_code IS NOT NULL AND v_source_code <> v_response_code) THEN
          RAISE EXCEPTION 'Kode sumber tidak cocok dengan pilihan master (baris Excel %).', v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*) INTO v_option_count
        FROM aureka_quality.indicator_profiles ip
        CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
        WHERE ip.id = v_indicator_id
          AND opt->>'label' = v_response->>'response_label'
          AND opt->>'code' = v_response_code::text
          AND opt->'numerator' IS NOT DISTINCT FROM v_response->'raw_value'->'numerator'
          AND opt->'denominator' IS NOT DISTINCT FROM v_response->'raw_value'->'denominator'
          AND jsonb_typeof(opt->'numerator') = 'boolean'
          AND coalesce(opt->>'review_required','false') = 'false';

        IF v_option_count <> 1 THEN
          RAISE EXCEPTION 'Alias indikator % tidak cocok unik dengan pilihan master aktif (baris Excel %).', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      ELSIF v_response->'raw_value'->>'mapping_status' = 'mapped_pending_classification' THEN
        IF (v_source_code IS NOT NULL AND v_response_code IS DISTINCT FROM v_source_code)
           OR v_response->'raw_value'->'numerator' IS DISTINCT FROM 'null'::jsonb
           OR coalesce(v_response->'raw_value'->>'denominator','') <> 'true' THEN
          RAISE EXCEPTION 'Klasifikasi indikator % harus tetap pending tanpa numerator (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*) INTO v_option_count
        FROM aureka_quality.indicator_profiles ip
        CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
        WHERE ip.id = v_indicator_id
          AND opt->>'label' = v_response->>'response_label'
          AND opt->'code' IS NOT DISTINCT FROM v_response->'response_code'
          AND opt->'numerator' = 'null'::jsonb
          AND opt->>'denominator' = 'true'
          AND opt->>'review_required' = 'true';

        IF v_option_count <> 1 THEN
          RAISE EXCEPTION 'Pilihan indikator % yang menunggu klasifikasi tidak cocok unik dengan master (baris Excel %).', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      ELSIF v_response->'raw_value'->>'mapping_status' = 'not_in_master' THEN
        IF v_response_code IS NOT NULL
           OR v_response->'raw_value'->'numerator' IS DISTINCT FROM 'null'::jsonb
           OR coalesce(v_response->'raw_value'->>'denominator','') <> 'true' THEN
          RAISE EXCEPTION 'Nilai not_in_master indikator % tidak boleh diberi kode numerator/denominator (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*) INTO v_option_count
        FROM aureka_quality.indicator_profiles ip
        CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
        WHERE ip.id = v_indicator_id
          AND opt->>'label' = v_response->>'response_label';

        IF v_option_count <> 0 THEN
          RAISE EXCEPTION 'Respons indikator % ditandai not_in_master tetapi label ditemukan pada pilihan master (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      ELSIF v_response->'raw_value'->>'mapping_status' = 'ambiguous_master' THEN
        IF v_response_code IS NOT NULL
           OR v_response->'raw_value'->'numerator' IS DISTINCT FROM 'null'::jsonb
           OR coalesce(v_response->'raw_value'->>'denominator','') <> 'true' THEN
          RAISE EXCEPTION 'Respons ambigu indikator % tidak boleh diberi klasifikasi (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*) INTO v_option_count
        FROM aureka_quality.indicator_profiles ip
        CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
        WHERE ip.id = v_indicator_id
          AND opt->>'label' = v_response->>'response_label';

        IF v_option_count < 2 THEN
          RAISE EXCEPTION 'Respons indikator % ditandai ambigu tanpa dua pilihan master yang cocok (baris Excel %).', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      ELSIF v_response->'raw_value'->>'mapping_status' = 'source_code_conflict' THEN
        IF v_response_code IS NOT NULL
           OR v_source_code IS NULL
           OR v_response->'raw_value'->'numerator' IS DISTINCT FROM 'null'::jsonb
           OR coalesce(v_response->'raw_value'->>'denominator','') <> 'true' THEN
          RAISE EXCEPTION 'Konflik kode indikator % harus tetap tanpa klasifikasi (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*) INTO v_option_count
        FROM aureka_quality.indicator_profiles ip
        CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
        WHERE ip.id = v_indicator_id
          AND opt->>'label' = v_response->>'response_label'
          AND opt->>'code' IS DISTINCT FROM v_source_code::text;

        IF v_option_count < 1 THEN
          RAISE EXCEPTION 'Kode sumber indikator % tidak bertentangan dengan pilihan master (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> v_response_count THEN
      RAISE EXCEPTION 'Jumlah indikator unik dan respons tidak sama (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Every row in the batch has passed validation. Idempotency is keyed by its
  -- physical Excel row, not patient name, MRN, or the workbook's sequence number.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
      FROM aureka_quality.quality_records qr
      WHERE qr.room_id = 24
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
        WHERE qr.room_id = 24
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_isolasi_inpatient_logbook_batch(uuid,jsonb) FROM PUBLIC;
COMMIT;
