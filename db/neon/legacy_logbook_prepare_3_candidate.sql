-- Transitional read-only preparation candidates, derived from live source catalog.
-- No source data; no Supabase auth/RPC dependency; do not grant PUBLIC access.
-- Rust owns session checks, locking and all writes. STABLE functions cannot write.
BEGIN;
-- Apply part 1 before this file for shared helper.
CREATE FUNCTION aureka_quality.native_prepare_penyakit_dalam_inpatient_logbook_batch(p_actor uuid, p_rows jsonb)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO 'pg_catalog'
 SET statement_timeout TO '60s'
AS $function$
DECLARE
  v_native_rows jsonb := '[]'::jsonb;
  v_user_id uuid:=p_actor; v_role text:=(SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=p_actor AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL);
  v_row jsonb; v_payload jsonb; v_core jsonb; v_form jsonb; v_calc jsonb; v_source jsonb;
  v_source_values jsonb; v_source_cells jsonb; v_values jsonb; v_responses jsonb; v_response jsonb;
  v_map record; v_indicator_id uuid; v_code text; v_source_row integer;
  v_admission_date date; v_discharge_date date; v_subject_key text;
  v_response_code smallint; v_source_code smallint; v_option jsonb; v_record_id uuid;
  v_seen_codes text[]; v_seen_ids uuid[]; v_received integer:=0; v_imported integer:=0; v_skipped integer:=0;
  v_expected_codes text[]:=ARRAY['25.1','25.2','25.3','25.4','25.5','25.6','25.7','25.8','25.9','25.10','25.11','25.12','25.13','25.14','25.15','25.16','25.17','25.18'];
BEGIN
  IF v_user_id IS NULL THEN RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Rawat Inap Penyakit Dalam.' USING ERRCODE='28000'; END IF;
  IF v_role IS NULL OR v_role NOT IN ('ADMIN','PMKP') THEN RAISE EXCEPTION 'Impor hanya diizinkan bagi Admin/Komite PMKP.' USING ERRCODE='42501'; END IF;
  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=25 AND m.is_active)) THEN RAISE EXCEPTION 'Akses ke unit Rawat Inap Penyakit Dalam tidak tersedia.' USING ERRCODE='42501'; END IF;
  IF p_rows IS NULL OR jsonb_typeof(p_rows)<>'array' THEN RAISE EXCEPTION 'Batch harus berupa array.' USING ERRCODE='22023'; END IF;
  v_received:=jsonb_array_length(p_rows);
  IF v_received<1 OR v_received>20 THEN RAISE EXCEPTION 'Batch harus berisi 1–20 episode.' USING ERRCODE='22023'; END IF;
  IF (SELECT count(DISTINCT x.item->'payload'->>'subject_key') FROM jsonb_array_elements(p_rows) x(item))<>v_received THEN
    RAISE EXCEPTION 'Kunci baris Excel kosong atau duplikat dalam batch.' USING ERRCODE='22023';
  END IF;
  IF (SELECT count(DISTINCT ip.code) FROM aureka_quality.indicator_profiles ip
      WHERE ip.room_id=25 AND ip.profile_year=2026 AND ip.is_active=true AND ip.status='published'
        AND ip.code=ANY(v_expected_codes) AND jsonb_typeof(ip.options_json)='array' AND jsonb_array_length(ip.options_json)>0)<>18 THEN
    RAISE EXCEPTION 'Delapan belas master indikator aktif harus memiliki pilihan sumber.' USING ERRCODE='23503';
  END IF;

  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows) LOOP
    v_payload:=v_row->'payload'; v_responses:=v_row->'responses'; v_core:=v_payload->'core_data';
    v_form:=v_core->'form_fields'; v_calc:=v_core->'calculated_fields'; v_source:=v_core->'source_import';
    v_source_values:=v_source->'source_indicator_values'; v_source_cells:=v_source->'source_indicator_cells';
    v_values:=v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload),'')<>'object' OR coalesce(jsonb_typeof(v_core),'')<>'object'
       OR coalesce(jsonb_typeof(v_form),'')<>'object' OR coalesce(jsonb_typeof(v_calc),'')<>'object'
       OR coalesce(jsonb_typeof(v_source),'')<>'object' OR coalesce(jsonb_typeof(v_source_values),'')<>'object'
       OR coalesce(jsonb_typeof(v_source_cells),'')<>'object' OR coalesce(jsonb_typeof(v_values),'')<>'object'
       OR coalesce(jsonb_typeof(v_responses),'')<>'array' OR jsonb_array_length(v_responses)>18
       OR coalesce(jsonb_typeof(v_row->'attributions'),'')<>'array' OR jsonb_array_length(v_row->'attributions')<>0 THEN
      RAISE EXCEPTION 'Struktur payload Rawat Inap Penyakit Dalam tidak valid.' USING ERRCODE='22023';
    END IF;
    IF coalesce(v_payload->>'room_id','')<>'25' OR coalesce(v_payload->>'profile_year','')<>'2026'
       OR coalesce(v_payload->>'measurement_grain','')<>'patient_episode' OR coalesce(v_payload->>'status','')<>'ready'
       OR coalesce(v_payload->>'review_required','false')<>'true' OR coalesce(v_core->>'room_id','')<>'25'
       OR coalesce(v_core->>'unit_name','')<>'Rawat Inap Penyakit Dalam'
       OR coalesce(v_core->>'measurement_grain','')<>'patient_episode'
       OR coalesce(v_core->>'status','')<>'Ready for Review' OR coalesce(v_core->>'workflow_status','')<>'Ready for Review'
       OR coalesce(v_source->>'source_sheet','')<>'Logbook' OR nullif(btrim(v_source->>'source_workbook'),'') IS NULL THEN
      RAISE EXCEPTION 'Payload harus berasal dari Logbook Rawat Inap Penyakit Dalam 2026.' USING ERRCODE='22023';
    END IF;
    IF coalesce(v_source->>'source_excel_row','')!~'^[0-9]+$' OR coalesce(v_source->>'source_excel_no','')!~'^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel/nomor urut sumber tidak valid.' USING ERRCODE='22023';
    END IF;
    v_source_row:=(v_source->>'source_excel_row')::integer;
    IF v_source_row<3 OR v_source_row>5002 THEN RAISE EXCEPTION 'Nomor baris Excel harus 3–5002.' USING ERRCODE='22023'; END IF;
    v_subject_key:='excel-pmkp-rawat-inap-penyakit-dalam-2026:row:'||v_source_row;
    IF coalesce(v_payload->>'subject_key','')<>v_subject_key OR coalesce(v_source->>'idempotency_basis','')<>'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi harus menggunakan nomor baris Excel fisik.' USING ERRCODE='22023';
    END IF;
    IF nullif(btrim(v_form->>'Nama Pasien'),'') IS NULL OR nullif(btrim(v_form->>'No. Rekam Medis'),'') IS NULL
       OR nullif(btrim(v_form->>'Tanggal Masuk'),'') IS NULL OR nullif(btrim(v_form->>'Diagnosa Tegak'),'') IS NULL
       OR coalesce(v_core->>'patient_name','')<>coalesce(v_form->>'Nama Pasien','')
       OR coalesce(v_core->>'medical_record_no','')<>coalesce(v_form->>'No. Rekam Medis','') THEN
      RAISE EXCEPTION 'Nama, No. RM, Tanggal Masuk, dan diagnosis wajib tersedia serta konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;
    BEGIN v_admission_date:=(v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk tidak valid (baris Excel %).',v_source_row USING ERRCODE='22007';
    END;
    IF v_admission_date::text<>coalesce(v_form->>'Tanggal Masuk','') OR extract(year FROM v_admission_date)::integer<>2026
       OR coalesce(v_core->>'admission_at','')<>v_admission_date::text OR coalesce(v_payload->>'record_date','')<>v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk harus konsisten dan tahun 2026 (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;
    IF NOT (v_form ? 'Tanggal Keluar') THEN RAISE EXCEPTION 'Kolom Tanggal Keluar tidak ditemukan (baris Excel %).',v_source_row USING ERRCODE='22023'; END IF;
    v_discharge_date:=NULL;
    IF v_form->'Tanggal Keluar' IS DISTINCT FROM 'null'::jsonb THEN
      IF nullif(btrim(v_form->>'Tanggal Keluar'),'') IS NULL THEN RAISE EXCEPTION 'Tanggal Keluar kosong harus null (baris Excel %).',v_source_row USING ERRCODE='22023'; END IF;
      BEGIN v_discharge_date:=(v_form->>'Tanggal Keluar')::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN RAISE EXCEPTION 'Tanggal Keluar tidak valid (baris Excel %).',v_source_row USING ERRCODE='22007'; END;
      IF v_discharge_date::text<>coalesce(v_form->>'Tanggal Keluar','') OR v_discharge_date<v_admission_date
         OR extract(year FROM v_discharge_date)::integer<>2026 THEN
        RAISE EXCEPTION 'Tanggal Keluar harus valid, tidak sebelum Tanggal Masuk, dan tahun 2026 (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    END IF;
    IF (v_discharge_date IS NULL AND v_core->>'discharge_at' IS NOT NULL)
       OR (v_discharge_date IS NOT NULL AND coalesce(v_core->>'discharge_at','')<>v_discharge_date::text) THEN
      RAISE EXCEPTION 'Tanggal Keluar tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;
    IF v_discharge_date IS NULL THEN
      IF v_form->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb OR v_calc->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb
         OR v_calc->'Open Inpatient Episode' IS DISTINCT FROM 'true'::jsonb THEN
        RAISE EXCEPTION 'LOS harus null dan episode ditandai rawat berjalan (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    ELSE
      IF coalesce(v_form->>'Lenght of Stay','')<>(v_discharge_date-v_admission_date)::text
         OR coalesce(v_calc->>'Lenght of Stay','')<>(v_discharge_date-v_admission_date)::text
         OR v_calc->'Open Inpatient Episode' IS DISTINCT FROM 'false'::jsonb THEN
        RAISE EXCEPTION 'LOS turunan harus sesuai selisih tanggal (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
    END IF;
    IF (SELECT count(*) FROM jsonb_object_keys(v_source_cells))<>18 THEN
      RAISE EXCEPTION 'Delapan belas kolom sumber indikator harus dipertahankan (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    FOR v_map IN SELECT * FROM (VALUES
      ('25.12','Visite Spesialis'),('25.13','Clinical Pathway'),('25.18','Validitas Asesmen Keperawatan'),
      ('25.11','Transfer IGD'),('25.9','Kekosongan Linen Hari Pertama'),('25.10','Kekosongan Obat Selama Dirawat'),
      ('25.5','Fungsi Ginjal/eGFR'),('25.6','USG Perawatan'),('25.7','Hemodialisis ≤48 Jam'),
      ('25.14','Klinis PGTA'),('25.15','Lab PGTA'),('25.17','Anemia'),('25.1','Komponen Darah'),
      ('25.2','Obat Vasoaktif'),('25.3','Koagulasi Lengkap'),('25.4','EGD + Terapi'),
      ('25.8','HB Pulang >10'),('25.16','Perdarahan Henti')
    ) AS mapping(code,header) LOOP
      IF NOT (v_source_cells ? v_map.code) OR coalesce(v_form->>v_map.header,'')<>coalesce(v_source_cells->>v_map.code,'') THEN
        RAISE EXCEPTION 'Kolom sumber % tidak konsisten (baris Excel %).',v_map.header,v_source_row USING ERRCODE='22023';
      END IF;
      IF coalesce(v_source_cells->>v_map.code,'')<>'' AND NOT (v_source_values ? v_map.code) THEN
        RAISE EXCEPTION 'Respons indikator % hilang meskipun sel sumber terisi (baris Excel %).',v_map.code,v_source_row USING ERRCODE='22023';
      END IF;
      IF coalesce(v_source_cells->>v_map.code,'')='' AND (v_source_values ? v_map.code) AND v_map.code<>'25.10' THEN
        RAISE EXCEPTION 'Respons indikator % tidak boleh dibuat dari sel kosong (baris Excel %).',v_map.code,v_source_row USING ERRCODE='22023';
      END IF;
    END LOOP;
    IF (SELECT count(*) FROM jsonb_object_keys(v_source_values))<>jsonb_array_length(v_responses)
       OR (SELECT count(*) FROM jsonb_object_keys(v_values))<>jsonb_array_length(v_responses)
       OR ((SELECT count(*) FROM jsonb_each_text(v_source_cells) c(k,val)
            WHERE k<>'25.10' AND nullif(btrim(val),'') IS NOT NULL) + 1)<>jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Jumlah sel indikator terisi dan respons tidak konsisten (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;

    v_seen_codes:=ARRAY[]::text[]; v_seen_ids:=ARRAY[]::uuid[];
    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses) LOOP
      IF coalesce(v_response->>'indicator_id','')!~*'^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator tidak valid (baris Excel %).',v_source_row USING ERRCODE='22023';
      END IF;
      v_indicator_id:=(v_response->>'indicator_id')::uuid; v_code:=NULL;
      SELECT ip.code INTO v_code FROM aureka_quality.indicator_profiles ip
      WHERE ip.id=v_indicator_id AND ip.room_id=25 AND ip.profile_year=2026
        AND ip.is_active=true AND ip.status='published' AND ip.code=ANY(v_expected_codes);
      IF v_code IS NULL OR v_code=ANY(v_seen_codes) OR v_indicator_id=ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator tidak aktif/salah unit-tahun/duplikat (baris Excel %).',v_source_row USING ERRCODE='23503';
      END IF;
      v_seen_codes:=array_append(v_seen_codes,v_code); v_seen_ids:=array_append(v_seen_ids,v_indicator_id);
      IF nullif(v_response->>'response_label','') IS NULL OR nullif(v_source_values->>v_code,'') IS NULL
         OR coalesce(v_response->'raw_value'->>'source_value','')<>coalesce(v_source_values->>v_code,'')
         OR coalesce(v_response->'raw_value'->>'answer','')<>coalesce(v_response->>'response_label','')
         OR coalesce(v_values->v_code->>'source_value','')<>coalesce(v_source_values->>v_code,'')
         OR coalesce(v_values->v_code->>'answer','')<>coalesce(v_response->>'response_label','')
         OR v_response->'raw_value' IS DISTINCT FROM v_values->v_code
         OR coalesce(v_response->>'other_text','')<>coalesce(v_source_values->>v_code,'') THEN
        RAISE EXCEPTION 'Nilai sumber/inti/respons indikator % tidak konsisten atau belum pending (baris Excel %).',v_code,v_source_row USING ERRCODE='22023';
      END IF;
      PERFORM aureka_quality.native_prepare_assert_workbook_response(v_indicator_id,v_response);
    END LOOP;
    IF cardinality(v_seen_codes)<>jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Kode indikator Rawat Inap Penyakit Dalam berulang (baris Excel %).',v_source_row USING ERRCODE='22023';
    END IF;
  END LOOP;

  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows) LOOP
    v_payload:=v_row->'payload'; v_subject_key:=v_payload->>'subject_key';
    IF EXISTS (SELECT 1 FROM aureka_quality.quality_records qr WHERE qr.room_id=25 AND qr.profile_year=2026
      AND qr.measurement_grain='patient_episode' AND qr.subject_key=v_subject_key AND qr.status<>'archived') THEN
      v_skipped:=v_skipped+1; CONTINUE;
    END IF;
    BEGIN
      v_native_rows := v_native_rows || jsonb_build_array(jsonb_build_object('payload',v_payload,'responses',v_row->'responses','attributions','[]'::jsonb));
      v_record_id := NULL;
      
      v_imported:=v_imported+1;
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (SELECT 1 FROM aureka_quality.quality_records qr WHERE qr.room_id=25 AND qr.profile_year=2026
        AND qr.measurement_grain='patient_episode' AND qr.subject_key=v_subject_key AND qr.status<>'archived') THEN
        v_skipped:=v_skipped+1;
      ELSE RAISE;
      END IF;
    END;
  END LOOP;
  RETURN jsonb_build_object('received_count',v_received,'prepared',v_native_rows,'skipped_existing_count',v_skipped);
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_penyakit_dalam_inpatient_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_perinatology_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_los integer;
  v_subject_key text;
  v_response_code smallint;
  v_option_count integer;
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['20.1','20.2','20.3','20.4','20.5','20.6','20.7','20.8','20.9','20.10','20.11'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Perinatologi.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Perinatologi hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=20 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke Perinatology & Neonatology tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor Perinatologi harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor Perinatologi harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
    FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Perinatologi berisi kunci baris Excel yang kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
    FROM aureka_quality.indicator_profiles ip
    WHERE ip.room_id = 20
      AND ip.profile_year = 2026
      AND ip.is_active = true
      AND ip.status = 'published'
      AND ip.code = ANY (v_expected_codes)
      AND jsonb_typeof(ip.options_json) = 'array'
      AND jsonb_array_length(ip.options_json) > 0
  ) <> 11 THEN
    RAISE EXCEPTION 'Sepuluh master indikator Perinatologi 20.1–20.5 dan 20.7–20.11 harus aktif serta memiliki pilihan sumber.' USING ERRCODE = '23503';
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
       OR jsonb_array_length(v_responses) > 11
       OR coalesce(jsonb_typeof(v_row->'attributions'), '') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload Perinatologi tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '20'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true'
       OR coalesce(v_core->>'room_id', '') <> '20'
       OR coalesce(v_core->>'unit_name', '') <> 'Perinatology & Neonatology'
       OR coalesce(v_core->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_core->>'status', '') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status', '') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet', '') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL THEN
      RAISE EXCEPTION 'Payload hanya menerima episode Perinatologi 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row', '') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no', '') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5007 THEN
      RAISE EXCEPTION 'Nomor baris Excel Perinatologi harus berada pada rentang 3–5007.' USING ERRCODE = '22023';
    END IF;

    v_subject_key := 'excel-pmkp-perinatologi-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key', '') <> v_subject_key
       OR coalesce(v_source->>'idempotency_basis', '') <> 'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi Perinatologi harus menggunakan nomor baris Excel fisik.' USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := (v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> coalesce(v_form->>'Tanggal Masuk', '')
       OR extract(year FROM v_admission_date)::integer <> 2026
       OR coalesce(v_payload->>'record_date', '') <> v_admission_date::text
       OR coalesce(v_core->>'admission_at', '') <> v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk harus konsisten dan berada pada tahun profil 2026 pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_discharge_date := NULL;
    IF nullif(v_form->>'Tanggal Keluar', '') IS NOT NULL THEN
      BEGIN
        v_discharge_date := (v_form->>'Tanggal Keluar')::date;
      EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
        RAISE EXCEPTION 'Tanggal Keluar tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
      END;
      IF v_discharge_date::text <> v_form->>'Tanggal Keluar'
         OR extract(year FROM v_discharge_date)::integer <> 2026
         OR v_discharge_date < v_admission_date THEN
        RAISE EXCEPTION 'Tanggal Keluar tidak konsisten/tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;
    END IF;

    IF (v_discharge_date IS NULL AND nullif(v_core->>'discharge_at', '') IS NOT NULL)
       OR (v_discharge_date IS NOT NULL AND coalesce(v_core->>'discharge_at', '') <> v_discharge_date::text) THEN
      RAISE EXCEPTION 'Tanggal Keluar pada core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_los := CASE WHEN v_discharge_date IS NULL THEN NULL ELSE v_discharge_date - v_admission_date END;
    IF v_los IS NULL THEN
      IF v_form->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb
         OR v_calc->'Lenght of Stay' IS DISTINCT FROM 'null'::jsonb THEN
        RAISE EXCEPTION 'LOS harus kosong bila Tanggal Keluar belum tersedia pada baris Excel %.', v_source_row USING ERRCODE = '22023';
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
       OR nullif(btrim(v_form->>'Diagnosa Tegak'), '') IS NULL
       OR nullif(btrim(v_form->>'Berat Badan'), '') IS NULL
       OR nullif(btrim(v_form->>'Perawat Penerima'), '') IS NULL
       OR nullif(btrim(v_form->>'DPJP'), '') IS NULL
       OR coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '') THEN
      RAISE EXCEPTION 'Identitas dan data episode wajib tidak lengkap/konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_unmapped->>'source_header', '') NOT IN ('Kekosongan BHP/Linen', 'Kekosongan Linen')
       OR coalesce(v_unmapped->>'mapping_status', '') <> 'mapped_as_combined_stockout'
       OR coalesce(v_unmapped->>'source_value', '') <> coalesce(
         v_form->>(coalesce(v_unmapped->>'source_header', '')),
         ''
       )
       OR v_unmapped->'target_profiles' IS DISTINCT FROM
         '["20.6 Kekosongan BHP/Linen"]'::jsonb
       OR coalesce(v_unmapped->>'source_value','') <> coalesce(v_source_values->>'20.6','') THEN
      RAISE EXCEPTION 'Sumber gabungan BHP/Linen wajib dipertahankan dan tidak boleh dipaksakan ke 20.6/20.12.' USING ERRCODE = '22023';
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
        RAISE EXCEPTION 'ID master indikator Perinatologi tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;

      SELECT ip.code
        INTO v_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 20
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_code = ANY(v_seen_codes)
         OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator Perinatologi yang tidak aktif, salah unit/tahun, atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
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
      RAISE EXCEPTION 'Kode indikator Perinatologi berulang pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Write only after every episode in this batch has passed validation.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 20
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
      v_imported := v_imported + 1;
    EXCEPTION WHEN unique_violation THEN
      IF EXISTS (
        SELECT 1
          FROM aureka_quality.quality_records qr
         WHERE qr.room_id = 20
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_perinatology_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_pharmacy_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_source_rows jsonb;
  v_indicator_values jsonb;
  v_responses jsonb;
  v_attributions jsonb;
  v_response jsonb;
  v_metric jsonb;
  v_code text;
  v_codes text[];
  v_seen_codes text[];
  v_indicator_id uuid;
  v_actual_code text;
  v_record_id uuid;
  v_subject_key text;
  v_stream text;
  v_expected_sheets text[];
  v_date date;
  v_n numeric;
  v_d numeric;
  v_source_n numeric;
  v_source_d numeric;
  v_noncompliant numeric;
  v_received integer;
  v_imported integer := 0;
  v_skipped integer := 0;
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook Instalasi Farmasi.'
      USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook Farmasi hanya diizinkan bagi role ADMIN atau PMKP.'
      USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=5 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke Instalasi Farmasi tidak tersedia.'
      USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor Farmasi harus berupa daftar baris yang valid.'
      USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 25 THEN
    RAISE EXCEPTION 'Jumlah baris per batch Farmasi harus antara 1 dan 25.'
      USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch Farmasi berisi kunci tanggal/alur layanan yang kosong atau duplikat.'
      USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(*)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 5
       AND ip.profile_year = 2026
       AND ip.is_active = true
       AND ip.status = 'published'
       AND ip.code = ANY (ARRAY['5.2','5.3','5.4','5.5'])
  ) <> 4 OR (
    SELECT count(DISTINCT ip.code)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 5
       AND ip.profile_year = 2026
       AND ip.is_active = true
       AND ip.status = 'published'
       AND ip.code = ANY (ARRAY['5.2','5.3','5.4','5.5'])
  ) <> 4 THEN
    RAISE EXCEPTION 'Master indikator Farmasi 5.2–5.5 harus aktif dan terbit sebelum impor.'
      USING ERRCODE = '23503';
  END IF;

  -- Validate the complete batch first. No record is written if any row is malformed.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_attributions := coalesce(v_row->'attributions', '[]'::jsonb);

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_responses), '') <> 'array'
       OR jsonb_array_length(v_responses) <> 4
       OR coalesce(jsonb_typeof(v_attributions), '') <> 'array'
       OR jsonb_array_length(v_attributions) <> 0 THEN
      RAISE EXCEPTION 'Payload Farmasi harus berisi tepat empat respons dan tanpa atribusi tenaga.'
        USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '5'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'daily_metric'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', 'false') <> 'true' THEN
      RAISE EXCEPTION 'Batch Farmasi hanya menerima metrik harian tahun 2026 berstatus Ready for Review.'
        USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'record_date', '') !~ '^2026-\d{2}-\d{2}$' THEN
      RAISE EXCEPTION 'Tanggal catatan Farmasi wajib berada pada tahun 2026.'
        USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_date := (v_payload->>'record_date')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal catatan Farmasi tidak valid.'
        USING ERRCODE = '22007';
    END;

    IF v_date::text <> v_payload->>'record_date' OR extract(year FROM v_date) <> 2026 THEN
      RAISE EXCEPTION 'Tanggal catatan Farmasi tidak valid atau tidak konsisten.'
        USING ERRCODE = '22007';
    END IF;

    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    v_source_rows := v_source->'source_rows';
    v_indicator_values := v_core->'indicator_values';
    v_stream := v_form->>'Alur layanan';
    v_subject_key := v_payload->>'subject_key';

    IF coalesce(jsonb_typeof(v_core), '') <> 'object'
       OR coalesce(jsonb_typeof(v_form), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_rows), '') <> 'object'
       OR (SELECT count(*) FROM jsonb_object_keys(v_source_rows)) <> 4
       OR coalesce(jsonb_typeof(v_indicator_values), '') <> 'object'
       OR (SELECT count(*) FROM jsonb_object_keys(v_indicator_values)) <> 4
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL THEN
      RAISE EXCEPTION 'Informasi sumber workbook, empat sheet sumber, atau empat indikator Farmasi tidak lengkap.'
        USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_stream, '') NOT IN ('Rawat Jalan', 'Rawat Inap')
       OR coalesce(v_form->>'Tanggal pengamatan', '') <> v_date::text
       OR coalesce(v_core->>'unit_name', '') <> 'Instalasi Farmasi'
       OR coalesce(v_core->>'room_id', '') <> '5'
       OR coalesce(v_core->>'measurement_grain', '') <> 'daily_metric'
       OR v_subject_key <> '5:' || v_date::text || ':' || v_stream
       OR coalesce(v_payload->>'subject_key', '') <> v_subject_key THEN
      RAISE EXCEPTION 'Tanggal, alur layanan, unit, atau kunci sumber Farmasi tidak konsisten.'
        USING ERRCODE = '22023';
    END IF;

    v_expected_sheets := CASE v_stream
      WHEN 'Rawat Jalan' THEN ARRAY['Copy Resep Rajal','High Alert Rajal','Fornas Rajal','Forumkit Rajal']::text[]
      ELSE ARRAY['Copy Resep Ranap','High Alert Ranap','Fornas Ranap','Forumkit Ranap']::text[]
    END;

    IF NOT (v_source_rows ?& v_expected_sheets) THEN
      RAISE EXCEPTION 'Jejak empat sheet sumber tidak sesuai dengan alur layanan %.', v_stream
        USING ERRCODE = '22023';
    END IF;

    v_seen_codes := ARRAY[]::text[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id', '') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator pada batch Farmasi tidak valid.'
          USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_actual_code := NULL;

      SELECT ip.code INTO v_actual_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 5
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY (ARRAY['5.2','5.3','5.4','5.5']);

      IF v_actual_code IS NULL OR v_actual_code = ANY(v_seen_codes) THEN
        RAISE EXCEPTION 'ID/kode indikator Farmasi tidak valid atau berulang.'
          USING ERRCODE = '23503';
      END IF;

      v_seen_codes := array_append(v_seen_codes, v_actual_code);
      v_code := v_actual_code;
      v_metric := v_indicator_values->v_code;

      IF coalesce(jsonb_typeof(v_metric), '') <> 'object'
         OR coalesce(jsonb_typeof(v_response->'raw_value'), '') <> 'object'
         OR coalesce(v_response->>'review_status', '') <> 'not_required'
         OR v_response->'raw_value' IS DISTINCT FROM v_metric THEN
        RAISE EXCEPTION 'Respons dan nilai sumber indikator % tidak konsisten.', v_code
          USING ERRCODE = '22023';
      END IF;

      IF coalesce(jsonb_typeof(v_metric->'numerator'), '') <> 'number'
         OR coalesce(jsonb_typeof(v_metric->'denominator'), '') <> 'number'
         OR coalesce(jsonb_typeof(v_metric->'source_numerator'), '') <> 'number'
         OR coalesce(jsonb_typeof(v_metric->'source_denominator'), '') <> 'number' THEN
        RAISE EXCEPTION 'Numerator/denominator indikator % wajib berupa angka.', v_code
          USING ERRCODE = '22023';
      END IF;

      v_n := (v_metric->>'numerator')::numeric;
      v_d := (v_metric->>'denominator')::numeric;
      v_source_n := (v_metric->>'source_numerator')::numeric;
      v_source_d := (v_metric->>'source_denominator')::numeric;

      IF v_n < 0 OR v_d <= 0 OR v_source_n < 0 OR v_source_d <= 0
         OR trunc(v_n) <> v_n OR trunc(v_d) <> v_d
         OR trunc(v_source_n) <> v_source_n OR trunc(v_source_d) <> v_source_d
         OR v_n > v_d OR v_source_n > v_source_d
         OR v_d <> v_source_d THEN
        RAISE EXCEPTION 'Nilai indikator % berada di luar rentang atau tidak berupa bilangan bulat yang sah.', v_code
          USING ERRCODE = '22023';
      END IF;

      IF v_code = '5.3' THEN
        IF coalesce(jsonb_typeof(v_metric->'noncompliant'), '') <> 'number' THEN
          RAISE EXCEPTION 'Nilai ketidakpatuhan High Alert wajib dicatat untuk indikator 5.3.'
            USING ERRCODE = '22023';
        END IF;
        v_noncompliant := (v_metric->>'noncompliant')::numeric;
        IF v_noncompliant < 0 OR trunc(v_noncompliant) <> v_noncompliant
           OR v_noncompliant > v_d
           OR v_source_n <> v_noncompliant
           OR v_n <> v_d - v_noncompliant THEN
          RAISE EXCEPTION 'Konversi ketidakpatuhan menjadi kepatuhan pada indikator 5.3 tidak konsisten.'
            USING ERRCODE = '22023';
        END IF;
      ELSE
        IF v_n <> v_source_n THEN
          RAISE EXCEPTION 'Nilai sumber dan nilai indikator % tidak konsisten.', v_code
            USING ERRCODE = '22023';
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> 4
       OR NOT ('5.2' = ANY(v_seen_codes))
       OR NOT ('5.3' = ANY(v_seen_codes))
       OR NOT ('5.4' = ANY(v_seen_codes))
       OR NOT ('5.5' = ANY(v_seen_codes)) THEN
      RAISE EXCEPTION 'Setiap catatan Farmasi harus memuat tepat indikator 5.2, 5.3, 5.4, dan 5.5.'
        USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- Save only after full-batch validation. The unique index and source key make re-upload idempotent.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 5
         AND qr.profile_year = 2026
         AND qr.measurement_grain = 'daily_metric'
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
         WHERE qr.room_id = 5
           AND qr.profile_year = 2026
           AND qr.measurement_grain = 'daily_metric'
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_pharmacy_logbook_batch(uuid,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.native_prepare_ponek_logbook_batch(p_actor uuid, p_rows jsonb)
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
  v_source_cells jsonb;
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
  v_subject_key text;
  v_response_code smallint;
  v_source_code smallint;
  v_option_count integer;
  v_match_count integer;
  v_record_id uuid;
  v_received integer := 0;
  v_imported integer := 0;
  v_skipped integer := 0;
  v_expected_codes text[] := ARRAY['33.1','33.2','33.3','33.4'];
BEGIN
  IF v_user_id IS NULL THEN
    RAISE EXCEPTION 'Login diperlukan untuk mengimpor workbook PONEK.' USING ERRCODE = '28000';
  END IF;

  IF v_role IS NULL OR v_role NOT IN ('ADMIN', 'PMKP') THEN
    RAISE EXCEPTION 'Impor workbook PONEK hanya diizinkan bagi Admin atau Komite PMKP.' USING ERRCODE = '42501';
  END IF;

  IF NOT (v_role IN ('ADMIN','PMKP') AND EXISTS (SELECT 1 FROM public.master_rooms m WHERE m.id=33 AND m.is_active)) THEN
    RAISE EXCEPTION 'Akses ke unit PONEK tidak tersedia.' USING ERRCODE = '42501';
  END IF;

  IF p_rows IS NULL OR jsonb_typeof(p_rows) <> 'array' THEN
    RAISE EXCEPTION 'Batch impor PONEK harus berupa daftar baris yang valid.' USING ERRCODE = '22023';
  END IF;

  v_received := jsonb_array_length(p_rows);
  IF v_received < 1 OR v_received > 20 THEN
    RAISE EXCEPTION 'Batch impor PONEK harus berisi 1 sampai 20 episode.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT x.item->'payload'->>'subject_key')
      FROM jsonb_array_elements(p_rows) AS x(item)
  ) <> v_received THEN
    RAISE EXCEPTION 'Batch PONEK berisi kunci baris Excel kosong atau duplikat.' USING ERRCODE = '22023';
  END IF;

  IF (
    SELECT count(DISTINCT ip.code)
      FROM aureka_quality.indicator_profiles ip
     WHERE ip.room_id = 33
       AND ip.profile_year = 2026
       AND ip.is_active = true
       AND ip.status = 'published'
       AND ip.code = ANY (v_expected_codes)
       AND jsonb_typeof(ip.options_json) = 'array'
       AND jsonb_array_length(ip.options_json) > 0
  ) <> 4 THEN
    RAISE EXCEPTION 'Empat master indikator PONEK 33.1–33.4 harus aktif dan memiliki pilihan sumber.' USING ERRCODE = '23503';
  END IF;

  -- Validate the entire batch before inserting the first episode.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_responses := v_row->'responses';
    v_core := v_payload->'core_data';
    v_form := v_core->'form_fields';
    v_source := v_core->'source_import';
    v_source_values := v_source->'source_indicator_values';
    v_source_cells := v_source->'source_indicator_cells';
    v_values := v_core->'indicator_values';

    IF coalesce(jsonb_typeof(v_payload), '') <> 'object'
       OR coalesce(jsonb_typeof(v_core), '') <> 'object'
       OR coalesce(jsonb_typeof(v_form), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_source_cells), '') <> 'object'
       OR coalesce(jsonb_typeof(v_values), '') <> 'object'
       OR coalesce(jsonb_typeof(v_responses), '') <> 'array'
       OR jsonb_array_length(v_responses) > 4
       OR coalesce(jsonb_typeof(v_row->'attributions'), '') <> 'array'
       OR jsonb_array_length(v_row->'attributions') <> 0 THEN
      RAISE EXCEPTION 'Struktur payload PONEK tidak valid.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_payload->>'room_id', '') <> '33'
       OR coalesce(v_payload->>'profile_year', '') <> '2026'
       OR coalesce(v_payload->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_payload->>'status', '') <> 'ready'
       OR coalesce(v_payload->>'review_required', '') NOT IN ('true', 'false')
       OR coalesce(v_core->>'room_id', '') <> '33'
       OR coalesce(v_core->>'unit_name', '') <> 'Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif'
       OR coalesce(v_core->>'measurement_grain', '') <> 'patient_episode'
       OR coalesce(v_core->>'status', '') <> 'Ready for Review'
       OR coalesce(v_core->>'workflow_status', '') <> 'Ready for Review'
       OR coalesce(v_source->>'source_sheet', '') <> 'Logbook'
       OR nullif(btrim(v_source->>'source_workbook'), '') IS NULL THEN
      RAISE EXCEPTION 'Payload hanya menerima episode PONEK 2026 dari sheet Logbook dengan status Ready for Review.' USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_source->>'source_excel_row', '') !~ '^[0-9]+$'
       OR coalesce(v_source->>'source_excel_no', '') !~ '^[0-9]+$' THEN
      RAISE EXCEPTION 'Nomor baris Excel atau nomor urut sumber PONEK tidak valid.' USING ERRCODE = '22023';
    END IF;

    v_source_row := (v_source->>'source_excel_row')::integer;
    IF v_source_row < 3 OR v_source_row > 5300 THEN
      RAISE EXCEPTION 'Nomor baris Excel PONEK harus berada pada rentang 3–5300.' USING ERRCODE = '22023';
    END IF;

    v_subject_key := 'excel-pmkp-ponek-2026:row:' || v_source_row;
    IF coalesce(v_payload->>'subject_key', '') <> v_subject_key
       OR coalesce(v_source->>'idempotency_basis', '') <> 'room_year_source_excel_row' THEN
      RAISE EXCEPTION 'Kunci idempotensi PONEK harus menggunakan nomor baris Excel fisik.' USING ERRCODE = '22023';
    END IF;

    IF nullif(btrim(v_form->>'Nama Pasien'), '') IS NULL
       OR nullif(btrim(v_form->>'No. Rekam Medis'), '') IS NULL
       OR nullif(btrim(v_form->>'Tanggal Masuk'), '') IS NULL
       OR nullif(btrim(v_form->>'Kategori Pasien'), '') IS NULL
       OR nullif(btrim(v_form->>'Diagnosa'), '') IS NULL
       OR nullif(btrim(v_form->>'Asal Kedatangan'), '') IS NULL THEN
      RAISE EXCEPTION 'Identitas episode, Tanggal Masuk, Kategori Pasien, Diagnosa, dan Asal Kedatangan wajib diisi pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    BEGIN
      v_admission_date := (v_form->>'Tanggal Masuk')::date;
    EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format THEN
      RAISE EXCEPTION 'Tanggal Masuk PONEK tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22007';
    END;

    IF v_admission_date::text <> coalesce(v_form->>'Tanggal Masuk', '')
       OR extract(year FROM v_admission_date)::integer <> 2026
       OR coalesce(v_payload->>'record_date', '') <> v_admission_date::text
       OR coalesce(v_core->>'admission_at', '') <> v_admission_date::text THEN
      RAISE EXCEPTION 'Tanggal Masuk dan Tanggal Pencatatan harus konsisten serta berada pada profil tahun 2026 pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF coalesce(v_core->>'patient_name', '') <> coalesce(v_form->>'Nama Pasien', '')
       OR coalesce(v_core->>'medical_record_no', '') <> coalesce(v_form->>'No. Rekam Medis', '') THEN
      RAISE EXCEPTION 'Identitas pasien pada core_data tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    IF (SELECT count(*) FROM jsonb_object_keys(v_source_cells)) <> 4 THEN
      RAISE EXCEPTION 'Empat sel sumber indikator PONEK harus dipertahankan pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    FOREACH v_code IN ARRAY v_expected_codes
    LOOP
      SELECT header
        INTO v_header
        FROM (VALUES
          ('33.1','Petugas'),
          ('33.2','Ruptur Perineum'),
          ('33.3','Komunikasi Pra-Kedatangan'),
          ('33.4','Stabilisasi Pra-Merujuk')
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
        RAISE EXCEPTION 'Respons indikator % tidak boleh dibuat dari sel sumber kosong pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;
    END LOOP;

    IF (
      SELECT count(*) FROM jsonb_object_keys(v_source_values)
    ) <> jsonb_array_length(v_responses)
       OR (
      SELECT count(*) FROM jsonb_object_keys(v_values)
    ) <> jsonb_array_length(v_responses)
       OR (
      SELECT count(*) FROM jsonb_each_text(v_source_cells) AS cell(code, value)
       WHERE nullif(btrim(value), '') IS NOT NULL
    ) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Jumlah sel sumber terisi, sumber indikator, nilai inti, dan respons tidak sama pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;

    v_seen_ids := ARRAY[]::uuid[];
    v_seen_codes := ARRAY[]::text[];

    FOR v_response IN SELECT value FROM jsonb_array_elements(v_responses)
    LOOP
      IF coalesce(v_response->>'indicator_id', '') !~* '^[0-9a-f-]{36}$' THEN
        RAISE EXCEPTION 'ID master indikator PONEK tidak valid pada baris Excel %.', v_source_row USING ERRCODE = '22023';
      END IF;

      v_indicator_id := (v_response->>'indicator_id')::uuid;
      v_code := NULL;

      SELECT ip.code
        INTO v_code
        FROM aureka_quality.indicator_profiles ip
       WHERE ip.id = v_indicator_id
         AND ip.room_id = 33
         AND ip.profile_year = 2026
         AND ip.is_active = true
         AND ip.status = 'published'
         AND ip.code = ANY (v_expected_codes);

      IF v_code IS NULL
         OR v_code = ANY(v_seen_codes)
         OR v_indicator_id = ANY(v_seen_ids) THEN
        RAISE EXCEPTION 'Respons mengacu pada indikator PONEK tidak aktif, salah unit/tahun, atau berulang pada baris Excel %.', v_source_row USING ERRCODE = '23503';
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

      IF (
        coalesce(v_response->'raw_value'->>'mapping_status', '') = 'mapped'
        AND (
          coalesce(v_response->>'review_status', '') <> 'not_required'
          OR coalesce(v_response->'raw_value'->>'review_required', 'true') <> 'false'
        )
      ) OR (
        coalesce(v_response->'raw_value'->>'mapping_status', '') <> 'mapped'
        AND (
          coalesce(v_response->>'review_status', '') <> 'pending'
          OR coalesce(v_response->'raw_value'->>'review_required', 'false') <> 'true'
          OR coalesce(v_response->'raw_value'->>'mapping_status', '') NOT IN (
            'mapped_pending_classification', 'not_in_master', 'ambiguous_master', 'source_code_conflict'
          )
        )
      ) THEN
        RAISE EXCEPTION 'Status klasifikasi respons indikator % tidak konsisten dengan pemetaan kode pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
      END IF;

      v_response_code := NULL;
      IF nullif(v_response->>'response_code', '') IS NOT NULL THEN
        v_response_code := (v_response->>'response_code')::smallint;
        IF v_response_code NOT BETWEEN 1 AND 3
           OR coalesce(v_response->'raw_value'->>'code', '') <> v_response_code::text
           OR coalesce(v_response->'raw_value'->>'mapping_status', '') <> 'mapped'
           OR (
             nullif(v_response->'raw_value'->>'source_code', '') IS NOT NULL
             AND (v_response->'raw_value'->>'source_code')::smallint <> v_response_code
           ) THEN
          RAISE EXCEPTION 'Kode sumber indikator % tidak konsisten pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*)
          INTO v_option_count
          FROM aureka_quality.indicator_profiles ip
          CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
         WHERE ip.id = v_indicator_id
           AND opt->>'label' = v_response->>'response_label'
           AND opt->>'code' = v_response_code::text
           AND opt->'numerator' = 'null'::jsonb
           AND opt->>'denominator' = 'true'
           AND opt->>'review_required' = 'true';

        IF v_option_count <> 1 THEN
          RAISE EXCEPTION 'Pilihan sumber indikator % tidak cocok secara unik dengan master aktif pada baris Excel %.', v_code, v_source_row USING ERRCODE = '23503';
        END IF;
      ELSE
        IF v_response->'raw_value'->'code' IS DISTINCT FROM 'null'::jsonb THEN
          RAISE EXCEPTION 'Kode indikator null tidak konsisten pada baris Excel %.', v_source_row USING ERRCODE = '22023';
        END IF;

        IF v_response->'raw_value'->>'mapping_status' = 'mapped' THEN
          RAISE EXCEPTION 'Respons indikator % tidak dapat berstatus mapped tanpa kode 1–3 pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
        END IF;

        SELECT count(*)
          INTO v_match_count
          FROM aureka_quality.indicator_profiles ip
          CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
         WHERE ip.id = v_indicator_id
           AND opt->>'label' = v_response->>'response_label';

        IF v_response->'raw_value'->>'mapping_status' = 'mapped_pending_classification' THEN
          SELECT count(*)
            INTO v_option_count
            FROM aureka_quality.indicator_profiles ip
            CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
           WHERE ip.id = v_indicator_id
             AND opt->>'label' = v_response->>'response_label'
             AND opt->'code' = 'null'::jsonb
             AND opt->'numerator' = 'null'::jsonb
             AND opt->>'denominator' = 'true'
             AND opt->>'review_required' = 'true';
          IF v_option_count <> 1 THEN
            RAISE EXCEPTION 'Pilihan tanpa kode indikator % tidak cocok dengan master aktif pada baris Excel %.', v_code, v_source_row USING ERRCODE = '23503';
          END IF;
        ELSIF v_response->'raw_value'->>'mapping_status' = 'source_code_conflict' THEN
          IF nullif(v_response->'raw_value'->>'source_code', '') IS NULL THEN
            RAISE EXCEPTION 'Konflik kode indikator % tidak memiliki kode sumber pada baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
          END IF;
          v_source_code := (v_response->'raw_value'->>'source_code')::smallint;
          SELECT count(*)
            INTO v_option_count
            FROM aureka_quality.indicator_profiles ip
            CROSS JOIN LATERAL jsonb_array_elements(ip.options_json) opt
           WHERE ip.id = v_indicator_id
             AND opt->>'label' = v_response->>'response_label'
             AND opt->'code' IS DISTINCT FROM to_jsonb(v_source_code)
             AND opt->'numerator' = 'null'::jsonb
             AND opt->>'denominator' = 'true'
             AND opt->>'review_required' = 'true';
          IF v_option_count <> 1 THEN
            RAISE EXCEPTION 'Konflik kode sumber indikator % tidak cocok dengan master pada baris Excel %.', v_code, v_source_row USING ERRCODE = '23503';
          END IF;
        ELSIF v_response->'raw_value'->>'mapping_status' = 'not_in_master' THEN
          IF v_match_count <> 0 THEN
            RAISE EXCEPTION 'Respons indikator % ditandai tidak ada di master tetapi label ditemukan pada master aktif, baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
          END IF;
        ELSIF v_response->'raw_value'->>'mapping_status' = 'ambiguous_master' THEN
          IF v_match_count < 2 THEN
            RAISE EXCEPTION 'Respons indikator % ditandai ambigu tetapi tidak memiliki beberapa pasangan master, baris Excel %.', v_code, v_source_row USING ERRCODE = '22023';
          END IF;
        END IF;
      END IF;
    END LOOP;

    IF cardinality(v_seen_codes) <> jsonb_array_length(v_responses) THEN
      RAISE EXCEPTION 'Kode indikator PONEK berulang pada baris Excel %.', v_source_row USING ERRCODE = '22023';
    END IF;
  END LOOP;

  -- All rows passed validation; only now write this batch.
  FOR v_row IN SELECT value FROM jsonb_array_elements(p_rows)
  LOOP
    v_payload := v_row->'payload';
    v_subject_key := v_payload->>'subject_key';

    IF EXISTS (
      SELECT 1
        FROM aureka_quality.quality_records qr
       WHERE qr.room_id = 33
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
         WHERE qr.room_id = 33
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
REVOKE ALL ON FUNCTION aureka_quality.native_prepare_ponek_logbook_batch(uuid,jsonb) FROM PUBLIC;
COMMIT;
