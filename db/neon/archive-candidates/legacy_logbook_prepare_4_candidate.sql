-- Transitional read-only preparation candidates, derived from live source catalog.
-- No source data; no Supabase auth/RPC dependency; do not grant PUBLIC access.
-- Rust owns session checks, locking and all writes. STABLE functions cannot write.
BEGIN;
-- Apply part 1 before this file for shared helper.
CREATE FUNCTION aureka_quality.native_prepare_quality_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO 'pg_catalog'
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
  v_key text;
  v_source_row integer;
  v_record_id uuid;
  v_received integer;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_imported_ids jsonb := '[]'::jsonb;
  v_indicator_id uuid;
  v_expected_codes text[] := ARRAY['1.1','1.2'];
  v_code text;
  v_seen_ids uuid[];
  v_complaint_ts timestamp without time zone;
  v_followup_ts timestamp without time zone;
  v_duration numeric;
  v_source_filename text;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor logbook mutu.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook hanya diizinkan bagi role ADMIN atau PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=1 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Informasi dan Pengaduan tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 500 THEN
    RAISE EXCEPTION 'Jumlah baris per batch harus antara 1 dan 500.' USING ERRCODE = '22023';
  END IF;

  IF (SELECT count(DISTINCT x.item->'payload'->>'subject_key')
        FROM jsonb_array_elements(p_rows) AS x(item)) <> v_received THEN
    RAISE EXCEPTION 'Batch berisi kunci baris Excel yang kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (SELECT count(*)
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.room_id = 1
         AND ip.profile_year = 2026
         AND ip.is_active
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes)) <> 2 THEN
    RAISE EXCEPTION 'Master indikator 1.1 dan 1.2 harus aktif dan terbit sebelum impor.' USING ERRCODE = '23503';
  END IF;

  -- Validate every row before performing the first write.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_attributions := coalesce(v_row->'attributions', '[]'::jsonb);

    IF coalesce(jsonb_typeof(v_payload),'') <> 'object'
       OR coalesce(jsonb_typeof(v_responses),'') <> 'array'
       OR jsonb_array_length(v_responses) <> 2
       OR coalesce(jsonb_typeof(v_attributions),'') <> 'array'
       OR jsonb_array_length(v_attributions) <> 0 THEN
      RAISE EXCEPTION 'Bentuk payload, respons indikator, atau atribusi tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id','') <> '1'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'event'
       OR coalesce(v_payload->>'status','') <> 'ready'
       OR coalesce(v_payload->>'review_required','false') <> 'true' THEN
      RAISE EXCEPTION 'Batch hanya menerima catatan event profil 2026 yang memerlukan peninjauan.' USING ERRCODE = '22023';
    END IF;

    v_key := v_payload->>'subject_key';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';

    IF v_key IS NULL
       OR v_key !~ '^excel-pmkp-informasi-pengaduan-2026:row:[0-9]+$'
       OR coalesce(jsonb_typeof(v_core),'') <> 'object'
       OR coalesce(jsonb_typeof(v_form),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source),'') <> 'object'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$'
       OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL THEN
      RAISE EXCEPTION 'Identitas sumber workbook/logbook tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5003
       OR v_key <> 'excel-pmkp-informasi-pengaduan-2026:row:' || v_source_row
       OR coalesce((v_source->>'source_excel_no')::integer, -1) <> v_source_row - 2 THEN
      RAISE EXCEPTION 'Nomor baris Excel tidak konsisten dengan kunci impor.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_form->>'Tanggal Aduan','') !~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$'
       OR coalesce(v_form->>'Tanggal Tindak Lanjut','') !~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$'
       OR coalesce(v_core->>'admission_at','') <> coalesce(v_form->>'Tanggal Aduan','')
       OR coalesce(v_payload->>'record_date','') !~ '^\d{4}-\d{2}-\d{2}$' THEN
      RAISE EXCEPTION 'Format tanggal/waktu atau tanggal aduan tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_complaint_ts := (v_form->>'Tanggal Aduan')::timestamp without time zone;
      v_followup_ts := (v_form->>'Tanggal Tindak Lanjut')::timestamp without time zone;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal/waktu tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF (v_payload->>'record_date')::date <> v_complaint_ts::date
       OR coalesce((v_source->>'allow_cross_year')::boolean, false) <> (extract(year FROM v_complaint_ts)::integer <> 2026) THEN
      RAISE EXCEPTION 'Tanggal pencatatan atau penanda lintas tahun tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_core->>'unit_name','') <> 'Informasi dan Pengaduan'
       OR coalesce(v_core->>'patient_name','') <> coalesce(v_form->>'Nama Pasien','')
       OR coalesce(v_core->>'medical_record_no','') <> coalesce(v_form->>'No. Rekam Medis','')
       OR coalesce(v_core->>'room_id','') <> '1' THEN
      RAISE EXCEPTION 'Identitas pasien atau unit berbeda antara data inti dan formulir pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'),'') IS NULL
       OR nullif(btrim(v_form->>'No. Rekam Medis'),'') IS NULL
       OR nullif(btrim(v_form->>'Unit Pelayanan'),'') IS NULL
       OR nullif(btrim(v_form->>'Level Masalah'),'') IS NULL
       OR nullif(btrim(v_form->>'Sumber Aduan'),'') IS NULL
       OR nullif(btrim(v_form->>'Status Aduan'),'') IS NULL
       OR nullif(btrim(v_form->>'Kronologis Ringkas'),'') IS NULL
       OR nullif(btrim(v_form->>'Rencana Tindak Lanjut'),'') IS NULL
       OR nullif(btrim(v_form->>'Penyelesaian Aduan di Meja Informasi'),'') IS NULL THEN
      RAISE EXCEPTION 'Ada kolom wajib logbook kosong pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_form->>'Level Masalah','') NOT IN ('Ringan','Sedang','Berat')
       OR coalesce(v_form->>'Sumber Aduan','') NOT IN (
         'Aduan Langsung Tatap Muka',
         'Contact Person Pengaduan',
         'Instansi Lain (Misal: Kantor BPJS)',
         'Sosial Media (FB, IG, dll)',
         'Website Rumah Sakit',
         'Sumber Lainnya'
       )
       OR coalesce(v_form->>'Status Aduan','') NOT IN (
         'Aduan Tidak Selesai Ditindaklanjuti',
         'Aduan Selesai Dengan Klarifikasi Dari Manajemen',
         'Aduan Selesai Dengan Proses Pengadaan',
         'Aduan Selesai Dengan Penegakan Aturan',
         'Aduan Selesai Dengan Mediasi Manajemen',
         'Pengaduan selesai dengan ditindaklanjuti manajemen  melalui aplikasi simponi',
         'Pengaduan selesai dengan ditindaklanjuti manajemen ',
         'Pengaduan selesai dengan ditindaklanjuti manajemen  melalui tatapmuka dengan keluarga pasien',
         'Sudah ditindak lanjut ke bidang terkait , pasien di edukasi mengenai penggunaan aplikasi simponi.'
       ) THEN
      RAISE EXCEPTION 'Nilai level masalah, sumber, atau status aduan bukan pilihan yang diizinkan pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      v_code := NULL;
      v_indicator_id := NULL;
      SELECT ip.code, ip.id
        INTO v_code, v_indicator_id
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = nullif(v_response->>'indicator_id','')::uuid
         AND ip.room_id = 1
         AND ip.profile_year = 2026
         AND ip.is_active
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL OR v_indicator_id IS NULL OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'ID indikator tidak valid atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
      END IF;
      v_seen_ids := array_append(v_seen_ids, v_indicator_id);

      IF coalesce(v_response->>'response_code','') <> '1'
         OR nullif(v_response->>'response_label','') IS NULL THEN
        RAISE EXCEPTION 'Respons indikator baris Excel % belum sesuai master pilihan.', v_source_row USING ERRCODE = '22023';
      END IF;

      IF (v_code = '1.1' AND v_response->>'response_label' <> 'Respon Tepat Waktu (Sesuai Grading Merah/Kuning/Hijau)')
         OR (v_code = '1.2' AND v_response->>'response_label' <> 'Pasien Mengerti (Verifikasi pemahaman/Teach-back berhasil)') THEN
        RAISE EXCEPTION 'Pilihan respons tidak sesuai indikator % pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      IF NOT EXISTS (
        SELECT 1
          FROM aureka_quality.indicator_profiles ip
          CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
         WHERE ip.id = v_indicator_id
           AND opt->>'label' = v_response->>'response_label'
           AND opt->>'code' = v_response->>'response_code'
      ) THEN
        RAISE EXCEPTION 'Pilihan respons tidak ditemukan pada opsi terbit indikator %.', v_code USING ERRCODE = '23503';
      END IF;
    END LOOP;

    IF cardinality(v_seen_ids) <> 2
       OR NOT EXISTS (SELECT 1 FROM aureka_quality.indicator_profiles ip WHERE ip.id = ANY(v_seen_ids) AND ip.code = '1.1')
       OR NOT EXISTS (SELECT 1 FROM aureka_quality.indicator_profiles ip WHERE ip.id = ANY(v_seen_ids) AND ip.code = '1.2') THEN
      RAISE EXCEPTION 'Setiap baris harus memiliki respons untuk indikator 1.1 dan 1.2.' USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Make the duration engine server-authoritative, matching Excel (end - start) + 1.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_key := v_payload->>'subject_key';

    v_complaint_ts := (v_form->>'Tanggal Aduan')::timestamp without time zone;
    v_followup_ts := (v_form->>'Tanggal Tindak Lanjut')::timestamp without time zone;
    v_duration := extract(epoch FROM (v_followup_ts - v_complaint_ts)) / 86400.0 + 1;

    v_core := jsonb_set(
      v_core,
      '{calculated_fields}',
      coalesce(v_core->'calculated_fields','{}'::jsonb) ||
        jsonb_build_object('Lamanya Tindak Lanjut', v_duration),
      true
    );
    v_payload := jsonb_set(v_payload, '{core_data}', v_core, true);

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 1
         AND qr.profile_year = 2026
         AND qr.subject_key = v_key
    ) THEN
      v_skipped := v_skipped + 1;
      CONTINUE;
    END IF;

    v_responses := v_row->'responses';
    v_attributions := coalesce(v_row->'attributions', '[]'::jsonb);

    BEGIN
      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_responses,'attributions',v_attributions));
      v_record_id := NULL;
      v_imported := v_imported + 1;
      v_imported_ids := v_imported_ids || jsonb_build_array(
        jsonb_build_object('subject_key', v_key, 'record_id', v_record_id)
      );
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (
        SELECT 1 FROM aureka_quality.quality_records qr
         WHERE qr.room_id = 1 AND qr.profile_year = 2026 AND qr.subject_key = v_key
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_quality_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_saraf_inpatient_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_expected_codes text[] := ARRAY['26.1','26.2','26.3','26.4','26.5','26.6','26.7','26.8','26.9','26.10','26.11','26.12','26.13','26.14','26.15','26.16'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Rawat Inap Saraf.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Rawat Inap Saraf hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=26 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Rawat Inap Saraf tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch Rawat Inap Saraf harus berupa array baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor Rawat Inap Saraf harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
    FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Rawat Inap Saraf berisi kunci baris Excel kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 26
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY(v_expected_codes)
  ) <> 16 THEN
    RAISE EXCEPTION 'Enam belas profil indikator Rawat Inap Saraf 26.1–26.16 harus aktif dan terbit.' USING ERRCODE = '23503';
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
      RAISE EXCEPTION 'Struktur payload episode Rawat Inap Saraf tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Atribusi episode Saraf tidak diizinkan pada impor workbook.' USING ERRCODE = '22023';
    END IF;

    IF jsonb_array_length(v_responses) > 16 THEN
      RAISE EXCEPTION 'Respons indikator melebihi enam belas indikator Rawat Inap Saraf.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id','') <> '26'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_payload->>'status','') <> 'ready'
       OR coalesce(v_payload->>'review_required','false') <> 'true'
       OR coalesce(v_payload->>'entered_by','') <> v_user_id::text
       OR v_payload->'subject_json'->'source_import' IS DISTINCT FROM v_source
       OR coalesce(v_core->>'room_id','') <> '26'
       OR coalesce(v_core->>'unit_name','') <> 'Rawat Inap Saraf'
       OR coalesce(v_core->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_core->>'status','') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status','') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL
       OR coalesce(v_source->>'idempotency_basis','') <> 'room_year_source_excel_row'
       OR coalesce(jsonb_typeof(v_source->'source_warnings'),'') <> 'array' THEN
      RAISE EXCEPTION 'Payload hanya menerima episode Rawat Inap Saraf 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$'
       OR (nullif(btrim(v_source->>'source_excel_no'),'') IS NOT NULL
           AND btrim(v_source->>'source_excel_no') !~ '^[0-9]+$') THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber Rawat Inap Saraf tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    v_subject_key := 'excel-pmkp-rawat-inap-saraf-2026:row:' || v_source_row::text;

    IF v_source_row < 3 OR v_source_row > 5102
       OR coalesce(v_payload->>'subject_key','') <> v_subject_key
       OR nullif(btrim(v_form->>'No.'),'') IS DISTINCT FROM nullif(btrim(v_source->>'source_excel_no'),'') THEN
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

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_cells)) <> 16 THEN
      RAISE EXCEPTION 'Sembilan sel sumber indikator Rawat Inap Saraf harus dipertahankan (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    FOR v_map IN
      SELECT * FROM (VALUES
        ('26.7','Visite Spesialis'),
        ('26.16','Validitas Asesmen Keperawatan'),
        ('26.6','Transfer IGD'),
        ('26.4','Kekosongan Linen'),
        ('26.5','Kekosongan Obat'),
        ('26.1','(STEMI) EKG di IGD'),
        ('26.2','(STEMI) Killip Stratifikasi2'),
        ('26.3','(STEMI) Door-to-Balloon ≤90 Menit'),
        ('26.15','(STEMI) Revaskularisasi'),
        ('26.8','(STEMI) LOS <5 Hari'),
        ('26.14','(STEMI) Survival RS'),
        ('26.10','(SNH) rTPA <4,5h'),
        ('26.11','(SNH) CT Scan ≤30’'),
        ('26.12','(SNH) Antiplatelet/Antikoagulan'),
        ('26.13','(SNH) Pulang Hidup'),
        ('26.9','(SNH) LOS <7')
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
        AND ip.room_id = 26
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
         OR coalesce(v_response->'raw_value'->>'answer','') <> coalesce(v_response->>'response_label','')
         OR coalesce(v_response->'raw_value'->>'source_value','') <> coalesce(v_source_values->>v_code,'')
         OR v_response->'raw_value'->'code' IS DISTINCT FROM v_response->'response_code'
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code
         OR coalesce(v_response->>'other_text','') <> coalesce(v_source_values->>v_code,'') THEN
        RAISE EXCEPTION 'Nilai sumber, respons, provenance, atau status review indikator % tidak konsisten (baris Excel %).', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      PERFORM aureka_quality.native_prepare_assert_workbook_response(v_indicator_id,v_response);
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
      WHERE qr.room_id = 26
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
        WHERE qr.room_id = 26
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_saraf_inpatient_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_surgical_inpatient_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_source_row integer;
  v_admission_date date;
  v_discharge_date date;
  v_subject_key text;
  v_response_code smallint;
  v_source_code smallint;
  v_option jsonb;
  v_option_count integer;
  v_record_id uuid;
  v_seen_codes text[];
  v_seen_ids uuid[];
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['23.1','23.2','23.3','23.4','23.5','23.6','23.7'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Rawat Inap Bedah.' USING ERRCODE = '28000';
  END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Rawat Inap Bedah hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;
  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=23 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Rawat Inap Bedah tidak tersedia.' USING ERRCODE = '42501';
  END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor Rawat Inap Bedah harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor Rawat Inap Bedah harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;
  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
    FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Rawat Inap Bedah berisi kunci baris Excel kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;
  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 23
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY(v_expected_codes)
      AND jsonb_typeof(ip.options_json) = 'array'
      AND jsonb_array_length(ip.options_json) > 0
  ) <> 7 THEN
    RAISE EXCEPTION 'Tujuh master indikator Rawat Inap Bedah 23.1–23.7 harus aktif dan memiliki pilihan sumber.' USING ERRCODE = '23503';
  END IF;

  -- Validate all episodes in this batch before inserting the first one.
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
       OR jsonb_array_length(v_responses) > 7
       OR coalesce(jsonb_typeof(v_row->'attributions'),'') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload Rawat Inap Bedah tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id','') <> '23'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_payload->>'status','') <> 'ready'
       OR coalesce(v_payload->>'review_required','false') <> 'true'
       OR coalesce(v_core->>'room_id','') <> '23'
       OR coalesce(v_core->>'unit_name','') <> 'Rawat Inap Bedah'
       OR coalesce(v_core->>'measurement_grain','') <> 'patient_episode'
       OR coalesce(v_core->>'status','') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status','') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL THEN
      RAISE EXCEPTION 'Payload hanya menerima episode Rawat Inap Bedah 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no','') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber Rawat Inap Bedah tidak valid.' USING ERRCODE = '22023';
    END IF;
    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5002 THEN
      RAISE EXCEPTION 'Nomor baris Excel harus berada pada rentang 3–5002.' USING ERRCODE = '22023';
    END IF;
    v_subject_key := 'excel-pmkp-rawat-inap-bedah-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key','') <> v_subject_key
       OR coalesce(v_source->>'idempotency_basis','') <> 'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi harus menggunakan nomor baris Excel fisik.' USING ERRCODE = '22023';
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'),'') IS NULL
       OR nullif(btrim(v_form->>'No. Rekam Medis'),'') IS NULL
       OR nullif(btrim(v_form->>'Tanggal Masuk'),'') IS NULL
       OR nullif(btrim(v_form->>'Tanggal Keluar'),'') IS NULL
       OR nullif(btrim(v_form->>'Diagnosa Tegak'),'') IS NULL THEN
      RAISE EXCEPTION 'Nama Pasien, No. Rekam Medis, Tanggal Masuk, Tanggal Keluar, dan Diagnosa Tegak wajib tersedia pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := (v_form->>'Tanggal Masuk')::date;
      v_discharge_date := (v_form->>'Tanggal Keluar')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk/Tanggal Keluar tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> coalesce(v_form->>'Tanggal Masuk','')
       OR extract(year FROM v_admission_date)::integer <> 2026
       OR v_discharge_date::text <> coalesce(v_form->>'Tanggal Keluar','')
       OR extract(year FROM v_discharge_date)::integer <> 2026
       OR v_discharge_date < v_admission_date
       OR coalesce(v_core->>'admission_at','') <> v_admission_date::text
       OR coalesce(v_core->>'discharge_at','') <> v_discharge_date::text
       OR coalesce(v_payload->>'record_date','') <> v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal masuk/keluar harus konsisten, berurutan, dan berada pada profil 2026 (baris Excel %).', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_core->>'patient_name','') <> coalesce(v_form->>'Nama Pasien','')
       OR coalesce(v_core->>'medical_record_no','') <> coalesce(v_form->>'No. Rekam Medis','') THEN
      RAISE EXCEPTION 'Identitas pasien pada core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_form->>'Lenght of Stay','') !~ '^[0-9]+$'
       OR coalesce(v_calc->>'Lenght of Stay','') <> (v_discharge_date - v_admission_date)::text
       OR coalesce(v_form->>'Lenght of Stay','') <> (v_discharge_date - v_admission_date)::text THEN
      RAISE EXCEPTION 'LOS turunan harus sama dengan selisih Tanggal Masuk dan Tanggal Keluar pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_cells)) <> 7 THEN
      RAISE EXCEPTION 'Tujuh kolom sumber indikator Rawat Inap Bedah harus dipertahankan pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    FOR v_map IN
      SELECT * FROM (VALUES
        ('23.1','Batal Operasi'),
        ('23.2','Kekosongan Linen'),
        ('23.3','Kekosongan Obat'),
        ('23.4','Transfer IGD'),
        ('23.5','Visite Spesialis'),
        ('23.6','Nyeri Terkontrol'),
        ('23.7','Validitas Asesmen Keperawatan')
      ) AS mapping(code, header)
    LOOP
      IF NOT (v_source_cells ? v_map.code)
         OR coalesce(v_form->>v_map.header,'') <> coalesce(v_source_cells->>v_map.code,'') THEN
        RAISE EXCEPTION 'Kolom sumber % tidak konsisten dengan form_fields pada baris Excel %.', v_map.header, v_source_row USING ERRCODE = '22023';
      END IF;
      IF coalesce(v_source_cells->>v_map.code,'') <> '' AND NOT (v_source_values ? v_map.code) THEN
        RAISE EXCEPTION 'Respons indikator % hilang meskipun sel sumber terisi pada baris Excel %.', v_map.code, v_source_row USING ERRCODE = '22023';
      END IF;
      IF coalesce(v_source_cells->>v_map.code,'') = '' AND (v_source_values ? v_map.code) AND v_map.code <> '23.3' THEN
        RAISE EXCEPTION 'Respons indikator % tidak boleh dibuat dari sel sumber kosong pada baris Excel %.', v_map.code, v_source_row USING ERRCODE = '22023';
      END IF;
    END LOOP;

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_values)) <> jsonb_array_length(v_responses)
       OR (SELECT count(*) FROM jsonb_object_keys(v_values)) <> jsonb_array_length(v_responses)
       OR ((SELECT count(*) FROM jsonb_each_text(v_source_cells) AS cell(key,value)
            WHERE key <> '23.3' AND nullif(btrim(value),'') IS NOT NULL) + 1) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Jumlah sel indikator terisi, source values, nilai inti, dan respons tidak sama pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_codes := ARRAY[]::text[];
    v_seen_ids := ARRAY[]::uuid[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id','') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator Rawat Inap Bedah tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;
      SELECT ip.code INTO v_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 23
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY(v_expected_codes);

      IF v_code IS NULL OR v_code = ANY(v_seen_codes) OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator tidak aktif, salah unit/tahun, atau duplikat pada baris Excel %.', v_source_row USING ERRCODE = '23503';
      END IF;
      v_seen_codes := array_append(v_seen_codes,v_code);
      v_seen_ids := array_append(v_seen_ids,v_indicator_id);

      IF nullif(v_response->>'response_label','') IS NULL
         OR coalesce(v_source_values->>v_code,'') = ''
         OR coalesce(v_response->'raw_value'->>'source_value','') <> coalesce(v_source_values->>v_code,'')
         OR coalesce(v_response->'raw_value'->>'answer','') <> coalesce(v_response->>'response_label','')
         OR coalesce(v_values->v_code->>'source_value','') <> coalesce(v_source_values->>v_code,'')
         OR coalesce(v_values->v_code->>'answer','') <> coalesce(v_response->>'response_label','')
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code
         OR coalesce(v_response->>'other_text','')<>coalesce(v_source_values->>v_code,'') THEN
        RAISE EXCEPTION 'Nilai sumber/inti/respons indikator % tidak konsisten atau belum pending pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      PERFORM aureka_quality.native_prepare_assert_workbook_response(v_indicator_id,v_response);
    END LOOP;

    IF cardinality(v_seen_codes) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Kode indikator Rawat Inap Bedah berulang pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- All rows passed validation; only then write this batch.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1 FROM aureka_quality.quality_records qr
       WHERE qr.room_id=23 AND qr.profile_year=2026
         AND qr.measurement_grain='patient_episode'
         AND qr.subject_key=v_subject_key AND qr.status<>'archived'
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
        SELECT 1 FROM aureka_quality.quality_records qr
         WHERE qr.room_id=23 AND qr.profile_year=2026
           AND qr.measurement_grain='patient_episode'
           AND qr.subject_key=v_subject_key AND qr.status<>'archived'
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_surgical_inpatient_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_timkordik_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER

 SET search_path TO 'pg_catalog'
AS $function$
DECLARE
  v_native_rows jsonb := '[]'::jsonb;
  v_user_id uuid := p_actor;
  v_role text := (SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=p_actor AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL);
  v_row jsonb;
  v_payload jsonb;
  v_responses jsonb;
  v_core jsonb;
  v_form jsonb;
  v_source jsonb;
  v_response jsonb;
  v_raw jsonb;
  v_option jsonb;
  v_allowed jsonb := '{
    "30.1": [
      {"label":"Administrasi Lengkap (Awal hingga Akhir)","code":1},
      {"label":"Tidak Lengkap (Menunggu proses MOU/Legal Institusi - Faktor Eksternal)","code":2},
      {"label":"Tidak Lengkap (Hasil Skrining Kesehatan/Serologi terlambat keluar dari Lab)","code":2},
      {"label":"Tidak Lengkap (Mahasiswa belum bayar biaya praktek/Lupa setor berkas)","code":3},
      {"label":"Tidak Lengkap (Logbook/Target kompetensi tidak diisi)","code":3}
    ],
    "30.2": [
      {"label":"Atribut Selalu Lengkap & Sesuai Standar RS","code":1},
      {"label":"Tidak Lengkap (Ada Atribut Rusak/Hilang dan sedang dalam proses penggantian)","code":2},
      {"label":"Tidak Lengkap (Pernah Lupa bawa Name Tag/Jas)","code":3},
      {"label":"Salah Kostum (Pernah Pakai Jeans/Kaos Oblong/Sandal/Rambut Gondrong tidak rapi)","code":3}
    ],
    "30.3": [
      {"label":"Selalu Hadir Tepat Waktu (100% atau sesuai toleransi RS)","code":1},
      {"label":"Pernah Terlambat/Absen (Sakit dengan Surat Dokter/Izin Duka)","code":2},
      {"label":"Pernah Terlambat/Absen (Tugas Institusi Pendidikan/Ujian Kampus - Ada Surat Tugas)","code":2},
      {"label":"Pernah Terlambat/Absen (Tanpa Keterangan/Alpha)","code":3},
      {"label":"Sering Terlambat (Indisipliner berulang)","code":3}
    ],
    "30.4": [
      {"label":"Perilaku Baik / Tidak ada catatan pelanggaran selama praktek","code":1},
      {"label":"Perilaku Cukup (Ada pelanggaran minor/Sudah dibina lisan)","code":1},
      {"label":"Perilaku Kurang (Pelanggaran Sedang: Tidak sopan/Konflik rekan - SP 1/2)","code":3},
      {"label":"Perilaku Buruk (Pelanggaran Berat: Etik/Patient Safety/Asusila - Ditarik/Tidak Lulus)","code":3}
    ],
    "30.5": [
      {"label":"Laporan Selesai Tepat Waktu","code":1},
      {"label":"Laporan Terlambat (Menunggu tanda tangan Konsulen/Pembimbing yang cuti/sibuk)","code":2},
      {"label":"Laporan Terlambat (Mahasiswa Sakit/Izin resmi menjelang deadline)","code":2},
      {"label":"Laporan Terlambat (Kelalaian Mahasiswa/Manajemen waktu buruk)","code":3},
      {"label":"Tidak Mengumpulkan Laporan","code":3}
    ]
  }'::jsonb;
  v_indicator_id uuid;
  v_record_id uuid;
  v_key text;
  v_source_row integer;
  v_code text;
  v_label text;
  v_source_value text;
  v_field_key text;
  v_response_code integer;
  v_start_date date;
  v_end_date date;
  v_seen_ids uuid[];
  v_seen_codes text[];
  v_received integer;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_imported_ids jsonb := '[]'::jsonb;
  v_expected_codes text[] := ARRAY['30.1','30.2','30.3','30.4','30.5'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor logbook Tim Koordinasi Pendidikan.'
      USING ERRCODE = '28000';
  END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Timkordik hanya diizinkan bagi role ADMIN atau PMKP.'
      USING ERRCODE = '42501';
  END IF;
  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=30 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit Tim Koordinasi Pendidikan tidak tersedia.'
      USING ERRCODE = '42501';
  END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor harus berupa daftar baris yang valid.'
      USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 50 THEN
    RAISE EXCEPTION 'Jumlah baris per batch harus antara 1 dan 50.'
      USING ERRCODE = '22023';
  END IF;
  IF (SELECT count(DISTINCT item->'payload'->>'subject_key')
        FROM jsonb_array_elements(p_rows) AS rows(item)) <> v_received THEN
    RAISE EXCEPTION 'Kunci sumber mahasiswa kosong atau berulang di dalam batch.'
      USING ERRCODE = '22023';
  END IF;
  IF (SELECT count(DISTINCT item->'payload'->'core_data'->'form_fields'->>'No.')
        FROM jsonb_array_elements(p_rows) AS rows(item)) <> v_received THEN
    RAISE EXCEPTION 'Nomor sumber mahasiswa kosong atau berulang di dalam batch.'
      USING ERRCODE = '22023';
  END IF;
  IF (SELECT count(*) FROM (
        SELECT ip.code
          FROM aureka_quality.indicator_profiles ip
         WHERE ip.room_id = 30
           AND ip.profile_year = 2026
           AND ip.is_active = true
           AND ip.status = 'published'
           AND ip.code = ANY (v_expected_codes)
         GROUP BY ip.code
       ) AS valid_profiles) <> 5 THEN
    RAISE EXCEPTION 'Lima master indikator Timkordik (30.1–30.5) harus aktif dan terbit.'
      USING ERRCODE = '23503';
  END IF;

  -- Validate all rows and all five indicator responses before the first write.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    IF coalesce(jsonb_typeof(v_payload),'') <> 'object'
       OR coalesce(jsonb_typeof(v_responses),'') <> 'array'
       OR coalesce(jsonb_typeof(v_row->'attributions'),'') <> 'array' THEN
      RAISE EXCEPTION 'Struktur payload, respons, atau atribusi tidak valid.'
        USING ERRCODE = '22023';
    END IF;
    IF jsonb_array_length(v_responses) <> 5
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Setiap catatan harus memiliki lima respons indikator dan tanpa atribusi staf otomatis.'
        USING ERRCODE = '22023';
    END IF;
    IF coalesce(v_payload->>'room_id','') <> '30'
       OR coalesce(v_payload->>'profile_year','') <> '2026'
       OR coalesce(v_payload->>'measurement_grain','') <> 'activity'
       OR coalesce(v_payload->>'status','') <> 'ready'
       OR coalesce(v_payload->>'review_required','') <> 'false' THEN
      RAISE EXCEPTION 'Hanya catatan activity Timkordik profil 2026 berstatus ready yang diterima.'
        USING ERRCODE = '22023';
    END IF;

    v_key := v_payload->>'subject_key';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    IF coalesce(jsonb_typeof(v_core),'') <> 'object'
       OR coalesce(jsonb_typeof(v_form),'') <> 'object'
       OR coalesce(jsonb_typeof(v_source),'') <> 'object'
       OR coalesce(v_core->>'unit_name','') <> 'Tim Koordinasi Pendidikan'
       OR coalesce(v_core->>'room_id','') <> '30'
       OR coalesce(v_core->>'measurement_grain','') <> 'activity'
       OR coalesce(v_source->>'source_sheet','') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL
       OR coalesce(v_source->>'source_file_sha256','') !~ '^[0-9a-f]{64}$'
       OR coalesce(v_source->>'source_excel_row','') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no','') !~ '^[1-9][0-9]*$' THEN
      RAISE EXCEPTION 'Identitas sumber workbook atau nomor mahasiswa tidak valid.'
        USING ERRCODE = '22023';
    END IF;
    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5003
       OR v_key <> 'excel-pmkp-timkordik-2026:no:' || (v_source->>'source_excel_no')
       OR coalesce(v_form->>'No.','') <> v_source->>'source_excel_no' THEN
      RAISE EXCEPTION 'Nomor baris atau nomor sumber workbook tidak konsisten.'
        USING ERRCODE = '22023';
    END IF;
    IF nullif(btrim(v_form->>'Nama Mahasiswa'),'') IS NULL
       OR nullif(btrim(v_form->>'Profesi/Prodi'),'') IS NULL
       OR nullif(btrim(v_form->>'Kampus'),'') IS NULL
       OR nullif(btrim(v_form->>'Stase Terakhir'),'') IS NULL
       OR nullif(btrim(v_form->>'CI/Penanggung Jawab'),'') IS NULL
       OR coalesce(v_form->>'Tanggal Mulai Praktek','') !~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'
       OR coalesce(v_form->>'Tanggal Selesai Praktek','') !~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'
       OR coalesce(v_core->>'practice_start_date','') <> v_form->>'Tanggal Mulai Praktek'
       OR coalesce(v_core->>'practice_end_date','') <> v_form->>'Tanggal Selesai Praktek'
       OR coalesce(v_payload->>'record_date','') <> v_form->>'Tanggal Mulai Praktek' THEN
      RAISE EXCEPTION 'Identitas mahasiswa atau tanggal praktik tidak lengkap/tidak konsisten pada baris Excel %.', v_source_row
        USING ERRCODE = '22023';
    END IF;
    BEGIN
      v_start_date := (v_form->>'Tanggal Mulai Praktek')::date;
      v_end_date := (v_form->>'Tanggal Selesai Praktek')::date;
    EXCEPTION WHEN OTHERS THEN
      RAISE EXCEPTION 'Tanggal praktik tidak valid pada baris Excel %.', v_source_row
        USING ERRCODE = '22007';
    END;
    IF v_start_date < DATE '2026-01-01' OR v_start_date >= DATE '2027-01-01'
       OR v_end_date < DATE '2026-01-01' OR v_end_date >= DATE '2027-01-01'
       OR v_start_date > v_end_date THEN
      RAISE EXCEPTION 'Rentang tanggal praktik tidak sah untuk profil 2026 pada baris Excel %.', v_source_row
        USING ERRCODE = '22023';
    END IF;
    IF v_core ? 'patient_name' OR v_core ? 'medical_record_no' THEN
      RAISE EXCEPTION 'Catatan mahasiswa tidak boleh dipetakan sebagai identitas pasien.'
        USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];
    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id','') !~* '^[0-9a-f-]{36}$'
         OR nullif(btrim(v_response->>'response_label'),'') IS NULL
         OR coalesce(jsonb_typeof(v_response->'raw_value'),'') <> 'object' THEN
        RAISE EXCEPTION 'Identitas atau nilai respons indikator tidak valid pada baris Excel %.', v_source_row
          USING ERRCODE = '22023';
      END IF;
      v_indicator_id := (v_response->>'indicator_id')::uuid;
      SELECT ip.code INTO v_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 30
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);
      IF v_code IS NULL OR v_indicator_id = ANY(v_seen_ids) OR v_code = ANY(v_seen_codes) THEN
        RAISE EXCEPTION 'ID indikator tidak valid atau berulang pada baris Excel %.', v_source_row
          USING ERRCODE = '23503';
      END IF;
      v_seen_ids := array_append(v_seen_ids,v_indicator_id);
      v_seen_codes := array_append(v_seen_codes,v_code);

      v_field_key := CASE v_code
        WHEN '30.1' THEN 'Administrasi'
        WHEN '30.2' THEN 'Atribut'
        WHEN '30.3' THEN 'Absensi'
        WHEN '30.4' THEN 'Sikap & Perilaku'
        WHEN '30.5' THEN 'Laporan'
      END;
      v_raw := v_response->'raw_value';
      v_label := v_response->>'response_label';
      v_source_value := v_form->>v_field_key;
      v_response_code := nullif(v_response->>'response_code','')::integer;

      IF v_response_code NOT BETWEEN 1 AND 3
         OR coalesce(v_raw->>'answer','') <> v_label
         OR coalesce(v_raw->>'source_value','') <> coalesce(v_source_value,'')
         OR coalesce(v_raw->>'source_label','') <> coalesce(v_source_value,'')
         OR coalesce(v_raw->>'source_option','') <> 'false'
         OR coalesce(v_raw->>'review_required','') <> 'false'
         OR coalesce(v_raw->>'code','') <> v_response_code::text
         OR coalesce(v_response->>'review_status','') <> 'not_required'
         OR v_core->'indicator_values'->v_code IS DISTINCT FROM v_raw THEN
        RAISE EXCEPTION 'Nilai dan kode respons % tidak konsisten dengan sumber pada baris Excel %.', v_code, v_source_row
          USING ERRCODE = '22023';
      END IF;

      SELECT option_row.opt INTO v_option
        FROM jsonb_array_elements(v_allowed->v_code) AS option_row(opt)
       WHERE option_row.opt->>'label' = v_label
         AND (option_row.opt->>'code')::integer = v_response_code
       LIMIT 1;
      IF v_option IS NULL
         OR v_source_value <> v_label || ' (Code ' || v_response_code::text || ')' THEN
        RAISE EXCEPTION 'Pilihan sumber untuk indikator % tidak ada dalam daftar resmi pada baris Excel %.', v_code, v_source_row
          USING ERRCODE = '23503';
      END IF;
    END LOOP;

    IF cardinality(v_seen_ids) <> 5
       OR NOT ('30.1' = ANY(v_seen_codes))
       OR NOT ('30.2' = ANY(v_seen_codes))
       OR NOT ('30.3' = ANY(v_seen_codes))
       OR NOT ('30.4' = ANY(v_seen_codes))
       OR NOT ('30.5' = ANY(v_seen_codes)) THEN
      RAISE EXCEPTION 'Setiap catatan harus memiliki tepat satu respons untuk indikator 30.1 sampai 30.5.'
        USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Insert only after the complete batch passes validation.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_key := v_payload->>'subject_key';
    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 30
         AND qr.profile_year = 2026
         AND qr.measurement_grain = 'activity'
         AND qr.subject_key = v_key
         AND qr.status <> 'archived'
         AND qr.archived_at IS NULL
    ) THEN
      v_skipped := v_skipped + 1;
      CONTINUE;
    END IF;

    BEGIN
      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions','[]'::jsonb));
      v_record_id := NULL;
      v_imported := v_imported + 1;
      v_imported_ids := v_imported_ids || jsonb_build_array(
        jsonb_build_object('subject_key',v_key,'record_id',v_record_id)
      );
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (
        SELECT 1
          FROM aureka_quality.quality_records qr
         WHERE qr.room_id = 30
           AND qr.profile_year = 2026
           AND qr.measurement_grain = 'activity'
           AND qr.subject_key = v_key
           AND qr.status <> 'archived'
           AND qr.archived_at IS NULL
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_timkordik_logbook_batch(uuid,jsonb) FROM PUBLIC;
COMMIT;
