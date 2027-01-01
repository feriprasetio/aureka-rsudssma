-- Private invoker SQL; no direct grants. Requires previous historical query dependencies.
BEGIN;
CREATE FUNCTION aureka_quality.patient_directory_episode_fields(core jsonb)
 RETURNS TABLE(no_rm text, nama_pasien text, admission text, discharge text, diagnosis text, dpjp text, los text, rawat_inap boolean)
 LANGUAGE sql
 IMMUTABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
  select
    coalesce(core->>'medical_record_no', f->>'No. Rekam Medis', f->>'No. RM'),
    coalesce(nullif(btrim(core->>'patient_name'), ''), nullif(btrim(f->>'Nama Pasien'), '')),
    coalesce(nullif(btrim(core->>'admission_at'), ''), nullif(btrim(f->>'Tanggal Masuk'), ''),
             nullif(btrim(f->>'Waktu Masuk'), ''), nullif(btrim(f->>'Tanggal Dilayani'), '')),
    coalesce(nullif(btrim(core->>'discharge_at'), ''), nullif(btrim(f->>'Tanggal Keluar'), '')),
    coalesce(nullif(btrim(core->>'diagnosis'), ''), nullif(btrim(f->>'Diagnosa Tegak'), ''),
             nullif(btrim(f->>'Diagnosa IGD'), ''), nullif(btrim(f->>'Diagnosa'), ''),
             nullif(btrim(f->>'Diagnosa Operasi'), '')),
    coalesce(nullif(btrim(core->>'dpjp'), ''), nullif(btrim(f->>'DPJP'), ''), nullif(btrim(f->>'Dpjp'), ''),
             nullif(btrim(f->>'Nama Dokter'), ''), nullif(btrim(f->>'Dokter Umum'), ''), nullif(btrim(f->>'Petugas'), ''),
             nullif(btrim(f->>'Nama Terapis'), ''), nullif(btrim(f->>'Nutrisionis'), '')),
    coalesce(core->>'los_days', core->'calculated_fields'->>'Length of Stay',
             core->'calculated_fields'->>'Lenght of Stay', f->>'Length of Stay', f->>'Lenght of Stay'),
    (core ? 'discharge_at' or f ? 'Tanggal Keluar')
  from (select coalesce(core->'form_fields', core->'form_data', '{}'::jsonb) as f) fields;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.patient_directory_episode_fields(jsonb) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_patient_directory_detail(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_id uuid, p_room bigint, p_invalid boolean)
 RETURNS jsonb
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
  with allowed as (
    select r.id, r.name
    from public.master_rooms r
    where p_native_actor is not null
      and coalesce((p_native_actor IS NOT NULL), false)
      and coalesce(('patient.read.identifiable'=ANY(p_native_permissions)), false)
      and coalesce(('patient.read.clinical_detail'=ANY(p_native_permissions)), false)
      and coalesce(('patient.read.quality_profile'=ANY(p_native_permissions)), false)
      and (p_room is null or r.id = p_room)
      and (r.id=ANY(p_native_rooms))
  ), patient as (
    select p.patient_id, p.no_rm
    from aureka_quality.patient_index p
    where not p_invalid and p.patient_id = p_id and p.room_ids && array(select id from allowed)
  ), visits as (
    select q.id, r.name as unit, q.record_date, q.created_at,
           coalesce(d.admission, q.record_date::text) as masuk, d.discharge as keluar,
           d.diagnosis, d.dpjp, d.los, d.rawat_inap
    from allowed r
    join aureka_quality.quality_records q on q.room_id = r.id
    cross join lateral aureka_quality.patient_directory_episode_fields(q.core_data) d
    where q.measurement_grain = 'patient_episode' and q.archived_at is null and q.status <> 'archived'
      and (
        (p_invalid and q.id = p_id and aureka_quality.normalize_no_rm(d.no_rm) is null)
        or (not p_invalid and (
          q.patient_index_id = (select patient_id from patient)
          or (q.patient_index_id is null and aureka_quality.normalize_no_rm(d.no_rm) = (select no_rm from patient))
        ))
      )
  )
  select jsonb_build_object(
    'diagnosis_terakhir', (select diagnosis from visits where diagnosis is not null
      order by record_date desc nulls last, created_at desc, id limit 1),
    'episodes', (select coalesce(jsonb_agg(to_jsonb(v) - 'created_at'
                  order by v.record_date desc nulls last, v.created_at desc, v.id), '[]'::jsonb) from visits v)
  )
  where exists (select from patient) or (p_invalid and exists (select from visits));
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_patient_directory_detail(uuid,text,bigint[],text[],uuid, bigint, boolean) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_patient_directory_page(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_room bigint, p_from date, p_to date, p_invalid boolean, p_query text)
 RETURNS TABLE(id uuid, no_rm text, nama_pasien text, jenis_kelamin text, tanggal_lahir date, first_seen date, last_seen date, total_episode integer, unit_terakhir text, diagnosis_terakhir text, invalid_rm boolean)
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
  with allowed as (
    select r.id, r.name
    from public.master_rooms r
    where p_native_actor is not null
      and coalesce((p_native_actor IS NOT NULL), false)
      and coalesce(('patient.read.identifiable'=ANY(p_native_permissions)), false)
      and coalesce(('patient.read.clinical_detail'=ANY(p_native_permissions)), false)
      and coalesce(('patient.read.quality_profile'=ANY(p_native_permissions)), false)
      and (p_room is null or r.id = p_room)
      and (r.id=ANY(p_native_rooms))
  ), search as (
    select nullif(btrim(p_query), '') as term,
           replace(replace(replace(btrim(p_query), chr(92), chr(92)||chr(92)), '%', chr(92)||'%'), '_', chr(92)||'_') as literal,
           case when btrim(p_query) ~ '^[0-9 /-]+$'
             then nullif(regexp_replace(p_query, '[^0-9]', '', 'g'), '') end as digits
  ), room_scope as (
    select array(select id from allowed) as ids
  ), candidates as materialized (
    select p.*, p.room_ids <@ r.ids as fully_scoped
    from aureka_quality.patient_index p cross join room_scope r
    where not p_invalid and p.room_ids && r.ids
  ), scoped_visits as (
    select p.patient_id, r.name as unit, q.record_date, q.created_at, q.id, d.nama_pasien, d.diagnosis
    from allowed r
    join aureka_quality.quality_records q on q.room_id = r.id
    left join aureka_private.episode_diagnosis_read_projection x on x.record_id = q.id
    cross join lateral aureka_quality.patient_directory_episode_fields(q.core_data) d
    join candidates p on not p.fully_scoped and (
      p.patient_id = q.patient_index_id or (
        q.patient_index_id is null and p.no_rm = coalesce(x.mrn_normalized, aureka_quality.normalize_no_rm(d.no_rm))
      )
    )
    where q.measurement_grain = 'patient_episode' and q.archived_at is null and q.status <> 'archived'
  ), scoped_latest as (
    select distinct on (patient_id) patient_id, unit, nama_pasien, diagnosis,
      min(record_date) over (partition by patient_id) as first_seen,
      max(record_date) over (partition by patient_id) as last_seen,
      count(*) over (partition by patient_id)::integer as total_episode
    from scoped_visits
    order by patient_id, record_date desc nulls last, created_at desc, id
  ), visible as (
    select p.patient_id, p.no_rm, p.nama_pasien, p.jenis_kelamin, p.tanggal_lahir,
           p.first_seen, p.last_seen, p.total_episode, p.unit_terakhir, p.diagnosis_terakhir
    from candidates p where p.fully_scoped
    union all
    select p.patient_id, p.no_rm, v.nama_pasien, null, null,
           v.first_seen, v.last_seen, v.total_episode, v.unit, v.diagnosis
    from scoped_latest v join candidates p on p.patient_id = v.patient_id
  )
  select p.*, false from visible p cross join search s
  where (p_from is null or p.last_seen >= p_from)
    and (p_to is null or p.last_seen <= p_to)
    and (s.term is null or p.no_rm ilike '%' || s.literal || '%'
         or p.no_rm = aureka_quality.normalize_no_rm(s.term)
         or replace(p.no_rm, '-', '') like '%' || s.digits || '%'
         or p.nama_pasien ilike '%' || s.literal || '%')

  union all

  select q.id, d.no_rm, d.nama_pasien, null, null,
         q.record_date, q.record_date, 1, r.name, d.diagnosis, true
  from allowed r
  join aureka_quality.quality_records q on q.room_id = r.id
  cross join search s
  cross join lateral aureka_quality.patient_directory_episode_fields(q.core_data) d
  where p_invalid and q.measurement_grain = 'patient_episode'
    and q.archived_at is null and q.status <> 'archived'
    and aureka_quality.normalize_no_rm(d.no_rm) is null
    and (p_from is null or q.record_date >= p_from)
    and (p_to is null or q.record_date <= p_to)
    and (s.term is null or d.no_rm ilike '%' || s.literal || '%'
         or d.nama_pasien ilike '%' || s.literal || '%');
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_patient_directory_page(uuid,text,bigint[],text[],bigint, date, date, boolean, text) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_patient_cross_module_history(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_no_rm text, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_rm text; v_patient uuid; v_role text:=p_native_role;
  v_clinical boolean:=coalesce(('patient.read.clinical_detail'=ANY(p_native_permissions)),false);
  v_safety boolean:=coalesce(('incident.read'=ANY(p_native_permissions)),false) and (p_native_role IN ('ADMIN','PMKP'));
  v_cost boolean:=false AND p_room is null and v_role in ('ADMIN','PMKP') and coalesce(('realcost.read.detail'=ANY(p_native_permissions)),false) and coalesce(('realcost.read.aggregate'=ANY(p_native_permissions)),false);
  v_episodes jsonb:='[]'; v_incidents jsonb:='[]'; v_pathways jsonb:='[]'; v_reviews jsonb:='[]'; v_costs jsonb:='[]';
begin
  if p_native_actor is null or v_role is null or not coalesce((p_native_actor IS NOT NULL),false)
    or not coalesce(('patient.read.identifiable'=ANY(p_native_permissions)),false)
    or not coalesce(('patient.read.quality_profile'=ANY(p_native_permissions)),false)
    or (p_room is not null and not (p_room=ANY(p_native_rooms)))
  then raise exception 'Akses profil longitudinal ditolak.' using errcode='42501'; end if;
  -- Accept canonical MRN only; reject arbitrary free text rather than stripping letters.
  if p_no_rm is null or p_no_rm !~ '^([0-9]{2}-[0-9]{2}-[0-9]{2}|[0-9]{7,12})$'
  then raise exception 'Nomor rekam medis tidak sesuai format indeks.' using errcode='22023'; end if;
  v_rm:=p_no_rm;
  select i.patient_id into v_patient from aureka_quality.patient_index i where i.no_rm=v_rm;
  -- Absence of an accessible source is indistinguishable from an unknown patient.
  if v_patient is not null and not exists(
    select 1 from aureka_quality.quality_records r
    where r.patient_index_id=v_patient and r.measurement_grain='patient_episode' and r.archived_at is null
      and r.status<>'archived' and (p_room is null or r.room_id=p_room) and (r.room_id=ANY(p_native_rooms))
  ) then v_patient:=null; end if;
  if v_patient is not null then
    select coalesce(jsonb_agg(to_jsonb(x) order by x.record_date desc nulls last,x.created_at desc,x.id),'[]') into v_episodes
    from (
      select r.id,r.record_date,r.profile_year,m.name unit,r.status,r.review_required,r.validated_at,r.created_at,
        case when v_clinical then (select e.episode_id from aureka_quality.historical_verified_evidence e where e.id=r.id) end local_episode_id,
        case when v_clinical then coalesce((select jsonb_agg(jsonb_build_object('term',d.term,'code',d.icd10_code,'title',d.icd10_title,'status',d.coding_status) order by d.diagnosis_key) from aureka_quality.historical_diagnosis_items d where d.id=r.id),'[]'::jsonb) else '[]'::jsonb end diagnosis_items,
        case when v_clinical then r.validation_note else null end validation_note,
        case when v_clinical then coalesce((
          select jsonb_agg(jsonb_build_object('code',iv.key,'title',ip.title,'category',ip.category,
            'answer',iv.value->>'answer','review_required',coalesce(iv.value->>'review_required'='true',false)) order by ip.category,ip.title)
          from jsonb_each(case when jsonb_typeof(r.core_data->'indicator_values')='object' then r.core_data->'indicator_values' else '{}'::jsonb end) iv
          join aureka_quality.indicator_profiles ip on ip.code=iv.key and ip.profile_year=r.profile_year and ip.room_id=r.room_id
        ),'[]') else '[]'::jsonb end indicators
      from aureka_quality.quality_records r left join public.master_rooms m on m.id=r.room_id
      where r.patient_index_id=v_patient and r.measurement_grain='patient_episode' and r.archived_at is null and r.status<>'archived'
        and (p_room is null or r.room_id=p_room) and (r.room_id=ANY(p_native_rooms))
      order by r.record_date desc nulls last,r.created_at desc,r.id limit 100
    ) x;
    if v_safety then
      select coalesce(jsonb_agg(to_jsonb(x) order by x.incident_date desc,x.id),'[]') into v_incidents
      from (select i.id,i.incident_code,i.incident_date,i.unit_name,i.incident_type,i.status,
        case when coalesce(('incident.read.investigation_detail'=ANY(p_native_permissions)),false) then i.summary else null end summary
        from aureka_patient_safety.incidents i where i.patient_index_id=v_patient
          and (p_room is null or i.room_id=p_room) and (i.room_id=ANY(p_native_rooms))
        order by i.incident_date desc,i.id limit 100) x;
    end if;
    if v_clinical then
      select coalesce(jsonb_agg(to_jsonb(x) order by x.admission_date desc nulls last,x.id),'[]') into v_pathways
      from (select a.id,a.template_code,a.template_name,a.template_version,a.admission_date,a.discharge_date,a.status,m.name unit,a.validated_at,a.source_quality_record_id
        from aureka_quality.clinical_pathway_audits a left join public.master_rooms m on m.id=a.room_id
        where a.patient_index_id=v_patient and a.status<>'archived' and (p_room is null or a.room_id=p_room) and (a.room_id=ANY(p_native_rooms))
        order by a.admission_date desc nulls last,a.id limit 100) x;
      select coalesce(jsonb_agg(to_jsonb(x) order by x.created_at desc,x.id),'[]') into v_reviews
      from (select a.id,a.audit_type,a.review_period,a.status,m.name unit,a.validated_at,a.created_at,a.source_record_id
        from aureka_quality.clinical_death_audits a left join public.master_rooms m on m.id=a.room_id
        where a.patient_index_id=v_patient and a.status<>'archived' and (p_room is null or a.room_id=p_room) and (a.room_id=ANY(p_native_rooms))
        order by a.created_at desc,a.id limit 100) x;
    end if;
    -- Realcost has no verified unit identifier. Only privileged global views may
    -- see candidates, and only by strict normalized MRN (not a verified episode link).
    if v_cost and v_clinical then
      select coalesce(jsonb_agg(to_jsonb(x) order by x.discharge_date desc,x.id),'[]') into v_costs
      from (select e.id,e.admission_date,e.discharge_date,e.inacbg_code,e.class_code,e.los,e.tarif_rs,e.tariff_inacbg,
        'mrn_candidate'::text link_state
        from aureka_quality.realcost_episodes e join aureka_quality.realcost_imports i on i.id=e.import_id and i.status='completed'
        join aureka_quality.realcost_patient_identity ri on ri.episode_id=e.id
        where case when trim(ri.medical_record_number) ~ '^[0-9][0-9 .-]{0,20}$' then aureka_quality.normalize_no_rm(ri.medical_record_number) end=v_rm
        order by e.discharge_date desc,e.id limit 100) x;
    end if;
  end if;
  return jsonb_build_object('episodes',v_episodes,'incidents',v_incidents,'incidents_visible',v_safety,
    'pathways',v_pathways,'clinical_reviews',v_reviews,'clinical_visible',v_clinical,
    'realcost_candidates',v_costs,'realcost_visible',v_cost and v_clinical,'room_id',p_room,'limit',100);
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_patient_cross_module_history(uuid,text,bigint[],text[],text, bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_patient_episode_stats(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_room bigint, p_year integer)
 RETURNS jsonb
 LANGUAGE sql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
with ok as (
  select (p_native_actor is not null and (p_room=ANY(p_native_rooms))) as allowed
),
e as (
  select q.record_date, q.created_at, q.core_data as c,
         coalesce(q.core_data->'form_fields', q.core_data->'form_data', '{}'::jsonb) as f
  from aureka_quality.quality_records q, ok
  where ok.allowed and q.room_id = p_room and q.profile_year = p_year
    and q.archived_at is null and q.status <> 'archived' and q.measurement_grain = 'patient_episode'
),
d as (
  select e.*,
    coalesce(nullif(trim(c->>'diagnosis'),''), nullif(trim(f->>'Diagnosa Tegak'),''), nullif(trim(f->>'Diagnosa IGD'),''),
             nullif(trim(f->>'Diagnosa'),''), nullif(trim(f->>'Diagnosa Operasi'),'')) as diag,
    coalesce(c->>'los_days', c->'calculated_fields'->>'Length of Stay', c->'calculated_fields'->>'Lenght of Stay',
             f->>'Length of Stay', f->>'Lenght of Stay') as los_raw,
    coalesce(nullif(trim(c->>'admission_at'),''), nullif(trim(f->>'Tanggal Masuk'),'')) as start_raw,
    coalesce(nullif(trim(c->>'discharge_at'),''), nullif(trim(f->>'Tanggal Keluar'),'')) as end_raw,
    (c ? 'discharge_at' or f ? 'Tanggal Keluar') as has_discharge_field
  from e
),
x as (
  select d.*,
    substring(upper(coalesce(nullif(trim(c->>'icd10_code'),''), nullif(trim(c->>'icd10'),''), nullif(trim(f->>'Kode ICD-10'),''),
                             nullif(trim(f->>'ICD-10'),''), nullif(trim(f->>'Kode Diagnosa'),''), d.diag, ''))
              from '[A-Z][0-9]{2}(?:\.[0-9A-Z]{1,4})?') as icd,
    case
      when trim(los_raw) ~ '^[0-9]+(\.[0-9]+)?$' then trim(los_raw)::numeric
      when start_raw ~ '^\d{4}-\d{2}-\d{2}' AND pg_input_is_valid(left(replace(start_raw,'T',' '),19),'timestamp without time zone') then greatest(1, ceil(extract(epoch from (
             (case when end_raw ~ '^\d{4}-\d{2}-\d{2}' AND pg_input_is_valid(left(replace(end_raw,'T',' '),19),'timestamp without time zone') then left(replace(end_raw,'T',' '),19)::timestamp else now()::timestamp end)
             - left(replace(start_raw,'T',' '),19)::timestamp)) / 86400.0))
      else null
    end as los
  from d
),
m as (
  select extract(month from coalesce(record_date, created_at::date))::int as mon, count(*) as n
  from x where extract(year from coalesce(record_date, created_at::date)) = p_year group by 1
),
t as (
  select coalesce(icd, lower(diag)) as k, max(icd) as code, NULL::text as diagnosis, count(*) as n
  from x where icd is not null group by 1 having count(*)>=5 order by 4 desc limit 6
)
select jsonb_build_object(
  'allowed', (select allowed from ok),
  'episodes', (select count(*) from x),
  'active', (select count(*) from x where has_discharge_field and end_raw is null),
  'avg_los', (select avg(los) from x where los is not null and los >= 0),
  'los_count', (select count(*) from x where los is not null and los >= 0),
  'months', (select coalesce(jsonb_agg(jsonb_build_object('month', mon, 'count', n) order by mon), '[]'::jsonb) from m),
  'top', (select coalesce(jsonb_agg(jsonb_build_object('code', coalesce(code,'Belum berkode'), 'diagnosis', coalesce(diagnosis,'Diagnosis belum dinormalisasi'), 'count', n) order by n desc), '[]'::jsonb) from t)
);
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_patient_episode_stats(uuid,text,bigint[],text[],bigint, integer) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_staff_cross_module_profile(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_staff_id uuid)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_role text := p_native_role;
  v_staff aureka_quality.staff_directory%rowtype;
  v_can_manage boolean;
  v_can_read_performance boolean;
  v_can_read_named_survey boolean;
  v_assignments jsonb := '[]'::jsonb;
  v_performance jsonb := '[]'::jsonb;
  v_incidents jsonb := '[]'::jsonb;
  v_culture jsonb := '[]'::jsonb;
begin
  if p_native_actor is null or v_role is null or not coalesce((p_native_actor IS NOT NULL),false) or not coalesce(('hr.read.directory'=ANY(p_native_permissions)),false) then raise exception 'Akses profil tenaga kerja ditolak.' using errcode='42501'; end if;
  select * into v_staff from aureka_quality.staff_directory where id=p_staff_id;
  if not found then raise exception 'Tenaga kerja tidak ditemukan.' using errcode='P0002'; end if;

  v_can_manage := v_role in ('ADMIN','PMKP','MANAGEMENT','KABID');
  if not v_can_manage and not exists(
    select 1 from aureka_quality.staff_team_assignments a
    where a.staff_id=p_staff_id and a.assignment_status='active'
      and (a.room_id=ANY(p_native_rooms))
  ) then
    raise exception 'Profil tenaga kerja berada di luar ruang lingkup akses akun.' using errcode='42501';
  end if;

  v_can_read_performance := coalesce(('hr.read.performance'=ANY(p_native_permissions)),false);
  v_can_read_named_survey := false; -- Named survey history withheld pending purpose-specific permission.

  select coalesce(jsonb_agg(jsonb_build_object(
    'id',a.id,'room_id',a.room_id,'room_name',mr.name,'assignment_status',a.assignment_status,
    'assigned_at',a.assigned_at,'released_at',a.released_at,'is_locked',a.is_locked
  ) order by a.assigned_at desc),'[]'::jsonb)
  into v_assignments
  from aureka_quality.staff_team_assignments a
  left join public.master_rooms mr on mr.id=a.room_id
  where a.staff_id=p_staff_id and (a.room_id=ANY(p_native_rooms));

  if v_can_read_performance then
    select coalesce(jsonb_agg(jsonb_build_object(
      'id',e.id,'evaluation_type',e.evaluation_type,'status',e.status,
      'period_start',e.period_start,'period_end',e.period_end,
      'summary',e.summary_json,'review_note',e.review_note,'validated_at',e.validated_at,
      'room_name',mr.name
    ) order by e.created_at desc),'[]'::jsonb)
    into v_performance
    from aureka_quality.oppe_fppe_evaluations e
    left join public.master_rooms mr on mr.id=e.room_id
    where e.staff_id=p_staff_id and (e.room_id=ANY(p_native_rooms));
  end if;

  if v_can_manage AND 'incident.read'=ANY(p_native_permissions) then
    select coalesce(jsonb_agg(jsonb_build_object(
      'id',i.id,'incident_code',i.incident_code,'incident_date',i.incident_date,
      'unit_name',i.unit_name,'incident_type',i.incident_type,'status',i.status
    ) order by i.incident_date desc,i.created_at desc),'[]'::jsonb)
    into v_incidents
    from aureka_quality.staff_entity_attributions a
    join aureka_patient_safety.incidents i on i.id=a.entity_id
    where a.staff_id=p_staff_id and a.entity_type in ('incident','patient_safety_incident')
      and (i.room_id=ANY(p_native_rooms));
  end if;

  if v_can_read_named_survey then
    select coalesce(jsonb_agg(jsonb_build_object(
      'survey_period',s.survey_period,'unit_name',s.unit_name,'submitted_at',s.submitted_at,
      'response_count',s.response_count
    ) order by s.submitted_at desc),'[]'::jsonb)
    into v_culture
    from (
      select cr.survey_period,mr.name as unit_name,max(cr.submitted_at) as submitted_at,count(*)::integer as response_count
      from aureka_patient_safety.culture_responses cr
      left join public.master_rooms mr on mr.id=cr.respondent_room_id
      where cr.respondent_person_id=p_staff_id and cr.identity_mode='named' and (cr.respondent_room_id=ANY(p_native_rooms))
      group by cr.survey_period,mr.name
    ) s;
  end if;

  return jsonb_build_object(
    'staff',jsonb_build_object('id',v_staff.id,'employee_code',v_staff.employee_code,
      'display_name',v_staff.display_name,'profession_group',v_staff.profession_group,
      'position_title',v_staff.position_title,'source_unit',v_staff.source_unit,
      'directory_status',v_staff.directory_status),
    'assignments',v_assignments,
    'performance',v_performance,
    'incidents',v_incidents,
    'named_culture_history',v_culture,
    'permissions',jsonb_build_object(
      'performance',v_can_read_performance,'incidents',v_can_manage,'named_culture_history',v_can_read_named_survey
    )
  );
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_staff_cross_module_profile(uuid,text,bigint[],text[],uuid) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_pic_performance_dashboard(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_days integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare v record; v_days integer := least(greatest(coalesce(p_days,30),1),365);
begin
  select p_native_role AS role_code, NULL::bigint AS room_id INTO v;
  if v.role_code is null or not ('hr.read.pic_performance'=ANY(p_native_permissions)) then
    raise exception 'Anda tidak memiliki hak untuk melihat monitoring kinerja PIC.';
  end if;

  return jsonb_build_object(
    'role', v.role_code,
    'window_days', v_days,
    'generated_at', now(),
    'rows', coalesce((
      select jsonb_agg(to_jsonb(x) order by x.room_name, x.pic_name)
      from (
        select
          up.user_id,
          up.full_name as pic_name,
          up.email,
          active_pic.room_id,
          mr.name as room_name,
          stats.records_total,
          stats.records_window,
          stats.records_draft,
          stats.records_ready,
          stats.records_validated,
          stats.records_archived,
          stats.last_created_at,
          stats.last_record_date,
          stats.last_status
        from (
          select distinct p.user_id as assigned_user_id, membership.room_id
          from aureka_system.user_profiles p
          join aureka_system.app_roles ar on ar.id=p.role_id and ar.code='PIC' and ar.is_active
          cross join lateral (
            select p.primary_room_id as room_id where p.primary_room_id is not null
            union
            select ura.room_id from aureka_system.user_room_assignments ura
              where ura.user_id=p.user_id and ura.is_active
          ) membership
          where p.is_active and p.deactivated_at is null
        ) active_pic
        join aureka_system.user_profiles up on up.user_id = active_pic.assigned_user_id and up.is_active = true
        join public.master_rooms mr on mr.id = active_pic.room_id
        left join lateral (
          select
            count(*)::integer as records_total,
            count(*) filter (where qr.created_at >= now() - make_interval(days => v_days))::integer as records_window,
            count(*) filter (where qr.status = 'draft')::integer as records_draft,
            count(*) filter (where qr.status = 'ready')::integer as records_ready,
            count(*) filter (where qr.status = 'validated')::integer as records_validated,
            count(*) filter (where qr.status = 'archived')::integer as records_archived,
            max(qr.created_at) as last_created_at,
            (array_agg(qr.record_date order by qr.created_at desc))[1] as last_record_date,
            (array_agg(qr.status order by qr.created_at desc))[1] as last_status
          from aureka_quality.quality_records qr
          where qr.entered_by = active_pic.assigned_user_id and qr.room_id = active_pic.room_id
        ) stats on true
        where mr.is_active AND active_pic.room_id=ANY(p_native_rooms) AND (v.role_code <> 'PIC' or active_pic.assigned_user_id = p_native_actor)
          and (v.role_code <> 'KABID'
               or active_pic.room_id = v.room_id
               or exists (
                 select 1 from aureka_system.user_room_assignments ura
                 where ura.user_id = p_native_actor
                   and ura.room_id = active_pic.room_id
                   and ura.is_active = true
               ))
          and v.role_code in ('ADMIN','PMKP','MANAGEMENT','DIREKTUR','KABID','PIC')
      ) x
    ), '[]'::jsonb)
  );
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_pic_performance_dashboard(uuid,text,bigint[],text[],integer) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_actionable_pic_month(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_month date, p_room bigint)
 RETURNS jsonb
 LANGUAGE sql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
 with bounds as (
   select date_trunc('month',p_month::timestamp)::date as start_date,
          (date_trunc('month',p_month::timestamp)+interval '1 month')::date as end_date
 ), authorized as materialized (
   select distinct (x->>'user_id')::uuid as user_id,(x->>'room_id')::bigint as room_id,
          x->>'pic_name' as pic_name,x->>'room_name' as room_name
   from jsonb_array_elements(aureka_private.native_read_pic_performance_dashboard(p_native_actor,p_native_role,p_native_rooms,p_native_permissions,1)->'rows') x
   where p_room is null or (x->>'room_id')::bigint=p_room
 ), visible as materialized (
   select a.* from authorized a
   where a.room_id=any(p_native_rooms)
 ), stats as (
   select v.user_id,v.room_id,v.pic_name,v.room_name,
     count(q.id)::integer as records,
     min(q.created_at) as first_input_at,max(q.created_at) as last_input_at
   from visible v cross join bounds b
   left join aureka_quality.quality_records q on q.entered_by=v.user_id and q.room_id=v.room_id
     and q.profile_year=extract(year from b.start_date)::integer
     and q.record_date>=b.start_date and q.record_date<b.end_date
     and q.status in ('ready','validated')
   group by v.user_id,v.room_id,v.pic_name,v.room_name
 )
 select jsonb_build_object('month',(select start_date from bounds),'generated_at',now(),
   'scope_complete',(select count(*) from visible)=(select count(*) from authorized),
   'rows',coalesce((select jsonb_agg(to_jsonb(s) order by s.room_name,s.pic_name) from stats s),'[]'::jsonb))
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_actionable_pic_month(uuid,text,bigint[],text[],date, bigint) FROM PUBLIC;
COMMIT;
