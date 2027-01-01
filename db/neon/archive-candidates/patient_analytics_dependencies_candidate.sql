-- Native read-only relational patient projections. Never grant directly to a browser.
-- Requires normalize_no_rm and PostgreSQL pg_input_is_valid support.
BEGIN;
CREATE FUNCTION aureka_quality.native_patient_readmission_30(p_room_ids bigint[])
 RETURNS TABLE(no_rm text, readmisi_30 integer, readmisi_terakhir date)
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
  with ep as (
    select aureka_quality.normalize_no_rm(coalesce(q.core_data->>'medical_record_no',
             coalesce(q.core_data->'form_fields', q.core_data->'form_data')->>'No. Rekam Medis',
             coalesce(q.core_data->'form_fields', q.core_data->'form_data')->>'No. RM')) as rm,
           coalesce(q.record_date, q.created_at::date) as d
    from aureka_quality.quality_records q
    where q.room_id = any(p_room_ids)
      and q.measurement_grain = 'patient_episode' and q.archived_at is null and q.status <> 'archived'
      and (q.core_data ? 'discharge_at' or coalesce(q.core_data->'form_fields', q.core_data->'form_data', '{}'::jsonb) ? 'Tanggal Keluar')
  ), seq as (
    select rm, d, d - lag(d) over (partition by rm order by d) as gap from ep where rm is not null
  )
  select rm, count(*)::int, max(d) from seq where gap between 1 and 30 group by rm;
$function$
;
CREATE FUNCTION aureka_private.project_episode_metrics(p_core jsonb)
 RETURNS TABLE(mrn_normalized text, is_inpatient boolean, discharge_present boolean, los_days numeric)
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
WITH parsed AS (
 SELECT
 aureka_quality.normalize_no_rm(coalesce(nullif(trim(c.medical_record_no),''),nullif(trim(f."No. Rekam Medis"),''),nullif(trim(f."No. RM"),''))) AS mrn_normalized,
 coalesce(nullif(trim(c.admission_at),''),nullif(trim(f."Tanggal Masuk"),''),nullif(trim(f."Waktu Masuk"),''),nullif(trim(f."Tanggal Dilayani"),'')) AS admission_raw,
 coalesce(nullif(trim(c.discharge_at),''),nullif(trim(f."Tanggal Keluar"),'')) AS discharge_raw,
 coalesce(nullif(trim(c.los_days),''),nullif(trim(cf."Length of Stay"),''),nullif(trim(cf."Lenght of Stay"),''),nullif(trim(f."Length of Stay"),''),nullif(trim(f."Lenght of Stay"),'')) AS los_raw,
 (p_core ? 'discharge_at' OR form.source_form ? 'Tanggal Keluar') AS is_inpatient
 FROM pg_catalog.jsonb_to_record(CASE WHEN pg_catalog.jsonb_typeof(p_core)='object' THEN p_core ELSE '{}'::jsonb END) c(medical_record_no text,admission_at text,discharge_at text,los_days text,calculated_fields jsonb)
 CROSS JOIN LATERAL (SELECT coalesce(p_core->'form_fields',p_core->'form_data','{}'::jsonb) source_form) form
 CROSS JOIN LATERAL pg_catalog.jsonb_to_record(CASE WHEN pg_catalog.jsonb_typeof(form.source_form)='object' THEN form.source_form ELSE '{}'::jsonb END)
 f("No. Rekam Medis" text,"No. RM" text,"Tanggal Masuk" text,"Waktu Masuk" text,"Tanggal Dilayani" text,"Tanggal Keluar" text,"Length of Stay" text,"Lenght of Stay" text)
 CROSS JOIN LATERAL pg_catalog.jsonb_to_record(CASE WHEN pg_catalog.jsonb_typeof(c.calculated_fields)='object' THEN c.calculated_fields ELSE '{}'::jsonb END)
 cf("Length of Stay" text,"Lenght of Stay" text)
)
SELECT mrn_normalized,is_inpatient,discharge_raw IS NOT NULL,
 CASE
 WHEN is_inpatient AND nullif(trim(discharge_raw),'') IS NOT NULL AND trim(los_raw) ~ '^[0-9]+(\.[0-9]+)?$'
 THEN CASE WHEN pg_catalog.pg_input_is_valid(trim(los_raw),'numeric') THEN trim(los_raw)::numeric ELSE NULL::numeric END
 WHEN is_inpatient AND admission_raw ~ '^\d{4}-\d{2}-\d{2}' AND discharge_raw ~ '^\d{4}-\d{2}-\d{2}'
 AND pg_catalog.pg_input_is_valid(left(replace(admission_raw,'T',' '),19),'timestamp without time zone')
 AND pg_catalog.pg_input_is_valid(left(replace(discharge_raw,'T',' '),19),'timestamp without time zone')
 AND left(replace(discharge_raw,'T',' '),19)>=left(replace(admission_raw,'T',' '),19)
 THEN greatest(1,ceil(extract(epoch FROM (left(replace(discharge_raw,'T',' '),19)::timestamp-left(replace(admission_raw,'T',' '),19)::timestamp))/86400.0))::numeric
 ELSE NULL::numeric END
 FROM parsed;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.native_patient_readmission_30(bigint[]) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_private.project_episode_metrics(jsonb) FROM PUBLIC;
COMMIT;
-- Legacy 30-day successive episode gap is NOT a confirmed readmission metric.
-- Use the separately reviewed canonical encounter cohort for clinical readmission.
