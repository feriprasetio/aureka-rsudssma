-- Native query dependencies for current encounter eligibility. Apply after all
-- tables, FKs and catalog_native_dependencies_candidate.sql (history_iso_day).
-- No grants; underlying table RLS remains enforced with security_invoker.
BEGIN;
CREATE FUNCTION aureka_quality.history_staff_key(v text)
 RETURNS text
 LANGUAGE sql
 IMMUTABLE STRICT
 SET search_path TO ''
AS $function$
 select nullif(regexp_replace(lower(btrim(v)),'[^[:alnum:]]','','g'),'')
$function$

CREATE FUNCTION aureka_quality.normalize_no_rm(p text)
 RETURNS text
 LANGUAGE sql
 IMMUTABLE
 SET search_path TO ''
AS $function$
  with d as (select coalesce(p, '') as raw, regexp_replace(coalesce(p, ''), '[^0-9]', '', 'g') as digits)
  select case
    when d.raw ~* '[a-z]' then null
    when d.raw ~ '\d{4}-\d{1,2}-\d{1,2}' or d.raw ~ '\d{1,2}/\d{1,2}/\d{2,4}' then null
    when length(d.digits) between 1 and 6 then regexp_replace(lpad(d.digits, 6, '0'), '^(\d{2})(\d{2})(\d{2})$', '\1-\2-\3')
    when length(d.digits) between 7 and 12 then d.digits
    else null
  end
  from d;
$function$

REVOKE ALL ON FUNCTION aureka_quality.history_staff_key(text),aureka_quality.normalize_no_rm(text) FROM PUBLIC;
CREATE VIEW aureka_quality.historical_record_candidates WITH (security_invoker=true,security_barrier=true) AS
 WITH src AS (
         SELECT r.id,
            r.room_id,
            r.profile_year,
            r.status,
            r.patient_index_id,
            COALESCE(NULLIF(btrim(c.admission_at), ''::text), NULLIF(btrim(ff."Tanggal Masuk"), ''::text), NULLIF(btrim(fd."Tanggal Masuk"), ''::text), NULLIF(btrim(sj.admission_at), ''::text)) AS a,
            COALESCE(NULLIF(btrim(c.discharge_at), ''::text), NULLIF(btrim(ff."Tanggal Keluar"), ''::text), NULLIF(btrim(fd."Tanggal Keluar"), ''::text), NULLIF(btrim(sj.discharge_at), ''::text)) AS d,
            ( SELECT count(DISTINCT aureka_quality.history_iso_day(u.v)) AS count
                   FROM unnest(ARRAY[c.admission_at, ff."Tanggal Masuk", fd."Tanggal Masuk", sj.admission_at]) u(v)
                  WHERE NULLIF(btrim(u.v), ''::text) IS NOT NULL) AS a_variants,
            ( SELECT count(DISTINCT aureka_quality.history_iso_day(u.v)) AS count
                   FROM unnest(ARRAY[c.discharge_at, ff."Tanggal Keluar", fd."Tanggal Keluar", sj.discharge_at]) u(v)
                  WHERE NULLIF(btrim(u.v), ''::text) IS NOT NULL) AS d_variants,
            ( SELECT count(DISTINCT aureka_quality.normalize_no_rm(u.v)) AS count
                   FROM unnest(ARRAY[c.medical_record_no, ff."No. Rekam Medis", ff."No. RM", fd."No. Rekam Medis", fd."No. RM"]) u(v)
                  WHERE NULLIF(btrim(u.v), ''::text) IS NOT NULL) AS rm_variants,
            aureka_quality.normalize_no_rm(COALESCE(NULLIF(btrim(c.medical_record_no), ''::text), NULLIF(btrim(ff."No. Rekam Medis"), ''::text), NULLIF(btrim(ff."No. RM"), ''::text), NULLIF(btrim(fd."No. Rekam Medis"), ''::text), NULLIF(btrim(fd."No. RM"), ''::text))) AS rm,
            ( SELECT count(DISTINCT aureka_quality.history_staff_key(u.v)) AS count
                   FROM unnest(ARRAY[c.dpjp, sj.dpjp, ff."DPJP", fd."DPJP", ff."Dpjp", fd."Dpjp"]) u(v)
                  WHERE NULLIF(btrim(u.v), ''::text) IS NOT NULL) AS dpjp_variants,
            ( SELECT min(aureka_quality.history_staff_key(u.v)) AS min
                   FROM unnest(ARRAY[c.dpjp, sj.dpjp, ff."DPJP", fd."DPJP", ff."Dpjp", fd."Dpjp"]) u(v)
                  WHERE NULLIF(btrim(u.v), ''::text) IS NOT NULL) AS dpjp_key
           FROM aureka_quality.quality_records r
             CROSS JOIN LATERAL jsonb_to_record(
                CASE
                    WHEN jsonb_typeof(r.core_data) = 'object'::text THEN r.core_data
                    ELSE '{}'::jsonb
                END) c(admission_at text, discharge_at text, medical_record_no text, dpjp text, form_fields jsonb, form_data jsonb)
             CROSS JOIN LATERAL jsonb_to_record(
                CASE
                    WHEN jsonb_typeof(r.subject_json) = 'object'::text THEN r.subject_json
                    ELSE '{}'::jsonb
                END) sj(admission_at text, discharge_at text, dpjp text)
             CROSS JOIN LATERAL jsonb_to_record(
                CASE
                    WHEN jsonb_typeof(c.form_fields) = 'object'::text THEN c.form_fields
                    ELSE '{}'::jsonb
                END) ff("Tanggal Masuk" text, "Tanggal Keluar" text, "No. Rekam Medis" text, "No. RM" text, "DPJP" text, "Dpjp" text)
             CROSS JOIN LATERAL jsonb_to_record(
                CASE
                    WHEN jsonb_typeof(c.form_data) = 'object'::text THEN c.form_data
                    ELSE '{}'::jsonb
                END) fd("Tanggal Masuk" text, "Tanggal Keluar" text, "No. Rekam Medis" text, "No. RM" text, "DPJP" text, "Dpjp" text)
          WHERE r.measurement_grain = 'patient_episode'::text AND r.archived_at IS NULL AND r.status <> 'archived'::text
        ), parsed AS (
         SELECT s_1.id,
            s_1.room_id,
            s_1.profile_year,
            s_1.status,
            s_1.patient_index_id,
            s_1.a,
            s_1.d,
            s_1.a_variants,
            s_1.d_variants,
            s_1.rm_variants,
            s_1.rm,
            s_1.dpjp_variants,
            s_1.dpjp_key,
            aureka_quality.history_iso_day(s_1.a) AS admission_day,
            aureka_quality.history_iso_day(s_1.d) AS discharge_day,
            (EXISTS ( SELECT 1
                   FROM aureka_quality.patient_index p_1
                  WHERE p_1.patient_id = s_1.patient_index_id AND p_1.no_rm = s_1.rm)) AS patient_key_matches
           FROM src s_1
        ), keys AS (
         SELECT parsed.patient_index_id,
            parsed.admission_day,
            parsed.discharge_day,
            count(*) AS n
           FROM parsed
          WHERE parsed.patient_key_matches AND parsed.rm_variants = 1 AND parsed.a_variants = 1 AND parsed.d_variants = 1 AND parsed.discharge_day >= parsed.admission_day
          GROUP BY parsed.patient_index_id, parsed.admission_day, parsed.discharge_day
        ), staff AS (
         SELECT aureka_quality.history_staff_key(staff_directory.display_name) AS k,
            count(*) AS n,
            min(staff_directory.id::text)::uuid AS staff_id
           FROM aureka_quality.staff_directory
          WHERE (staff_directory.profession_group = ANY (ARRAY['Dokter'::text, 'Dokter gigi'::text])) AND staff_directory.directory_status = 'available'::text
          GROUP BY (aureka_quality.history_staff_key(staff_directory.display_name))
        )
 SELECT p.id,
    p.room_id,
    p.profile_year,
    p.status,
    p.patient_index_id,
    p.admission_day,
    p.discharge_day,
        CASE
            WHEN NOT p.patient_key_matches OR p.rm_variants <> 1 THEN 'identity_unverified'::text
            WHEN p.a_variants > 1 OR p.d_variants > 1 THEN 'conflicting_dates'::text
            WHEN p.admission_day IS NULL OR p.discharge_day IS NULL THEN 'incomplete_dates'::text
            WHEN p.discharge_day < p.admission_day THEN 'invalid_sequence'::text
            WHEN k.n <> 1 THEN 'repeated_key'::text
            ELSE 'source_unique'::text
        END AS episode_state,
        CASE
            WHEN p.dpjp_variants = 0 THEN 'missing'::text
            WHEN p.dpjp_variants <> 1 THEN 'conflicting_source'::text
            WHEN COALESCE(s.n, 0::bigint) <> 1 THEN 'master_unmatched_or_ambiguous'::text
            WHEN (EXISTS ( SELECT 1
               FROM aureka_quality.quality_record_staff_attributions a
              WHERE a.record_id = p.id AND (lower(btrim(a.field_key)) = ANY (ARRAY['dpjp'::text, 'dokter penanggung jawab pasien'::text])) AND a.staff_id <> s.staff_id)) THEN 'existing_conflict'::text
            ELSE 'source_exact'::text
        END AS dpjp_state,
        CASE
            WHEN p.dpjp_variants = 1 AND s.n = 1 THEN s.staff_id
            ELSE NULL::uuid
        END AS staff_id,
        CASE
            WHEN p.dpjp_variants = 1 AND s.n = 1 THEN md5(p.dpjp_key)
            ELSE NULL::text
        END AS dpjp_hash
   FROM parsed p
     LEFT JOIN keys k ON k.patient_index_id = p.patient_index_id AND k.admission_day = p.admission_day AND k.discharge_day = p.discharge_day
     LEFT JOIN staff s ON s.k = p.dpjp_key;
CREATE VIEW aureka_quality.approved_canonical_encounter_links WITH (security_invoker=true,security_barrier=true) AS
 SELECT l.record_id,
    e.id AS encounter_id,
    c.room_id,
    c.profile_year,
    e.patient_id,
    e.admission_day,
    e.discharge_day,
    l.reviewed_at
   FROM aureka_quality.canonical_encounter_links l
     JOIN aureka_quality.canonical_encounters e ON e.id = l.encounter_id
     JOIN aureka_quality.historical_record_candidates c ON c.id = l.record_id
  WHERE l.status = 'approved'::text AND c.status = 'validated'::text AND (c.episode_state = ANY (ARRAY['source_unique'::text, 'repeated_key'::text])) AND c.patient_index_id = e.patient_id AND c.admission_day = e.admission_day AND c.discharge_day = e.discharge_day;
REVOKE ALL ON aureka_quality.historical_record_candidates,aureka_quality.approved_canonical_encounter_links FROM PUBLIC;
COMMIT;
