-- Transitional exact specialty import contracts. Invoker-only; Rust verifies actor, scope and shared year lock.
-- No production grants or execution. All writes atomic with caller transaction.
BEGIN;
CREATE FUNCTION aureka_private.native_backfill_icu_logbook_bhp_linen_batch(p_actor uuid,p_role text,p_rooms bigint[],p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_user_id uuid := p_actor;
  v_role text := p_role;
  v_row jsonb;
  v_payload jsonb;
  v_core jsonb;
  v_form jsonb;
  v_source jsonb;
  v_source_values jsonb;
  v_source_columns jsonb;
  v_source_column_refs jsonb;
  v_bhp jsonb;
  v_values jsonb;
  v_response jsonb;
  v_profile_id uuid;
  v_record_id uuid;
  v_source_row integer;
  v_subject_key text;
  v_existing_core jsonb;
  v_existing_subject jsonb;
  v_existing_bhp text;
  v_backfilled integer := 0;
  v_preserved integer := 0;
  v_not_found integer := 0;
  v_response_inserted integer := 0;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk memperbarui sumber BHP/Linen ICU.' USING ERRCODE = '28000';
  END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Pembaruan sumber BHP/Linen hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;
  IF NOT (14=ANY(p_rooms)) THEN
    RAISE EXCEPTION 'Akses ke Intensive Care Unit & High Care Unit tidak tersedia.' USING ERRCODE = '42501';
  END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array'
     OR jsonb_array_length(p_rows) < 1 OR jsonb_array_length(p_rows) > 20 THEN
    RAISE EXCEPTION 'Batch backfill BHP/Linen harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  SELECT ip.id INTO v_profile_id
  FROM aureka_quality.indicator_profiles ip
  WHERE ip.room_id = 14 AND ip.profile_year = 2026
    AND ip.code = '14.1' AND ip.is_active = true AND ip.status = 'published'
  ORDER BY ip.version DESC
  LIMIT 1;

  IF v_profile_id IS NULL THEN
    RAISE EXCEPTION 'Profil indikator ICU 14.1 belum aktif dan terbit.' USING ERRCODE = '23503';
  END IF;

  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_source_columns := v_source->'source_indicator_columns';
    v_source_column_refs := v_source->'source_indicator_column_refs';
    v_bhp := v_source->'source_bhp_linen';
    v_values := v_core->'indicator_values';

    IF coalesce(v_payload->>'room_id','') <> '14'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR coalesce(v_source->>'idempotency_basis','') <> 'room_year_source_excel_row'
       OR coalesce(v_source->>'source_mode','') <> 'data_only'
       OR coalesce(v_source->>'source_file_sha256','') !~ '^[a-f0-9]{64}$'
       OR nullif(btrim(v_source->>'source_storage_bucket'),'') IS NOT NULL
       OR nullif(btrim(v_source->>'source_storage_path'),'') IS NOT NULL
       OR coalesce(v_bhp->>'indicator_code','') <> '14.1'
       OR nullif(btrim(v_bhp->>'source_header'),'') IS NULL
       OR nullif(btrim(v_bhp->>'source_value'),'') IS NULL
       OR coalesce(v_source_values->>'14.1','') <> coalesce(v_bhp->>'source_value','')
       OR coalesce(v_source_columns->>'14.1','') <> coalesce(v_bhp->>'source_header','')
       OR coalesce(v_source_column_refs->'14.1'->>'header_text','') <> coalesce(v_bhp->>'source_header','')
       OR coalesce(v_form->>'Kekosongan BHP/Linen','') <> coalesce(v_bhp->>'source_value','')
       OR coalesce(v_values->'14.1'->>'source_value','') <> coalesce(v_bhp->>'source_value','') THEN
      RAISE EXCEPTION 'Sumber BHP/Linen tidak konsisten dengan profil 14.1 atau metadata baris Excel.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5003 THEN
      RAISE EXCEPTION 'Nomor baris sumber Excel ICU tidak valid.' USING ERRCODE = '22023';
    END IF;
    v_subject_key := 'excel-pmkp-icu-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key','') <> v_subject_key THEN
      RAISE EXCEPTION 'Kunci idempotensi tidak sesuai dengan nomor baris Excel.' USING ERRCODE = '22023';
    END IF;

    SELECT item.value INTO v_response
    FROM jsonb_array_elements(coalesce(v_row->'responses','[]'::jsonb)) item(value)
    WHERE item.value->>'indicator_id' = v_profile_id::text;

    IF v_response IS NULL
       OR coalesce(v_response->>'response_label','') <> coalesce(v_values->'14.1'->>'answer','')
       OR v_response->'raw_value' IS DISTINCT FROM v_values->'14.1'
       OR coalesce(v_response->'raw_value'->>'source_value','') <> coalesce(v_bhp->>'source_value','')
       OR coalesce(v_response->'raw_value'->>'mapping_status','') NOT IN ('mapped','master_pending','source_master_conflict','not_in_master','ambiguous_master') THEN
      RAISE EXCEPTION 'Respons 14.1 tidak cocok dengan nilai sumber BHP/Linen.' USING ERRCODE = '22023';
    END IF;

    SELECT qr.id, qr.core_data, qr.subject_json
      INTO v_record_id, v_existing_core, v_existing_subject
    FROM aureka_quality.quality_records qr
    WHERE qr.room_id = 14
      AND qr.profile_year = 2026
      AND qr.measurement_grain = 'patient_episode'
      AND qr.subject_key = v_subject_key
      AND qr.status <> 'archived'
    FOR UPDATE;

    IF v_record_id IS NULL THEN
      v_not_found := v_not_found + 1;
      CONTINUE;
    END IF;

    v_existing_bhp := coalesce(
      nullif(btrim(v_existing_core->'form_fields'->>'Kekosongan BHP/Linen'), ''),
      nullif(btrim(v_existing_core->'form_fields'->>'Kekosongan BHP/Linen (sumber belum dipetakan)'), ''),
      ''
    );

    IF nullif(btrim(v_existing_bhp),'') IS NOT NULL
       OR coalesce(v_existing_core->'indicator_values','{}'::jsonb) ? '14.1'
       OR EXISTS (
         SELECT 1 FROM aureka_quality.quality_record_responses rr
         WHERE rr.record_id = v_record_id AND rr.indicator_id = v_profile_id
       )
       OR (SELECT qr.status FROM aureka_quality.quality_records qr WHERE qr.id = v_record_id) <> 'ready' THEN
      v_preserved := v_preserved + 1;
      CONTINUE;
    END IF;

    UPDATE aureka_quality.quality_records qr
    SET core_data =
      jsonb_set(
        jsonb_set(
          jsonb_set(
            coalesce(qr.core_data,'{}'::jsonb),
            '{form_fields}',
            coalesce(qr.core_data->'form_fields','{}'::jsonb) ||
              jsonb_build_object(
                'Kekosongan BHP/Linen', v_bhp->>'source_value',
                'Kekosongan BHP/Linen (sumber belum dipetakan)', v_bhp->>'source_value'
              ),
            true
          ),
          '{indicator_values}',
          coalesce(qr.core_data->'indicator_values','{}'::jsonb) ||
            jsonb_build_object('14.1', v_values->'14.1'),
          true
        ),
        '{source_import}',
        coalesce(qr.core_data->'source_import','{}'::jsonb) ||
          jsonb_build_object(
            'source_indicator_values',
              coalesce(qr.core_data->'source_import'->'source_indicator_values','{}'::jsonb) ||
                jsonb_build_object('14.1', v_bhp->>'source_value'),
            'source_indicator_columns',
              coalesce(qr.core_data->'source_import'->'source_indicator_columns','{}'::jsonb) ||
                coalesce(v_source_columns,'{}'::jsonb),
            'source_bhp_linen', v_bhp,
            'source_backfill_mode', 'data_only',
            'source_backfill_sha256', v_source->>'source_file_sha256',
            'source_workbook', v_source->>'source_workbook',
            'source_indicator_column_refs',
              coalesce(qr.core_data->'source_import'->'source_indicator_column_refs','{}'::jsonb) ||
                coalesce(v_source_column_refs,'{}'::jsonb),
            'source_bhp_linen_backfill_at', now()
          ),
        true
      ),
      subject_json =
        jsonb_set(
          coalesce(qr.subject_json,'{}'::jsonb),
          '{source_import}',
          coalesce(qr.subject_json->'source_import','{}'::jsonb) ||
            jsonb_build_object(
              'source_indicator_values',
                coalesce(qr.subject_json->'source_import'->'source_indicator_values','{}'::jsonb) ||
                  jsonb_build_object('14.1', v_bhp->>'source_value'),
              'source_indicator_columns',
                coalesce(qr.subject_json->'source_import'->'source_indicator_columns','{}'::jsonb) ||
                  coalesce(v_source_columns,'{}'::jsonb),
              'source_bhp_linen', v_bhp,
              'source_backfill_mode', 'data_only',
              'source_backfill_sha256', v_source->>'source_file_sha256',
              'source_workbook', v_source->>'source_workbook',
              'source_indicator_column_refs',
                coalesce(qr.subject_json->'source_import'->'source_indicator_column_refs','{}'::jsonb) ||
                  coalesce(v_source_column_refs,'{}'::jsonb)
            ),
          true
        ),
      updated_at = now()
    WHERE qr.id = v_record_id;

    INSERT INTO aureka_quality.quality_record_responses (
      record_id, indicator_id, response_label, response_code,
      raw_value, other_text, review_status
    )
    VALUES (
      v_record_id,
      v_profile_id,
      nullif(v_response->>'response_label',''),
      nullif(v_response->>'response_code','')::smallint,
      v_response->'raw_value',
      CASE WHEN coalesce((v_response->'raw_value'->>'review_required')::boolean,false)
        THEN v_bhp->>'source_value' ELSE NULL END,
      coalesce(v_response->>'review_status','pending')
    )
    ON CONFLICT (record_id, indicator_id) DO NOTHING;

    GET DIAGNOSTICS v_response_inserted = ROW_COUNT;
    IF v_response_inserted <> 1 THEN
      RAISE EXCEPTION 'Respons indikator ICU 14.1 sudah ada saat backfill; transaksi dibatalkan agar data tidak tertimpa.' USING ERRCODE = '23505';
    END IF;

    v_backfilled := v_backfilled + 1;
  END LOOP;

  RETURN jsonb_build_object(
    'backfilled_count', v_backfilled,
    'preserved_count', v_preserved,
    'not_found_count', v_not_found
  );
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_backfill_icu_logbook_bhp_linen_batch(uuid,text,bigint[],jsonb) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_import_igd_consultation_audit_batch(p_actor uuid,p_role text,p_rooms bigint[],p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_user_id uuid := p_actor;
  v_role text := p_role;
  v_row jsonb;
  v_received integer;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_source_key text;
  v_hash text;
  v_sheet text;
  v_source_row integer;
  v_month integer;
  v_mrn text;
  v_registration timestamp without time zone;
  v_consultation timestamp without time zone;
  v_linked_id uuid;
  v_linked_key text;
  v_match_status text;
  v_row_count integer;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor audit konsultasi DPJP IGD.' USING ERRCODE = '28000';
  END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Impor audit konsultasi hanya diizinkan bagi role ADMIN atau PMKP.' USING ERRCODE = '42501';
  END IF;
  IF NOT (6=ANY(p_rooms)) THEN
    RAISE EXCEPTION 'Akses ke unit IGD tidak tersedia.' USING ERRCODE = '42501';
  END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch audit konsultasi harus berupa array JSON.' USING ERRCODE = '22023';
  END IF;
  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 500 THEN
    RAISE EXCEPTION 'Jumlah baris per batch audit konsultasi harus 1–500.' USING ERRCODE = '22023';
  END IF;
  IF (
    SELECT count(*) FILTER (WHERE nullif(x.item->>'source_key','') IS NULL)
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) > 0 OR (
    SELECT count(DISTINCT x.item->>'source_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch audit konsultasi memiliki source_key kosong atau berulang.' USING ERRCODE = '22023';
  END IF;

  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_source_key := v_row->>'source_key';
    v_hash := v_row->>'source_file_sha256';
    v_sheet := v_row->>'source_sheet';
    v_mrn := coalesce(v_row->>'medical_record_no','');
    v_linked_id := nullif(v_row->>'linked_quality_record_id','')::uuid;
    v_linked_key := nullif(v_row->>'linked_quality_record_source_key','');
    v_match_status := coalesce(v_row->>'match_status','');

    IF coalesce(v_row->>'profile_year','') <> '2026'
       OR coalesce(v_row->>'source_workbook','') = ''
       OR coalesce(v_hash,'') !~ '^[0-9a-f]{64}$'
       OR coalesce(v_sheet,'') = ''
       OR coalesce(v_match_status,'') NOT IN (
         'matched_unique_linked','matched_unique_unlinked','ambiguous_rm_date',
         'date_mismatch','rm_not_found','missing_mrn','missing_date'
       )
       OR coalesce(jsonb_typeof(v_row->'source_warnings'),'') <> 'array' THEN
      RAISE EXCEPTION 'Metadata sumber atau status pencocokan audit konsultasi tidak valid.' USING ERRCODE = '22023';
    END IF;
    BEGIN
      v_source_row := (v_row->>'source_excel_row')::integer;
      v_month := (v_row->>'source_period_month')::integer;
    EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN
      RAISE EXCEPTION 'Nomor baris/bulan sumber konsultasi tidak valid.' USING ERRCODE = '22023';
    END;
    IF v_source_row < 1 OR v_month NOT BETWEEN 1 AND 12
       OR v_source_key !~ '^igd-consult-2026:[0-9a-f]{64}:[A-Za-z0-9%._-]+:[0-9]+$'
       OR split_part(v_source_key, ':', 2) <> v_hash
       OR split_part(v_source_key, ':', 4) <> v_source_row::text
       OR v_source_row < 1 THEN
      RAISE EXCEPTION 'source_key/bulan/baris audit konsultasi tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF nullif(v_row->>'registration_at','') IS NOT NULL THEN
      IF v_row->>'registration_at' !~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$' THEN
        RAISE EXCEPTION 'Waktu Registrasi hasil parsing tidak valid.' USING ERRCODE = '22007';
      END IF;
      v_registration := (v_row->>'registration_at')::timestamp without time zone;
    ELSE
      v_registration := NULL;
    END IF;
    IF nullif(v_row->>'consultation_at','') IS NOT NULL THEN
      IF v_row->>'consultation_at' !~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$' THEN
        RAISE EXCEPTION 'Waktu Konsultasi hasil parsing tidak valid.' USING ERRCODE = '22007';
      END IF;
      v_consultation := (v_row->>'consultation_at')::timestamp without time zone;
    ELSE
      v_consultation := NULL;
    END IF;

    IF v_linked_id IS NOT NULL THEN
      IF v_match_status <> 'matched_unique_linked'
         OR v_linked_key IS NULL
         OR v_registration IS NULL
         OR NOT EXISTS (
           SELECT 1
             FROM aureka_quality.quality_records qr
            WHERE qr.id=v_linked_id
              AND qr.room_id=6
              AND qr.profile_year=2026
              AND qr.subject_key=v_linked_key
              AND qr.record_date=v_registration::date
              AND coalesce(qr.core_data->'form_fields'->>'No. Rekam Medis','')=v_mrn
         ) THEN
        RAISE EXCEPTION 'Relasi audit konsultasi ke episode IGD tidak valid; RM dan tanggal harus cocok persis.' USING ERRCODE = '23503';
      END IF;
    ELSIF v_match_status = 'matched_unique_linked' THEN
      RAISE EXCEPTION 'Status linked_unique memerlukan ID episode yang valid.' USING ERRCODE = '23503';
    END IF;
    IF v_linked_id IS NULL AND v_match_status='matched_unique_unlinked' AND v_linked_key IS NULL THEN
      RAISE EXCEPTION 'Kandidat kecocokan unik harus menyimpan source_key episode.' USING ERRCODE = '22023';
    END IF;
  END LOOP;

  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    INSERT INTO aureka_quality.igd_consultation_audits (
      profile_year, source_key, source_workbook, source_file_sha256, source_sheet,
      source_excel_row, source_period_month, source_excel_no, patient_name, medical_record_no,
      age, sex, patient_type, requesting_doctor, specialist, nurse,
      registration_at, raw_registration_at, consultation_at, raw_consultation_at,
      reported_elapsed_minutes, raw_reported_elapsed, calculated_elapsed_minutes,
      door_to_decision_source, source_performance_label, source_reason_code, source_reason_other,
      linked_quality_record_id, linked_quality_record_source_key, match_status, match_note,
      source_warnings, source_snapshot, entered_by
    )
    VALUES (
      2026, v_row->>'source_key', v_row->>'source_workbook', v_row->>'source_file_sha256', v_row->>'source_sheet',
      (v_row->>'source_excel_row')::integer, (v_row->>'source_period_month')::smallint,
      nullif(v_row->>'source_excel_no',''), coalesce(v_row->>'patient_name',''), coalesce(v_row->>'medical_record_no',''),
      nullif(v_row->>'age',''), nullif(v_row->>'sex',''), nullif(v_row->>'patient_type',''),
      coalesce(v_row->>'requesting_doctor',''), coalesce(v_row->>'specialist',''), coalesce(v_row->>'nurse',''),
      nullif(v_row->>'registration_at','')::timestamp without time zone, coalesce(v_row->>'raw_registration_at',''),
      nullif(v_row->>'consultation_at','')::timestamp without time zone, coalesce(v_row->>'raw_consultation_at',''),
      nullif(v_row->>'reported_elapsed_minutes','')::numeric, coalesce(v_row->>'raw_reported_elapsed',''),
      nullif(v_row->>'calculated_elapsed_minutes','')::numeric,
      coalesce(v_row->>'door_to_decision_source',''), coalesce(v_row->>'source_performance_label',''),
      coalesce(v_row->>'source_reason_code',''), coalesce(v_row->>'source_reason_other',''),
      nullif(v_row->>'linked_quality_record_id','')::uuid,
      nullif(v_row->>'linked_quality_record_source_key',''), v_row->>'match_status', coalesce(v_row->>'match_note',''),
      coalesce(v_row->'source_warnings','[]'::jsonb), v_row, v_user_id
    )
    ON CONFLICT (source_key) DO NOTHING;

    GET DIAGNOSTICS v_row_count = ROW_COUNT;
    IF v_row_count = 1 THEN v_imported := v_imported + 1;
    ELSE v_skipped := v_skipped + 1;
    END IF;
  END LOOP;

  RETURN jsonb_build_object(
    'received_count',v_received,
    'imported_count',v_imported,
    'skipped_existing_count',v_skipped
  );
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_import_igd_consultation_audit_batch(uuid,text,bigint[],jsonb) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_import_staff_directory_atomic(p_actor uuid,p_role text,p_rooms bigint[],p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
DECLARE n integer; affected integer;
BEGIN
 IF p_actor IS NULL OR p_role IS DISTINCT FROM 'ADMIN' THEN
  RAISE EXCEPTION 'Hanya Super Admin dapat mengimpor direktori.' USING ERRCODE='42501';
 END IF;
 IF p_rows IS NULL OR jsonb_typeof(p_rows)<>'array' THEN RAISE EXCEPTION 'Format impor tidak valid.' USING ERRCODE='22023'; END IF;
 n:=jsonb_array_length(p_rows);
 IF n<1 OR n>5000 OR octet_length(p_rows::text)>12000000 THEN RAISE EXCEPTION 'Impor harus berisi 1–5000 rekam dalam batas ukuran.' USING ERRCODE='22023'; END IF;
 PERFORM pg_advisory_xact_lock(6592026);
 IF EXISTS(SELECT 1 FROM jsonb_to_recordset(p_rows) AS x(id uuid,employee_code text,display_name text,normalized_name text,profession_group text,source_year integer,directory_status text)
 WHERE id IS NULL OR nullif(btrim(employee_code),'') IS NULL OR nullif(btrim(display_name),'') IS NULL OR nullif(btrim(normalized_name),'') IS NULL OR nullif(btrim(profession_group),'') IS NULL OR directory_status IS NULL OR directory_status NOT IN ('available','needs_review','inactive') OR source_year NOT BETWEEN 1900 AND 2200)
 THEN RAISE EXCEPTION 'Identitas, status, atau tahun sumber tidak valid.' USING ERRCODE='22023'; END IF;
 IF (SELECT count(DISTINCT id) FROM jsonb_to_recordset(p_rows) AS x(id uuid))<>n OR (SELECT count(DISTINCT btrim(employee_code)) FROM jsonb_to_recordset(p_rows) AS x(employee_code text))<>n THEN RAISE EXCEPTION 'ID atau kode ganda dalam CSV.' USING ERRCODE='23505'; END IF;
 IF EXISTS(SELECT 1 FROM jsonb_to_recordset(p_rows) AS x(id uuid,employee_code text) JOIN aureka_quality.staff_directory d ON d.id=x.id WHERE d.employee_code<>btrim(x.employee_code)) THEN RAISE EXCEPTION 'ID sudah dimiliki kode AUREKA lain. Periksa identitas sumber.' USING ERRCODE='23505'; END IF;
 INSERT INTO aureka_quality.staff_directory(id,employee_code,display_name,normalized_name,name_prefix,credentials,profession_group,position_title,source_unit,staff_group,source_sheet,source_year,directory_status,review_note,created_by,updated_by)
 SELECT x.id,btrim(x.employee_code),btrim(x.display_name),lower(btrim(x.normalized_name)),coalesce(x.name_prefix,''),coalesce(x.credentials,''),btrim(x.profession_group),coalesce(x.position_title,''),coalesce(x.source_unit,''),coalesce(x.staff_group,''),coalesce(x.source_sheet,''),x.source_year,x.directory_status,coalesce(x.review_note,''),p_actor,p_actor
 FROM jsonb_to_recordset(p_rows) AS x(id uuid,employee_code text,display_name text,normalized_name text,name_prefix text,credentials text,profession_group text,position_title text,source_unit text,staff_group text,source_sheet text,source_year integer,directory_status text,review_note text)
 ON CONFLICT(employee_code) DO UPDATE SET display_name=excluded.display_name,normalized_name=excluded.normalized_name,name_prefix=excluded.name_prefix,credentials=excluded.credentials,profession_group=excluded.profession_group,position_title=excluded.position_title,source_unit=excluded.source_unit,staff_group=excluded.staff_group,source_sheet=excluded.source_sheet,source_year=excluded.source_year,directory_status=excluded.directory_status,review_note=excluded.review_note,updated_by=p_actor;
 GET DIAGNOSTICS affected=ROW_COUNT;
 IF affected<>n THEN RAISE EXCEPTION 'Jumlah impor tidak sesuai; seluruh perubahan dibatalkan.'; END IF;
 RETURN jsonb_build_object('processed',affected);
END $function$
;
REVOKE ALL ON FUNCTION aureka_private.native_import_staff_directory_atomic(uuid,text,bigint[],jsonb) FROM PUBLIC;
COMMIT;
