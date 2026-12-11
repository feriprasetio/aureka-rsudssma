-- Transitional set-based queries; verified actor context supplied by Rust only.
-- Read-only invoker functions; never grant direct user execution.
BEGIN;
CREATE FUNCTION aureka_private.quality_import_summary_role(p_owner uuid, p_room bigint)
 RETURNS text
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
 SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id JOIN aureka_auth.auth_users u ON u.id=p.user_id AND u.disabled_at IS NULL
 WHERE p.user_id=p_owner AND p.is_active AND p.deactivated_at IS NULL
 AND NOT coalesce(p.must_change_password,false) AND r.is_active AND r.code IN ('ADMIN','PMKP','PIC')
 AND (r.code IN ('ADMIN','PMKP') OR p.primary_room_id=p_room OR EXISTS (
 SELECT 1 FROM aureka_system.user_room_assignments a WHERE a.user_id=p_owner AND a.room_id=p_room AND a.is_active))
 LIMIT 1
$function$
;
REVOKE ALL ON FUNCTION aureka_private.quality_import_summary_role(uuid,bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_historical_dpjp_for_scope(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_year integer, p_room bigint)
 RETURNS TABLE(record_id uuid, staff_id uuid)
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
 select e.id,e.historical_staff_id from aureka_quality.historical_verified_evidence e
 where p_native_actor is not null and coalesce((p_native_actor IS NOT NULL),false) and coalesce(('hr.read.performance'=ANY(p_native_permissions)),false)
 and coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false)
 and coalesce(('patient.read.clinical_detail'=ANY(p_native_permissions)),false)
 and coalesce(('patient.read.identifiable'=ANY(p_native_permissions)),false)
 and e.profile_year=p_year and (p_room is null or e.room_id=p_room) and (e.room_id=ANY(p_native_rooms)) and e.historical_staff_id is not null
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_historical_dpjp_for_scope(uuid,text,bigint[],text[],integer, bigint) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_historical_reconciliation(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_year integer, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare v_result jsonb; v_hr boolean;
begin
 if p_native_actor is null or not coalesce((p_native_actor IS NOT NULL),false) or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false)
 or p_year is null or p_year not between 2000 and 2100 or not exists(select 1 from public.master_rooms m where m.is_active and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
 then raise exception 'Akses rekonsiliasi ditolak.' using errcode='42501';end if;
 v_hr:=coalesce(('hr.read.performance'=ANY(p_native_permissions)),false);
 with s as materialized (select * from aureka_quality.historical_verified_evidence where profile_year=p_year and (p_room is null or room_id=p_room) and (room_id=ANY(p_native_rooms)))
 select jsonb_build_object('year',p_year,'room_id',p_room,'records',count(*),'ready',count(*) filter(where status='ready'),'validated',count(*) filter(where status='validated'),
 'episode_verified',count(episode_id),'dpjp_verified',case when v_hr then count(historical_staff_id) end,
 'episode_states',(select coalesce(jsonb_agg(jsonb_build_object('state',episode_state,'count',n) order by episode_state),'[]') from (select episode_state,count(*) n from s group by 1) x),
 'dpjp_states',case when v_hr then (select coalesce(jsonb_agg(jsonb_build_object('state',dpjp_state,'count',n) order by dpjp_state),'[]') from (select dpjp_state,count(*) n from s group by 1) x) end)
 into v_result from s;
 return v_result;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_historical_reconciliation(uuid,text,bigint[],text[],integer, bigint) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_clinical_journey_summary(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_year integer, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare result jsonb; v_igd boolean;
begin
 if p_native_actor is null or not coalesce((p_native_actor IS NOT NULL),false)
 or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false)
 or p_year is null or p_year not between 2000 and 2100
 or not exists(select 1 from public.master_rooms m where m.is_active and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
 then raise exception 'Cakupan analisis alur pelayanan tidak tersedia.' using errcode='42501';end if;
 v_igd:= (p_room is null or p_room=6) and coalesce((6=ANY(p_native_rooms)),false)
   and coalesce(('patient.read.clinical_detail'=ANY(p_native_permissions)),false);
 with stage_defs(stage,ord,label) as (values
 ('igd',1,'IGD dan keputusan pelayanan'),('ekg',2,'Pemeriksaan EKG dan stratifikasi Killip'),('lab',3,'Laboratorium'),('radiology',4,'Radiologi'),
 ('intervention',5,'Revaskularisasi / intervensi'),('pharmacy',6,'Farmasi'),('transfer',7,'Transfer dan kesinambungan perawatan'),('visite',8,'Visite dokter spesialis'),('outcome',9,'Luaran klinis dan LOS')),
 profiles as materialized (
 select p.id,p.room_id,p.code,p.title,p.measurement_grain,
 case
 when p.room_id=6 and p.code in ('6.1','6.2','6.3','6.4','6.5','6.6','6.7') then 'igd'
 when p.room_id=26 and p.code in ('26.1','26.2') then 'ekg'
 when p.room_id=9 and p.code in ('9.1','9.2','9.3','9.4','9.5') then 'lab'
 when p.room_id=10 and p.code in ('10.1','10.2','10.3','10.4') then 'radiology'
 when p.room_id=26 and p.code in ('26.3','26.15') then 'intervention'
 when p.room_id=5 and p.code in ('5.1','5.2','5.3','5.4','5.5') then 'pharmacy'
 when p.title ~* '^(Kelengkapan Assessment Pengantar Transfer Pasien dari IGD|Unplanned ICU Transfer|Kestabilan Kondisi Bayi Saat Ditransfer)' then 'transfer'
 when lower(btrim(p.title))='kepatuhan jam visite dokter spesialis' then 'visite'
 when p.room_id=26 and p.code in ('26.8','26.9','26.13','26.14') then 'outcome'
 end stage
 from aureka_quality.indicator_profiles p where p.profile_year=p_year and p.status='published' and p.is_active
 and (p_room is null or p.room_id=p_room) and (p.room_id=ANY(p_native_rooms))
 ), records as materialized (
 select r.id,r.room_id,r.measurement_grain,r.status,r.patient_index_id,r.record_date,r.core_data
 from aureka_quality.quality_records r where r.profile_year=p_year and r.archived_at is null and r.status<>'archived'
 and (p_room is null or r.room_id=p_room) and (r.room_id=ANY(p_native_rooms))
 ), evidence as materialized (
 select e.id,e.episode_id from aureka_quality.historical_verified_evidence e join records r on r.id=e.id where e.episode_id is not null
 ), obs as materialized (
 select p.stage,p.id profile_id,r.id record_id,r.status,r.measurement_grain,e.episode_id,
   (rr.review_status in ('classified','not_required')) response_cleared
 from profiles p join aureka_quality.quality_record_responses rr on rr.indicator_id=p.id
 join records r on r.id=rr.record_id and r.room_id=p.room_id and r.measurement_grain=p.measurement_grain
 left join evidence e on e.id=r.id
 where p.stage is not null
 and (nullif(btrim(rr.response_label),'') is not null or rr.response_code is not null or nullif(btrim(rr.raw_value->>'answer'),'') is not null)
 ), coverage as (
 select s.stage,s.ord,s.label,(select count(*) from profiles p where p.stage=s.stage) profiles,
 (select count(*) from obs o where o.stage=s.stage) observations,
 (select count(distinct record_id) from obs o where o.stage=s.stage) source_records,
 (select count(*) from obs o where o.stage=s.stage and o.status='validated' and o.response_cleared) approved_observations,
 (select count(distinct episode_id) from obs o where o.stage=s.stage and o.measurement_grain='patient_episode') linked_local_episodes,
 (select count(*) from obs o where o.stage=s.stage and o.measurement_grain<>'patient_episode') non_episode_observations
 from stage_defs s
 ), consultation as (
 select count(*) n,
 count(*) filter(where a.match_status='matched_unique_linked' and r.id is not null) linked,
 count(*) filter(where a.match_status='matched_unique_linked' and r.id is not null and a.registration_at is not null and a.consultation_at>=a.registration_at
 and a.calculated_elapsed_minutes is not null and abs(a.calculated_elapsed_minutes-extract(epoch from(a.consultation_at-a.registration_at))/60.0)<1) timed
 from aureka_quality.igd_consultation_audits a left join records r on r.id=a.linked_quality_record_id and r.room_id=6
 where v_igd and a.profile_year=p_year
 ), pathway as (
 select count(*) n,count(*) filter(where a.status='validated') validated,
 count(*) filter(where r.id is not null) source_linked,
 count(*) filter(where e.episode_id is not null) episode_linked
 from aureka_quality.clinical_pathway_audits a left join records r on r.id=a.source_quality_record_id and r.patient_index_id=a.patient_index_id
 left join evidence e on e.id=r.id
 where a.status<>'archived' and a.admission_date>=make_date(p_year,1,1) and a.admission_date<make_date(p_year+1,1,1)
 and (p_room is null or a.room_id=p_room) and (a.room_id=ANY(p_native_rooms))
 ), reviews as (
 select count(*) n,count(*) filter(where a.status='validated') validated,count(*) filter(where r.id is not null) source_linked
 from aureka_quality.clinical_death_audits a left join records r on r.id=a.source_record_id and r.patient_index_id=a.patient_index_id
 where a.status<>'archived' and (a.created_at at time zone 'Asia/Pontianak')::date>=make_date(p_year,1,1)
 and (a.created_at at time zone 'Asia/Pontianak')::date<make_date(p_year+1,1,1)
 and (p_room is null or a.room_id=p_room) and (a.room_id=ANY(p_native_rooms))
 ), stemi as (
 select count(distinct d.id) n,count(distinct d.id) filter(where d.coding_status='validated') validated,
 count(distinct e.episode_id) local_episodes
 from aureka_quality.historical_diagnosis_items d join records r on r.id=d.id left join evidence e on e.id=d.id
 where d.icd10_code in ('I21.0','I21.1','I21.2','I21.3') and not d.review_required
 )
 select jsonb_build_object('year',p_year,'room_id',p_room,'basis','source_coverage_not_patient_sequence_v1',
 'stages',(select jsonb_agg(to_jsonb(c) order by ord) from coverage c),
 'consultation',case when v_igd then (select to_jsonb(c) from consultation c) end,
 'pathway',(select to_jsonb(c) from pathway c),'clinical_review',(select to_jsonb(c) from reviews c),
 'stemi_candidates',(select to_jsonb(c) from stemi c),
 'local_closed_episodes',(select count(*) from evidence),
 'record_count',(select count(*) from records))
 into result;
 return result;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_clinical_journey_summary(uuid,text,bigint[],text[],integer, bigint) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_care_pattern_summary(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room bigint, p_year integer, p_include_ready boolean)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare v_named boolean; v_result jsonb; v_quality_rooms bigint[] := p_native_rooms;
begin
  if p_native_actor is null or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false)
    or not coalesce((p_native_actor IS NOT NULL),false)
    or p_year is null or p_year not between 2000 and 2100
    or not exists(select 1 from public.master_rooms m where (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
  then raise exception 'Akses pola perawatan ditolak.' using errcode='42501'; end if;
  v_named := coalesce(('hr.read.performance'=ANY(p_native_permissions)),false);
  with records as materialized (
    select r.id,r.room_id,r.status,
      coalesce(nullif(btrim(r.core_data->>'discharge_at'),''),nullif(btrim(r.core_data->'form_fields'->>'Tanggal Keluar'),''),nullif(btrim(r.core_data->'form_data'->>'Tanggal Keluar'),'')) discharge_raw
    from aureka_quality.quality_records r
    where r.profile_year=p_year and r.measurement_grain='patient_episode' and r.archived_at is null
      and (r.status='validated' or (p_include_ready is true and r.status='ready'))
      and (p_room is null or r.room_id=p_room) and r.room_id = ANY(v_quality_rooms)
  ), visit_input as (
    select r.id,case lower(btrim(rr.response_label))
        when 'visite hari kerja (06.00-14.00)' then 'Visite hari kerja 06.00–14.00'
        when 'visite hari kerja (diatas 14.00)' then 'Visite hari kerja setelah 14.00'
        when 'visite hari libur' then 'Visite hari libur'
        when 'tidak visite' then 'Tidak visite'
        when 'divisitekan spesialis lain' then 'Divisitekan spesialis lain' end category,
      rr.review_status in ('classified','not_required') as approved
    from records r join aureka_quality.quality_record_responses rr on rr.record_id=r.id
    join aureka_quality.indicator_profiles ip on ip.id=rr.indicator_id and ip.room_id=r.room_id and ip.profile_year=p_year
    where ip.status='published' and ip.is_active and lower(ip.title)='kepatuhan jam visite dokter spesialis'
  ), visits as (
    select id,min(category) category from visit_input
    group by id having bool_and(coalesce(approved,false)) and bool_and(category is not null) and count(distinct category)=1
  ), parsed as (
    select id,
      case when discharge_raw ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}($|[T ])' and pg_catalog.pg_input_is_valid(left(discharge_raw,10),'date')
        then left(discharge_raw,10)::date end as source_date,
      case when discharge_raw ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}[T ][0-9]{2}:[0-9]{2}'
        and substring(discharge_raw,12,5)<>'00:00'
        then case when discharge_raw ~ '(Z|[+-][0-9]{2}:[0-9]{2})$' and pg_catalog.pg_input_is_valid(discharge_raw,'timestamp with time zone')
          then discharge_raw::timestamptz at time zone 'Asia/Pontianak'
          when discharge_raw ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}[T ][0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]+)?)?$'
            and pg_catalog.pg_input_is_valid(discharge_raw,'timestamp without time zone') then discharge_raw::timestamp end
      end as recorded_time
    from records where discharge_raw is not null
  ), discharges as (
    select id,coalesce(recorded_time::date,source_date) discharge_day,extract(hour from recorded_time)::int discharge_hour from parsed
  ), attribution_candidates as (
    select a.record_id,a.staff_id from aureka_quality.quality_record_staff_attributions a join records r on r.id=a.record_id
    where v_named and lower(btrim(a.field_key)) in ('dpjp','dokter penanggung jawab pasien')
    union
    select a.record_id,a.staff_id from aureka_private.native_read_historical_dpjp_for_scope(p_native_actor,p_native_role,p_native_rooms,p_native_permissions,p_year,p_room) a join records r on r.id=a.record_id
    where v_named
  ), attribution as (
    select record_id,min(staff_id::text) staff_id from attribution_candidates group by record_id having count(distinct staff_id)=1
  ), doctor_summary as (
    select d.id,d.display_name,count(*) filter(where v.id is not null) as visite_n,
      count(*) filter(where x.discharge_day is not null) as discharge_n,
      count(*) filter(where x.discharge_hour is not null) as clock_n,
      count(*) filter(where v.category='Visite hari kerja 06.00–14.00') as visit_regular,
      count(*) filter(where v.category='Visite hari kerja setelah 14.00') as visit_late
    from attribution a join aureka_quality.staff_directory d on d.id::text=a.staff_id
    left join visits v on v.id=a.record_id left join discharges x on x.id=a.record_id
    group by d.id,d.display_name
    having count(*) filter(where v.id is not null)>=5 or count(*) filter(where x.discharge_day is not null)>=5
  )
  select jsonb_build_object(
    'allowed',true,'year',p_year,'scope_room_id',p_room,'includes_ready',p_include_ready is true,'named_allowed',v_named,
    'records',(select count(*) from records),'ready_records',(select count(*) from records where status='ready'),
    'visit_source_records',(select count(distinct id) from visit_input),'visit_classified',(select count(*) from visits),
    'discharge_source_records',(select count(*) from discharges),'discharge_dated',(select count(*) from discharges where discharge_day is not null),
    'discharge_timed',(select count(*) from discharges where discharge_hour is not null),
    'attributed_records',case when v_named then (select count(*) from attribution) else null end,
    'visit_categories',coalesce((select jsonb_agg(jsonb_build_object('label',category,'count',n) order by category) from (select category,count(*) n from visits group by category) t),'[]'::jsonb),
    'discharge_days',coalesce((select jsonb_agg(jsonb_build_object('day',weekday_no,'count',n) order by weekday_no) from (select extract(isodow from discharge_day)::int as weekday_no,count(*) n from discharges where discharge_day is not null group by 1) t),'[]'::jsonb),
    'discharge_hours',coalesce((select jsonb_agg(jsonb_build_object('hour',hour_no,'count',n) order by hour_no) from (select discharge_hour as hour_no,count(*) n from discharges where discharge_hour is not null group by 1) t),'[]'::jsonb),
    'doctors',coalesce((select jsonb_agg(jsonb_build_object('staff_id',id,'name',display_name,
      'visite_n',case when visite_n>=5 then visite_n end,'discharge_n',case when discharge_n>=5 then discharge_n end,
      'clock_n',case when clock_n>=5 then clock_n end,'visit_regular',case when visite_n>=5 then visit_regular end,
      'visit_late',case when visite_n>=5 then visit_late end) order by display_name) from doctor_summary),'[]'::jsonb)
  ) into v_result;
  return v_result;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_care_pattern_summary(uuid,text,bigint[],text[],bigint, integer, boolean) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_multidiagnosis_case_mix(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_year integer, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare v_result jsonb;
begin
 if p_native_actor is null or not coalesce((p_native_actor IS NOT NULL),false)
 or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false)
 or p_year is null or p_year not between 2000 and 2100
 or not exists(select 1 from public.master_rooms m where m.is_active and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
 then raise exception 'Akses analitik diagnosis ditolak.' using errcode='42501';end if;
 with records_base as materialized (
  select r.id,r.room_id,r.status,r.patient_index_id
  from aureka_quality.quality_records r
  where r.profile_year=p_year and r.measurement_grain='patient_episode' and r.archived_at is null and r.status<>'archived' and (p_room is null or r.room_id=p_room) and r.room_id=any((select p_native_rooms)::bigint[])
 ), records as materialized (
  select b.id,b.room_id,b.status,b.patient_index_id,p.dob,p.diagnosis_documents
  from records_base b join aureka_private.episode_diagnosis_read_projection p on p.record_id=b.id
  union all
  select b.id,b.room_id,b.status,b.patient_index_id,x.dob,x.diagnosis_documents
  from records_base b join aureka_quality.quality_records r on r.id=b.id
  cross join lateral aureka_private.project_episode_diagnosis(r.core_data,r.subject_json) x
  where not exists(select 1 from aureka_private.episode_diagnosis_read_projection p where p.record_id=b.id)
 ), diagnosis_docs as materialized (
  select r.id,r.patient_index_id,x.document from records r cross join lateral (
   select distinct btrim(v) document from unnest(r.diagnosis_documents) u(v) where nullif(btrim(v),'') is not null
  ) x
 ), expanded_docs as materialized (
  select d.document,t.term,t.review_required from (select distinct document from diagnosis_docs) d
  cross join lateral aureka_quality.expand_clinical_diagnoses(d.document) t
 ), diagnosis_keys as (
  select d.id,aureka_quality.nara_normalize_diagnosis(t.term) diagnosis_key,bool_or(t.review_required) review_required
  from diagnosis_docs d join expanded_docs t on t.document=d.document
  where not exists(select 1 from aureka_quality.patient_index p where p.patient_id=d.patient_index_id and lower(btrim(p.nama_pasien))=lower(btrim(t.term)))
  group by d.id,aureka_quality.nara_normalize_diagnosis(t.term)
 ), items as materialized (
  select k.id,k.review_required,
   case when not k.review_required and d.mapping_status in ('validated','proposed') and d.icd10_code ~ '^[A-Z][0-9]{2}(\.[0-9])?$' then d.icd10_code else null end icd10_code,
   case when not k.review_required and d.mapping_status in ('validated','proposed') then d.icd10_title else null end icd10_title,
   case when k.review_required then 'context_review' else coalesce(d.mapping_status,'unmapped') end coding_status
  from diagnosis_keys k left join aureka_quality.nara_icd10_dictionary d on d.diagnosis_key=k.diagnosis_key
 ),
 -- Verify existing episode evidence only for relevant patients. Uniqueness still
 -- includes every nonarchived record of each relevant patient across rooms/years.
 target_evidence as materialized (
  select h.record_id id,h.episode_id,h.patient_id,h.admission_day,h.discharge_day
  from aureka_quality.historical_episode_evidence h join records r on r.id=h.record_id and r.patient_index_id=h.patient_id
 ), relevant_keys as materialized (
  select distinct patient_id,admission_day,discharge_day from target_evidence
 ), source_values as materialized (
  select q.id,q.patient_index_id,
    ARRAY[c.admission_at,ff."Tanggal Masuk",fd."Tanggal Masuk",sj.admission_at] aa,
    ARRAY[c.discharge_at,ff."Tanggal Keluar",fd."Tanggal Keluar",sj.discharge_at] dd,
    ARRAY[c.medical_record_no,ff."No. Rekam Medis",ff."No. RM",fd."No. Rekam Medis",fd."No. RM"] rr
  from aureka_quality.quality_records q join relevant_keys t on t.patient_id=q.patient_index_id and t.admission_day=aureka_quality.history_iso_day(coalesce(nullif(btrim(q.core_data->>'admission_at'),''),nullif(btrim(q.core_data->'form_fields'->>'Tanggal Masuk'),''),nullif(btrim(q.core_data->'form_data'->>'Tanggal Masuk'),''),nullif(btrim(q.subject_json->>'admission_at'),''))) and t.discharge_day=aureka_quality.history_iso_day(coalesce(nullif(btrim(q.core_data->>'discharge_at'),''),nullif(btrim(q.core_data->'form_fields'->>'Tanggal Keluar'),''),nullif(btrim(q.core_data->'form_data'->>'Tanggal Keluar'),''),nullif(btrim(q.subject_json->>'discharge_at'),'')))
  cross join lateral jsonb_to_record(case when jsonb_typeof(q.core_data)='object' then q.core_data else '{}'::jsonb end) c(admission_at text,discharge_at text,medical_record_no text,form_fields jsonb,form_data jsonb)
  cross join lateral jsonb_to_record(case when jsonb_typeof(q.subject_json)='object' then q.subject_json else '{}'::jsonb end) sj(admission_at text,discharge_at text)
  cross join lateral jsonb_to_record(case when jsonb_typeof(c.form_fields)='object' then c.form_fields else '{}'::jsonb end) ff("Tanggal Masuk" text,"Tanggal Keluar" text,"No. Rekam Medis" text,"No. RM" text)
  cross join lateral jsonb_to_record(case when jsonb_typeof(c.form_data)='object' then c.form_data else '{}'::jsonb end) fd("Tanggal Masuk" text,"Tanggal Keluar" text,"No. Rekam Medis" text,"No. RM" text)
  where q.measurement_grain='patient_episode' and q.archived_at is null and q.status<>'archived' and q.patient_index_id is not null
 ), parsed as materialized (
  select s.id,s.patient_index_id,
    aureka_quality.history_iso_day((select btrim(v) from unnest(s.aa) with ordinality u(v,n) where nullif(btrim(v),'') is not null order by n limit 1)) admission_day,
    aureka_quality.history_iso_day((select btrim(v) from unnest(s.dd) with ordinality u(v,n) where nullif(btrim(v),'') is not null order by n limit 1)) discharge_day,
    aureka_quality.normalize_no_rm((select btrim(v) from unnest(s.rr) with ordinality u(v,n) where nullif(btrim(v),'') is not null order by n limit 1)) rm,
    (select count(distinct aureka_quality.history_iso_day(v)) from unnest(s.aa) u(v) where nullif(btrim(v),'') is not null) a_variants,
    (select count(distinct aureka_quality.history_iso_day(v)) from unnest(s.dd) u(v) where nullif(btrim(v),'') is not null) d_variants,
    (select count(distinct aureka_quality.normalize_no_rm(v)) from unnest(s.rr) u(v) where nullif(btrim(v),'') is not null) rm_variants
  from source_values s
 ), eligible as materialized (
  select s.id,s.patient_index_id,s.admission_day,s.discharge_day from parsed s
  join aureka_quality.patient_index p on p.patient_id=s.patient_index_id and p.no_rm=s.rm
  where s.rm_variants=1 and s.a_variants=1 and s.d_variants=1 and s.discharge_day>=s.admission_day
 ), eligible_unique as materialized (
  select c.*,count(*) over(partition by patient_index_id,admission_day,discharge_day) key_count
  from eligible c
 ), evidence as materialized (
  select h.record_id id,h.episode_id,h.admission_day,h.discharge_day
  from eligible_unique c join aureka_quality.historical_episode_evidence h
  on h.record_id=c.id and h.patient_id=c.patient_index_id and h.admission_day=c.admission_day and h.discharge_day=c.discharge_day
  where c.key_count=1 and h.record_id in (select id from target_evidence)
 ),
 age_data as (
  select r.id,case when r.dob<=e.admission_day and extract(year from age(e.admission_day,r.dob)) between 0 and 120 then extract(year from age(e.admission_day,r.dob))::int end age_years
  from records r join evidence e on e.id=r.id
 ), age_bands as (
  select id,case when age_years<1 then '<1' when age_years<5 then '1–4' when age_years<18 then '5–17' when age_years<45 then '18–44' when age_years<65 then '45–64' else '65+' end band
  from age_data where age_years is not null
 ), codes as (
  select id,icd10_code,min(icd10_title) title,bool_or(coding_status='validated') validated
  from items where icd10_code is not null group by 1,2
 ), per_record as (
  select id,count(*) terms,count(distinct icd10_code) codes from items group by id
 ), grouped as (
  select c.icd10_code code,min(c.title) title,count(*) n,count(*) filter(where c.validated) validated_n,count(*) filter(where not c.validated) proposed_n,
  count(e.episode_id) closed_n,
  round(avg((e.discharge_day-e.admission_day)::numeric),2) mean_los,
  round((percentile_cont(.5) within group(order by e.discharge_day-e.admission_day) filter(where e.episode_id is not null))::numeric,2) median_los,
  round((percentile_cont(.25) within group(order by e.discharge_day-e.admission_day) filter(where e.episode_id is not null))::numeric,2) p25_los,
  round((percentile_cont(.75) within group(order by e.discharge_day-e.admission_day) filter(where e.episode_id is not null))::numeric,2) p75_los
  from codes c left join evidence e on e.id=c.id group by c.icd10_code having count(*)>=5
 ), age_groups as (
  select a.band,c.icd10_code code,count(*) n,round(avg((e.discharge_day-e.admission_day)::numeric),2) mean_los
  from age_bands a join codes c on c.id=a.id join evidence e on e.id=a.id
  group by a.band,c.icd10_code having count(*)>=5 order by count(*) desc,a.band,c.icd10_code limit 100
 ), unit_groups as (
  select m.name unit,c.icd10_code code,count(*) n,count(e.episode_id) closed_n,
   round(avg((e.discharge_day-e.admission_day)::numeric),2) mean_los
  from codes c join records r on r.id=c.id join public.master_rooms m on m.id=r.room_id left join evidence e on e.id=c.id
  group by m.name,c.icd10_code having count(*)>=5 order by count(*) desc,m.name,c.icd10_code limit 100
 )
 select jsonb_build_object('year',p_year,'room_id',p_room,'records',(select count(*) from records),
 'records_with_terms',(select count(*) from per_record),'terms',(select count(*) from items),
 'records_multi_diagnosis',(select count(*) from per_record where terms>1),
 'coded_records',(select count(*) from per_record where codes>0),
 'coded_terms',(select count(*) from items where icd10_code is not null),
 'validated_terms',(select count(*) from items where icd10_code is not null and coding_status='validated'),
 'proposed_terms',(select count(*) from items where icd10_code is not null and coding_status='proposed'),
 'context_review_terms',(select count(*) from items where review_required),
 'unmapped_terms',(select count(*) from items where icd10_code is null and not review_required),
 'closed_source_verified',(select count(*) from evidence),
 'multi_code_records',(select count(*) from per_record where codes>1),
 'top_codes',coalesce((select jsonb_agg(jsonb_build_object('code',code,'title',title,'n',n,'validated_n',validated_n,'proposed_n',proposed_n,'closed_n',closed_n,
 'mean_los',case when closed_n>=5 then mean_los end,'median_los',case when closed_n>=5 then median_los end,'p25_los',case when closed_n>=5 then p25_los end,'p75_los',case when closed_n>=5 then p75_los end) order by n desc,code) from (select * from grouped order by n desc,code limit 50) g),'[]'),
 'unit_groups',coalesce((select jsonb_agg(jsonb_build_object('unit',unit,'code',code,'n',n,'closed_n',closed_n,'mean_los',case when closed_n>=5 then mean_los end) order by n desc,unit,code) from unit_groups),'[]'),
 'age_known_closed',(select count(*) from age_bands),
 'age_groups',coalesce((select jsonb_agg(to_jsonb(g) order by n desc,band,code) from age_groups g),'[]'),
 'minimum_group',5,'basis','all_nonarchived_records_including_unvalidated','method','multi_label_descriptive_v1')
 into v_result;
 return v_result;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_multidiagnosis_case_mix(uuid,text,bigint[],text[],integer, bigint) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_patient_record_analytics(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room bigint, p_year integer)
 RETURNS jsonb
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '20s'
AS $function$
with allowed as (
  select coalesce(array_agg(r.id), '{}'::bigint[]) as room_ids
  from public.master_rooms r
  where p_native_actor is not null
    and coalesce((p_native_actor IS NOT NULL),false)
    and coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false)
    and (r.id=ANY(p_native_rooms))
    and (p_room is null or r.id = p_room)
),
records_base as materialized (
 select q.id,q.room_id,r.name as unit_name,q.patient_index_id,coalesce(q.record_date,q.created_at::date) episode_date
 from aureka_quality.quality_records q join public.master_rooms r on r.id=q.room_id cross join allowed a
 where q.room_id=any(a.room_ids) and q.profile_year=p_year and p_year between 2000 and 2100
 and q.measurement_grain='patient_episode' and q.archived_at is null and q.status<>'archived'
), source as materialized (
 select b.*,p.diagnosis_documents,p.mrn_normalized,p.is_inpatient,p.discharge_present,p.los_days
 from records_base b join aureka_private.episode_diagnosis_read_projection p on p.record_id=b.id
 where p.discharge_present is not null
 union all
 select b.*,d.diagnosis_documents,m.mrn_normalized,m.is_inpatient,m.discharge_present,m.los_days
 from records_base b join aureka_quality.quality_records q on q.id=b.id
 cross join lateral aureka_private.project_episode_diagnosis(q.core_data,q.subject_json) d
 cross join lateral aureka_private.project_episode_metrics(q.core_data) m
 where not exists(select 1 from aureka_private.episode_diagnosis_read_projection p where p.record_id=b.id and p.discharge_present is not null)
), calculated as (
 select id,room_id,unit_name,episode_date,is_inpatient,discharge_present,mrn_normalized,los_days
 from source
),
monthly as (
  select
    m.month_no,
    count(c.id)::integer as episode_count
  from generate_series(1, 12) as m(month_no)
  left join calculated c
    on extract(year from c.episode_date)::integer = p_year
   and extract(month from c.episode_date)::integer = m.month_no
  group by m.month_no
),
-- Reuse the already scoped source; do not scan the full historical view again.
diagnosis_docs as materialized (
 select s.id,s.patient_index_id,x.document
 from source s cross join lateral (
  select distinct btrim(v) document from unnest(s.diagnosis_documents) u(v)
  where nullif(btrim(v),'') is not null
 ) x
), expanded_docs as materialized (
 select d.document,t.term,t.review_required
 from (select distinct document from diagnosis_docs) d
 cross join lateral aureka_quality.expand_clinical_diagnoses(d.document) t
), diagnosis_keys as (
 select d.id,aureka_quality.nara_normalize_diagnosis(t.term) diagnosis_key,bool_or(t.review_required) review_required
 from diagnosis_docs d join expanded_docs t on t.document=d.document
 where not exists(select 1 from aureka_quality.patient_index p where p.patient_id=d.patient_index_id and lower(btrim(p.nama_pasien))=lower(btrim(t.term)))
 group by d.id,aureka_quality.nara_normalize_diagnosis(t.term)
), diagnosis_items as materialized (
 select k.id,
 case when not k.review_required and d.mapping_status in ('validated','proposed') and d.icd10_code ~ '^[A-Z][0-9]{2}(\.[0-9])?$' then d.icd10_code else null end icd10_code,
 case when not k.review_required and d.mapping_status in ('validated','proposed') then d.icd10_title else null end icd10_title
 from diagnosis_keys k left join aureka_quality.nara_icd10_dictionary d on d.diagnosis_key=k.diagnosis_key
),
split_codes as (
 select distinct d.id,d.icd10_code code,coalesce(d.icd10_title,d.icd10_code) diagnosis
 from diagnosis_items d
 where d.icd10_code is not null
), top_icd10 as (
 select code,min(diagnosis) diagnosis,count(distinct id)::integer episode_count
 from split_codes group by code having count(distinct id)>=5 order by count(distinct id) desc,code limit 10
),
unit_summary as (
  select
    room_id,
    unit_name,
    count(*)::integer as episode_count,
    count(*) filter (where is_inpatient)::integer as inpatient_count,
    count(*) filter (where is_inpatient and discharge_present)::integer as discharged_count,
    count(*) filter (where is_inpatient and not discharge_present)::integer as active_count,
    round(avg(los_days)::numeric, 2) as average_los,
    count(los_days)::integer as los_count
  from calculated
  group by room_id, unit_name
),
los_bands as (
  select
    b.band_order,
    b.label,
    count(c.id)::integer as episode_count
  from (values
    (1, '0 hari'),
    (2, '1–3 hari'),
    (3, '4–7 hari'),
    (4, '8–14 hari'),
    (5, '15 hari atau lebih')
  ) as b(band_order, label)
  left join calculated c on
    (b.band_order = 1 and c.los_days = 0)
    or (b.band_order = 2 and c.los_days between 1 and 3)
    or (b.band_order = 3 and c.los_days between 4 and 7)
    or (b.band_order = 4 and c.los_days between 8 and 14)
    or (b.band_order = 5 and c.los_days >= 15)
  group by b.band_order, b.label
)
select jsonb_build_object(
  'allowed', (select cardinality(room_ids) > 0 from allowed),
  'year', p_year,
  'scope_room_id', p_room,
  'episodes', (select count(*)::integer from calculated),
  'unique_patients', (select count(distinct mrn_normalized)::integer from calculated where mrn_normalized is not null),
  'inpatient_episodes', (select count(*)::integer from calculated where is_inpatient),
  'discharged_inpatients', (select count(*)::integer from calculated where is_inpatient and discharge_present),
  'active_inpatients', (select count(*)::integer from calculated where is_inpatient and not discharge_present),
  'valid_mrn', (select count(*)::integer from calculated where mrn_normalized is not null),
  'invalid_mrn', (select count(*)::integer from calculated where mrn_normalized is null),
  'diagnosis_available', (select count(distinct d.id)::integer from diagnosis_items d),
  'diagnosis_missing', (select count(*)::integer from calculated)-(select count(distinct d.id)::integer from diagnosis_items d),
  'icd10_coded', (select count(distinct id)::integer from split_codes),
  'diagnosis_uncoded', (select count(distinct d.id)::integer from diagnosis_items d)-(select count(distinct id)::integer from split_codes),
  'los_count', (select count(*)::integer from calculated where los_days is not null),
  'average_los', (select round(avg(los_days)::numeric, 2) from calculated where los_days is not null),
  'monthly', (
    select coalesce(
      jsonb_agg(jsonb_build_object('month', month_no, 'count', episode_count) order by month_no),
      '[]'::jsonb
    ) from monthly
  ),
  'top_icd10', (
    select coalesce(
      jsonb_agg(jsonb_build_object('code', code, 'diagnosis', diagnosis, 'count', episode_count) order by episode_count desc, code),
      '[]'::jsonb
    ) from top_icd10
  ),
  'los_bands', (
    select coalesce(
      jsonb_agg(jsonb_build_object('label', label, 'count', episode_count) order by band_order),
      '[]'::jsonb
    ) from los_bands
  ),
  'units', (
    select coalesce(
      jsonb_agg(jsonb_build_object(
        'unit', unit_name,
        'episodes', episode_count,
        'inpatient', inpatient_count,
        'discharged', discharged_count,
        'active', active_count,
        'average_los', average_los,
        'los_count', los_count
      ) order by episode_count desc, unit_name),
      '[]'::jsonb
    ) from unit_summary
  )
);
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_patient_record_analytics(uuid,text,bigint[],text[],bigint, integer) FROM PUBLIC;

COMMIT;
