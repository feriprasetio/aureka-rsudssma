-- Native SQL compatibility helpers for set-based historical analytics.
-- Rust counterparts remain authoritative for direct application processing.
-- Do not expose raw diagnosis terms or documents outside restricted services.
BEGIN;
CREATE FUNCTION aureka_private.project_episode_diagnosis(p_core jsonb, p_subject jsonb)
 RETURNS TABLE(dob date, diagnosis_documents text[])
 LANGUAGE sql
 SECURITY INVOKER
 IMMUTABLE
 SET search_path TO ''
AS $function$
 SELECT aureka_quality.history_iso_day(coalesce(nullif(btrim(ff."Tanggal Lahir"),''),nullif(btrim(fd."Tanggal Lahir"),''))),
 ARRAY[c.diagnosis,sj.diagnosis,ff."Diagnosa Tegak",fd."Diagnosa Tegak",ff."Diagnosa IGD",fd."Diagnosa IGD",ff."Diagnosa Primer",fd."Diagnosa Primer",ff."Diagnosa Utama",fd."Diagnosa Utama",ff."Diagnosa",fd."Diagnosa",ff."Diagnosa Operasi",fd."Diagnosa Operasi",ff."Diagnosa Sekunder",fd."Diagnosa Sekunder",ff."Diagnosis Sekunder",fd."Diagnosis Sekunder",ff."Diagnosa Pasien",fd."Diagnosa Pasien",ff."Diagnosis Medis",fd."Diagnosis Medis"]
 FROM jsonb_to_record(case when jsonb_typeof(p_core)='object' then p_core else '{}'::jsonb end) c(diagnosis text,form_fields jsonb,form_data jsonb)
 CROSS JOIN LATERAL jsonb_to_record(case when jsonb_typeof(p_subject)='object' then p_subject else '{}'::jsonb end) sj(diagnosis text)
 CROSS JOIN LATERAL jsonb_to_record(case when jsonb_typeof(c.form_fields)='object' then c.form_fields else '{}'::jsonb end) ff("Tanggal Lahir" text,"Diagnosa Tegak" text,"Diagnosa IGD" text,"Diagnosa Primer" text,"Diagnosa Utama" text,"Diagnosa" text,"Diagnosa Operasi" text,"Diagnosa Sekunder" text,"Diagnosis Sekunder" text,"Diagnosa Pasien" text,"Diagnosis Medis" text)
 CROSS JOIN LATERAL jsonb_to_record(case when jsonb_typeof(c.form_data)='object' then c.form_data else '{}'::jsonb end) fd("Tanggal Lahir" text,"Diagnosa Tegak" text,"Diagnosa IGD" text,"Diagnosa Primer" text,"Diagnosa Utama" text,"Diagnosa" text,"Diagnosa Operasi" text,"Diagnosa Sekunder" text,"Diagnosis Sekunder" text,"Diagnosa Pasien" text,"Diagnosis Medis" text);
$function$
;
REVOKE ALL ON FUNCTION aureka_private.project_episode_diagnosis(jsonb,jsonb) FROM PUBLIC;

CREATE FUNCTION aureka_quality.nara_normalize_diagnosis(p_label text)
 RETURNS text
 LANGUAGE sql
 SECURITY INVOKER
 IMMUTABLE STRICT
 SET search_path TO ''
AS $function$
  select nullif(
    pg_catalog.btrim(
      pg_catalog.regexp_replace(pg_catalog.lower(p_label), '[^[:alnum:]]+', ' ', 'g')
    ),
    ''
  );
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.nara_normalize_diagnosis(text) FROM PUBLIC;

CREATE FUNCTION aureka_quality.split_clinical_diagnoses(p_text text)
 RETURNS TABLE(term text, review_required boolean)
 LANGUAGE plpgsql
 SECURITY INVOKER
 IMMUTABLE
 SET search_path TO ''
AS $function$
declare buf text:=''; ch text; nxt text; prev text; depth integer:=0; i integer; parts text[]:='{}'; part text; hold text:=''; uncertain boolean;
begin
 if p_text is null or length(btrim(p_text))<2 or length(p_text)>4000 then return;end if;
 if p_text ~ '[0-9]{6,}' or p_text ~* '(NIK|NO[. ]*RM|NOMOR REKAM MEDIS|MRN|TELP|TELEPON|EMAIL|NAMA PASIEN|ATAS NAMA|PASIEN BERNAMA)[[:space:]:#=-]' or p_text ~* '(^|[^[:alpha:]])(TN|NY|NN|BP|BAPAK|IBU)[.[:space:]]' then return;end if;
 uncertain:=p_text ~* '(^|[^[:alnum:]])(ddx?|diagnosis banding|diagnosa banding|suspek|suspect(ed)?|r/o|rule out|kemungkinan|belum pasti|negatif|disangkal|tidak ada)([^[:alnum:]]|$)';
 for i in 1..length(p_text) loop
  ch:=substr(p_text,i,1);nxt:=substr(p_text,i+1,1);prev:=case when i>1 then substr(p_text,i-1,1) else '' end;
  if ch='(' or ch='[' then depth:=depth+1;end if;
  if ch=')' or ch=']' then depth:=greatest(0,depth-1);end if;
  if depth=0 and (ch in (';',E'\n',E'\r','•') or (ch in (',','+') and not (prev ~ '[0-9]' and nxt ~ '[0-9]'))) then
    if btrim(buf)<>'' then parts:=array_append(parts,btrim(buf));end if;buf:='';
  else buf:=buf||ch;end if;
 end loop;
 if btrim(buf)<>'' then parts:=array_append(parts,btrim(buf));end if;
 foreach part in array parts loop
  part:=btrim(regexp_replace(part,'^[[:space:]]*([0-9]{1,2}[.)][[:space:]]+|[-*][[:space:]]+|diagnos[ai][[:space:]]+(utama|sekunder|primer|tambahan)[[:space:]]*:[[:space:]]*)','','i'));
  if part='' then continue;end if;
  if hold<>'' and part ~* '^(stage|stadium|grade|derajat|tipe|type|kelas|class|ec[.]?|e/c|a/i|due to|akibat|dengan|without|tanpa|post|status post)([[:space:]]|$)' then hold:=hold||' '||part;continue;end if;
  if hold<>'' then
    if length(hold) between 2 and 120 and hold ~ '[[:alpha:]]' then term:=hold;review_required:=uncertain or hold ~* '(^|[^[:alnum:]])(ddx?|suspek|suspect(ed)?|r/o|rule out)([^[:alnum:]]|$)';return next;end if;
  end if;
  hold:=part;
 end loop;
 if length(hold) between 2 and 120 and hold ~ '[[:alpha:]]' then term:=hold;review_required:=uncertain or hold ~* '(^|[^[:alnum:]])(ddx?|suspek|suspect(ed)?|r/o|rule out)([^[:alnum:]]|$)';return next;end if;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.split_clinical_diagnoses(text) FROM PUBLIC;

CREATE FUNCTION aureka_quality.cached_clinical_diagnoses(p_text text)
 RETURNS TABLE(term text, review_required boolean)
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare v jsonb;
begin
 if p_text is null then return;end if;
 select c.terms into v from aureka_quality.diagnosis_split_cache c where c.document_hash=encode(sha256(convert_to(btrim(p_text),'UTF8')),'hex');
 if found then return query select t.term,t.review_required from jsonb_to_recordset(v) as t(term text,review_required boolean);
 else return query select t.term,t.review_required from aureka_quality.split_clinical_diagnoses(p_text) t;end if;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.cached_clinical_diagnoses(text) FROM PUBLIC;

CREATE FUNCTION aureka_quality.expand_clinical_diagnoses(p_text text)
 RETURNS TABLE(term text, review_required boolean)
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare r record; pieces text[]; v text;
begin
 for r in select * from aureka_quality.cached_clinical_diagnoses(p_text) loop
  if not r.review_required and r.term !~* '(^|[^[:alnum:]])(susp|suspek|suspect(ed)?|ddx?|rule out|r/o|observasi|obs)([^[:alnum:]]|$)'
   and r.term !~ '[()]' and not exists(select 1 from aureka_quality.nara_icd10_dictionary d where d.diagnosis_key=aureka_quality.nara_normalize_diagnosis(r.term)) then
   pieces:=regexp_split_to_array(r.term,'[[:space:]]+(dan|and)[[:space:]]+','i');
   if cardinality(pieces)>1 and not exists(select 1 from unnest(pieces) p where not exists(select 1 from aureka_quality.nara_icd10_dictionary d where d.diagnosis_key=aureka_quality.nara_normalize_diagnosis(p) and d.mapping_status in ('proposed','validated') and d.icd10_code is not null)) then
    foreach v in array pieces loop term:=btrim(v);review_required:=false;return next;end loop;continue;
   end if;
  end if;
  term:=r.term;review_required:=r.review_required or r.term ~* '(^|[^[:alnum:]])(susp|suspek|suspect(ed)?|ddx?|rule out|r/o|observasi|obs)([^[:alnum:]]|$)';return next;
 end loop;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.expand_clinical_diagnoses(text) FROM PUBLIC;
CREATE VIEW aureka_quality.historical_diagnosis_items WITH (security_invoker=true,security_barrier=true) AS
 WITH source_docs AS (
         SELECT r.id,
            r.room_id,
            r.profile_year,
            r.patient_index_id,
            r.status,
            p.diagnosis_documents
           FROM aureka_quality.quality_records r
             JOIN aureka_private.episode_diagnosis_read_projection p ON p.record_id = r.id
          WHERE r.measurement_grain = 'patient_episode'::text AND r.archived_at IS NULL AND r.status <> 'archived'::text
        UNION ALL
         SELECT r.id,
            r.room_id,
            r.profile_year,
            r.patient_index_id,
            r.status,
            p.diagnosis_documents
           FROM aureka_quality.quality_records r
             CROSS JOIN LATERAL aureka_private.project_episode_diagnosis(r.core_data, r.subject_json) p(dob, diagnosis_documents)
          WHERE r.measurement_grain = 'patient_episode'::text AND r.archived_at IS NULL AND r.status <> 'archived'::text AND NOT (EXISTS ( SELECT 1
                   FROM aureka_private.episode_diagnosis_read_projection x
                  WHERE x.record_id = r.id))
        ), doc AS (
         SELECT r.id,
            r.room_id,
            r.profile_year,
            r.patient_index_id,
            r.status,
            x.document
           FROM source_docs r
             CROSS JOIN LATERAL ( SELECT DISTINCT btrim(u.v) AS document
                   FROM unnest(r.diagnosis_documents) u(v)
                  WHERE NULLIF(btrim(u.v), ''::text) IS NOT NULL) x
        ), split AS (
         SELECT d_1.id,
            d_1.room_id,
            d_1.profile_year,
            d_1.patient_index_id,
            d_1.status,
            t.term,
            t.review_required
           FROM doc d_1
             CROSS JOIN LATERAL aureka_quality.expand_clinical_diagnoses(d_1.document) t(term, review_required)
          WHERE NOT (EXISTS ( SELECT 1
                   FROM aureka_quality.patient_index p
                  WHERE p.patient_id = d_1.patient_index_id AND lower(btrim(p.nama_pasien)) = lower(btrim(t.term))))
        ), keys AS (
         SELECT split.id,
            split.room_id,
            split.profile_year,
            split.patient_index_id,
            split.status,
            aureka_quality.nara_normalize_diagnosis(split.term) AS diagnosis_key,
            min(split.term) AS term,
            bool_or(split.review_required) AS review_required
           FROM split
          GROUP BY split.id, split.room_id, split.profile_year, split.patient_index_id, split.status, (aureka_quality.nara_normalize_diagnosis(split.term))
        )
 SELECT k.id,
    k.room_id,
    k.profile_year,
    k.patient_index_id,
    k.status,
    k.diagnosis_key,
    k.term,
    k.review_required,
        CASE
            WHEN NOT k.review_required AND (d.mapping_status = ANY (ARRAY['validated'::text, 'proposed'::text])) AND d.icd10_code ~ '^[A-Z][0-9]{2}(\.[0-9])?$'::text THEN d.icd10_code
            ELSE NULL::text
        END AS icd10_code,
        CASE
            WHEN NOT k.review_required AND (d.mapping_status = ANY (ARRAY['validated'::text, 'proposed'::text])) THEN d.icd10_title
            ELSE NULL::text
        END AS icd10_title,
        CASE
            WHEN k.review_required THEN 'context_review'::text
            ELSE COALESCE(d.mapping_status, 'unmapped'::text)
        END AS coding_status
   FROM keys k
     LEFT JOIN aureka_quality.nara_icd10_dictionary d ON d.diagnosis_key = k.diagnosis_key;
REVOKE ALL ON aureka_quality.historical_diagnosis_items FROM PUBLIC;
COMMIT;
