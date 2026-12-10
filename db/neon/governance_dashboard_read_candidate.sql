-- Internal invoker-only dashboard projections. No direct grants.
BEGIN;
CREATE FUNCTION aureka_private.native_read_gov_program_list(p_native_actor uuid,p_native_role text,p_native_primary bigint,p_native_rooms bigint[],p_native_permissions text[],p_year integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare v record; v_levels text[];
begin
  select p_native_role role_code,p_native_primary room_id into v;
  if v.role_code is null then raise exception 'Akses ditolak.'; end if;
  v_levels := case
    when v.role_code in ('ADMIN','PMKP','MANAGEMENT','DIREKTUR') then array['DEWAN_PENGAWAS','DIREKTUR','KABID','UNIT']
    when v.role_code = 'DEWAN_PENGAWAS' then array['DEWAN_PENGAWAS']
    when v.role_code = 'KABID' then array['KABID']
    when v.role_code in ('PIC','VALIDATOR') then array['UNIT']
    else array[]::text[] end;
  return jsonb_build_object(
    'role',v.role_code,
    'can_manage',v.role_code in ('ADMIN','PMKP'),
    'can_evaluate',v.role_code in ('ADMIN','PMKP','DIREKTUR'),
    'recommendations',coalesce((
      select jsonb_agg(to_jsonb(r) order by r.given_at desc,r.created_at desc)
      from aureka_governance.recommendations r
      where (p_year is null or r.program_year=p_year)
        and (v.role_code in ('ADMIN','PMKP','MANAGEMENT','DIREKTUR')
          or r.issued_by_level=v.role_code
          or exists(select 1 from aureka_governance.actions a where a.recommendation_id=r.id
             and a.responsible_level=any(v_levels)
             and (v.role_code not in ('PIC','VALIDATOR') or a.assigned_room_id=v.room_id)))
    ),'[]'::jsonb),
    'actions',coalesce((
      select jsonb_agg(to_jsonb(a)||jsonb_build_object(
        'room_name',mr.name,
        'last_evaluation',(select to_jsonb(e) from aureka_governance.action_evaluations e where e.action_id=a.id order by e.evaluated_at desc limit 1)
      ) order by a.due_date nulls last,a.created_at)
      from aureka_governance.actions a
      left join public.master_rooms mr on mr.id=a.assigned_room_id
      left join aureka_governance.recommendations r on r.id=a.recommendation_id
      where (a.assigned_room_id IS NULL AND p_native_role IN ('ADMIN','PMKP') OR a.assigned_room_id=ANY(p_native_rooms)) AND a.responsible_level=any(v_levels)
        and (v.role_code not in ('PIC','VALIDATOR') or a.assigned_room_id=v.room_id)
        and (p_year is null or r.program_year is null or r.program_year=p_year)
    ),'[]'::jsonb),
    'priority_areas',coalesce((
      select jsonb_agg(to_jsonb(pa)||jsonb_build_object('room_name',mr.name) order by
        case pa.priority when 'tinggi' then 1 when 'sedang' then 2 else 3 end,pa.created_at desc)
      from aureka_governance.annual_priority_areas pa
      left join public.master_rooms mr on mr.id=pa.owner_room_id
      where p_year is null or pa.program_year=p_year
    ),'[]'::jsonb)
  );
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_gov_program_list(uuid,text,bigint,bigint[],text[],integer) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_gov_infographics_summary(p_native_actor uuid,p_native_role text,p_native_primary bigint,p_native_rooms bigint[],p_native_permissions text[],p_year integer, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_role text;
  v_user_room bigint;
  v_room_id bigint;
  v_room_name text;
  v_year integer := coalesce(p_year, extract(year from pg_catalog.now())::integer);
  v_quality_active bigint := 0;
  v_quality_records bigint := 0;
  v_quality_validated bigint := 0;
  v_quality_monthly jsonb := '[]'::jsonb;
  v_quality_categories jsonb := '[]'::jsonb;
  v_clinical_total bigint := 0;
  v_clinical_validated bigint := 0;
  v_clinical_monthly jsonb := '[]'::jsonb;
  v_clinical_categories jsonb := '[]'::jsonb;
  v_pathway_audits bigint := 0;
  v_pathway_validated bigint := 0;
  v_death_audits bigint := 0;
  v_death_validated bigint := 0;
  v_incident_total bigint := 0;
  v_incident_open bigint := 0;
  v_incident_closed bigint := 0;
  v_incident_monthly jsonb := '[]'::jsonb;
  v_risk_total bigint := 0;
  v_risk_very_high bigint := 0;
  v_risk_open bigint := 0;
  v_risk_relationships bigint := 0;
  v_risk_monthly jsonb := '[]'::jsonb;
  v_risk_levels jsonb := '[]'::jsonb;
  v_risk_categories jsonb := '[]'::jsonb;
  v_recommendations bigint := 0;
  v_actions bigint := 0;
  v_open_actions bigint := 0;
  v_overdue_actions bigint := 0;
  v_completed_actions bigint := 0;
begin
  if p_native_actor is null then
    raise exception 'Autentikasi diperlukan.' using errcode = '28000';
  end if;
  if v_year < 2000 or v_year > 2100 then
    raise exception 'Periode infografis tidak valid.' using errcode = '22023';
  end if;

  v_role:=p_native_role;v_user_room:=p_native_primary;

  if v_role is null then
    raise exception 'Profil dan role pengguna tidak ditemukan.' using errcode = '42501';
  end if;

  if v_role in ('ADMIN', 'PMKP', 'MANAGEMENT', 'DIREKTUR', 'DEWAN_PENGAWAS') then
    v_room_id := p_room;
  elsif v_role in ('KABID', 'PIC', 'VALIDATOR') then
    if v_user_room is null then
      raise exception 'Akun belum dipetakan ke unit kerja.' using errcode = '42501';
    end if;
    if p_room is not null and p_room <> v_user_room then
      raise exception 'Akses infografis dibatasi pada unit penugasan.' using errcode = '42501';
    end if;
    v_room_id := v_user_room;
  else
    raise exception 'Role tidak memiliki akses infografis.' using errcode = '42501';
  end if;

  if v_room_id is not null then
    select mr.name into v_room_name from public.master_rooms mr
    where mr.id = v_room_id and mr.is_active = true;
    if v_room_name is null then
      raise exception 'Unit yang dipilih tidak ditemukan atau tidak aktif.' using errcode = '22023';
    end if;
  else
    v_room_name := 'Seluruh rumah sakit';
  end if;

  select count(*) into v_quality_active
  from aureka_quality.indicator_profiles ip
  where ip.profile_year = v_year and ip.is_active = true
    and (v_room_id is null or ip.room_id = v_room_id);

  -- Compute operational and clinical totals and monthly series in one scan.
  with counts as materialized (
    select (qr.measurement_grain is not distinct from 'patient_episode') as is_episode,
      extract(month from coalesce(qr.period_start,qr.record_date,qr.created_at::date))::integer as month,
      count(*) as total,count(*) filter(where qr.status='validated') as validated
    from aureka_quality.quality_records qr where qr.profile_year=v_year and qr.archived_at is null
      and (v_room_id is null or qr.room_id=v_room_id) group by 1,2
  ), totals as (
    select coalesce(sum(total) filter(where not is_episode),0)::bigint qt,
      coalesce(sum(validated) filter(where not is_episode),0)::bigint qv,
      coalesce(sum(total) filter(where is_episode),0)::bigint ct,
      coalesce(sum(validated) filter(where is_episode),0)::bigint cv from counts
  ), monthly as (
    select g.is_episode,jsonb_agg(jsonb_build_object('month',m.month,'total',coalesce(c.total,0),'validated',coalesce(c.validated,0)) order by m.month) data
    from (values(false),(true)) g(is_episode) cross join generate_series(1,12) m(month)
    left join counts c on c.is_episode=g.is_episode and c.month=m.month group by g.is_episode
  )
  select qt,qv,ct,cv,(select data from monthly where not is_episode),(select data from monthly where is_episode)
  into v_quality_records,v_quality_validated,v_clinical_total,v_clinical_validated,v_quality_monthly,v_clinical_monthly from totals;

  select coalesce(jsonb_agg(jsonb_build_object('label', category_rows.label, 'count', category_rows.count) order by category_rows.count desc), '[]'::jsonb)
    into v_quality_categories
  from (
    select ip.category as label, count(*) as count
    from aureka_quality.indicator_profiles ip
    where ip.profile_year = v_year and ip.is_active = true
      and ip.category is not null and btrim(ip.category) <> ''
      and (v_room_id is null or ip.room_id = v_room_id)
    group by ip.category order by count(*) desc limit 8
  ) category_rows;

  select coalesce(jsonb_agg(jsonb_build_object('label', clinical_categories.label, 'count', clinical_categories.count) order by clinical_categories.count desc), '[]'::jsonb)
    into v_clinical_categories
  from (
    select distinct_pairs.label, count(*) as count
    from (
      select distinct coalesce(ip.category, 'Belum dikategorikan') as label, qr.id
      from aureka_quality.quality_records qr
      join aureka_quality.quality_record_responses qrr on qrr.record_id = qr.id
      join aureka_quality.indicator_profiles ip on ip.id = qrr.indicator_id
      where qr.profile_year = v_year and qr.archived_at is null
        and qr.measurement_grain = 'patient_episode'
        and (v_room_id is null or qr.room_id = v_room_id)
    ) distinct_pairs
    group by distinct_pairs.label order by count(*) desc limit 8
  ) clinical_categories;

  select count(*), count(*) filter (where cpa.status = 'validated')
    into v_pathway_audits, v_pathway_validated
  from aureka_quality.clinical_pathway_audits cpa
  where cpa.admission_date >= pg_catalog.make_date(v_year, 1, 1)
    and cpa.admission_date < pg_catalog.make_date(v_year + 1, 1, 1)
    and (v_room_id is null or cpa.room_id = v_room_id);

  select count(*), count(*) filter (where cda.status = 'validated')
    into v_death_audits, v_death_validated
  from aureka_quality.clinical_death_audits cda
  where cda.created_at >= pg_catalog.make_date(v_year, 1, 1)::timestamptz
    and cda.created_at < pg_catalog.make_date(v_year + 1, 1, 1)::timestamptz
    and (v_room_id is null or cda.room_id = v_room_id);

  if v_role in ('ADMIN', 'PMKP', 'MANAGEMENT', 'KABID', 'DIREKTUR', 'DEWAN_PENGAWAS', 'PIC') then
    select count(*),
      count(*) filter (where lower(i.status) in ('submitted', 'under_review', 'investigation')),
      count(*) filter (where lower(i.status) in ('closed', 'resolved', 'selesai', 'ditutup'))
    into v_incident_total, v_incident_open, v_incident_closed
    from aureka_patient_safety.incidents i
    where i.incident_date >= pg_catalog.make_date(v_year, 1, 1)
      and i.incident_date < pg_catalog.make_date(v_year + 1, 1, 1)
      and (v_room_id is null or i.unit_name = v_room_name)
      and (v_role <> 'PIC' or i.created_by = p_native_actor);

    select coalesce(jsonb_agg(jsonb_build_object('month', months.month, 'total', coalesce(monthly.total, 0)) order by months.month), '[]'::jsonb)
    into v_incident_monthly
    from generate_series(1, 12) as months(month)
    left join (
      select extract(month from i.incident_date)::integer as month, count(*) as total
      from aureka_patient_safety.incidents i
      where i.incident_date >= pg_catalog.make_date(v_year, 1, 1)
        and i.incident_date < pg_catalog.make_date(v_year + 1, 1, 1)
        and (v_room_id is null or i.unit_name = v_room_name)
        and (v_role <> 'PIC' or i.created_by = p_native_actor)
      group by 1
    ) monthly on monthly.month = months.month;
  end if;

  select count(*), count(*) filter (where r.risk_level = 'Sangat Tinggi'), count(*) filter (where r.status = 'Open')
    into v_risk_total, v_risk_very_high, v_risk_open
  from aureka_risk.risk_register r
  where (v_room_id is null or r.unit_id = v_room_id);

  select count(*) into v_risk_relationships
  from aureka_risk.risk_relationships rr
  where exists (select 1 from aureka_risk.risk_register sr where sr.id = rr.source_risk_id and (v_room_id is null or sr.unit_id = v_room_id))
    and exists (select 1 from aureka_risk.risk_register tr where tr.id = rr.target_risk_id and (v_room_id is null or tr.unit_id = v_room_id));

  select coalesce(jsonb_agg(jsonb_build_object('label', levels.label, 'count', levels.count) order by levels.count desc), '[]'::jsonb)
  into v_risk_levels
  from (select coalesce(r.risk_level, 'Belum dinilai') as label, count(*) as count
    from aureka_risk.risk_register r where (v_room_id is null or r.unit_id = v_room_id) group by 1) levels;

  select coalesce(jsonb_agg(jsonb_build_object('label', categories.label, 'count', categories.count) order by categories.count desc), '[]'::jsonb)
  into v_risk_categories
  from (select coalesce(r.category, 'Belum dikategorikan') as label, count(*) as count
    from aureka_risk.risk_register r where (v_room_id is null or r.unit_id = v_room_id)
    group by 1 order by count(*) desc limit 8) categories;

  select coalesce(jsonb_agg(jsonb_build_object('month', months.month, 'total', coalesce(monthly.total, 0)) order by months.month), '[]'::jsonb)
  into v_risk_monthly
  from generate_series(1, 12) as months(month)
  left join (
    select extract(month from r.created_at)::integer as month, count(*) as total
    from aureka_risk.risk_register r
    where r.created_at >= pg_catalog.make_date(v_year, 1, 1)::timestamptz
      and r.created_at < pg_catalog.make_date(v_year + 1, 1, 1)::timestamptz
      and (v_room_id is null or r.unit_id = v_room_id)
    group by 1
  ) monthly on monthly.month = months.month;

  select count(*) into v_recommendations
  from aureka_governance.recommendations r
  where r.program_year = v_year and r.status = 'aktif'
    and (v_role in ('ADMIN', 'PMKP', 'MANAGEMENT', 'DIREKTUR') or exists (
      select 1 from aureka_governance.actions a where a.recommendation_id = r.id
        and (a.responsible_level = v_role or (v_role in ('PIC', 'VALIDATOR') and a.responsible_level = 'UNIT' and a.assigned_room_id = v_user_room))
    ));

  select count(*),
    count(*) filter (where a.status not in ('terverifikasi', 'dibatalkan')),
    count(*) filter (where a.due_date < current_date and a.status not in ('terverifikasi', 'dibatalkan')),
    count(*) filter (where a.status in ('terverifikasi', 'selesai'))
  into v_actions, v_open_actions, v_overdue_actions, v_completed_actions
  from aureka_governance.actions a
  left join aureka_governance.recommendations r on r.id = a.recommendation_id
  where coalesce(r.program_year, extract(year from a.created_at)::integer) = v_year
    and (v_role in ('ADMIN', 'PMKP', 'MANAGEMENT', 'DIREKTUR') or a.responsible_level = v_role
      or (v_role in ('PIC', 'VALIDATOR') and a.responsible_level = 'UNIT' and a.assigned_room_id = v_user_room));



  return jsonb_build_object(
    'year', v_year, 'room_id', v_room_id, 'room_name', v_room_name,
    'quality', jsonb_build_object('active_indicators', v_quality_active, 'records', v_quality_records,
      'validated', v_quality_validated, 'validation_rate', case when v_quality_records > 0 then round(v_quality_validated::numeric * 100 / v_quality_records, 1) else 0 end,
      'monthly', v_quality_monthly, 'categories', v_quality_categories),
    'clinical', jsonb_build_object('episodes', v_clinical_total, 'validated_episodes', v_clinical_validated, 'validation_rate', case when v_clinical_total > 0 then round(v_clinical_validated::numeric * 100 / v_clinical_total, 1) else 0 end, 'monthly', v_clinical_monthly, 'categories', v_clinical_categories, 'clinical_pathway_audits', v_pathway_audits, 'clinical_pathway_validated', v_pathway_validated, 'clinical_death_audits', v_death_audits, 'clinical_death_validated', v_death_validated),
    'incidents', jsonb_build_object('total', v_incident_total, 'open', v_incident_open, 'closed', v_incident_closed, 'monthly', v_incident_monthly),
    'risk', jsonb_build_object('total', v_risk_total, 'very_high', v_risk_very_high, 'open', v_risk_open, 'relationships', v_risk_relationships,
      'monthly', v_risk_monthly, 'levels', v_risk_levels, 'categories', v_risk_categories),
    'program', jsonb_build_object('recommendations', v_recommendations, 'actions', v_actions, 'open_actions', v_open_actions,
      'overdue_actions', v_overdue_actions, 'completed_actions', v_completed_actions),
    'regulation', jsonb_build_object('published', 0, 'pending_approval', 0, 'review_due', 0)
  );
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_gov_infographics_summary(uuid,text,bigint,bigint[],text[],integer, bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_gov_infographics_summary_secure(p_native_actor uuid,p_native_role text,p_native_primary bigint,p_native_rooms bigint[],p_native_permissions text[],p_year integer, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_summary jsonb;
begin
  if p_native_actor is null then
    raise exception 'Autentikasi diperlukan.' using errcode = '28000';
  end if;

  if not ('dashboard.read.infographics'=ANY(p_native_permissions)) then
    raise exception 'Akses Infografis tidak diberikan untuk akun ini.' using errcode = '42501';
  end if;

  v_summary := aureka_private.native_read_gov_infographics_summary(p_native_actor,p_native_role,p_native_primary,p_native_rooms,p_native_permissions,p_year,p_room);

  -- If the aggregate permission is explicitly revoked, retain other domain KPIs
  -- but suppress the quality section rather than exposing it through the dashboard.
  if not ('quality.read.aggregate'=ANY(p_native_permissions)) then
    v_summary := pg_catalog.jsonb_set(
      v_summary,
      '{quality}',
      pg_catalog.jsonb_build_object(
        'active_indicators', 0,
        'records', 0,
        'validated', 0,
        'validation_rate', 0,
        'monthly', '[]'::jsonb,
        'categories', '[]'::jsonb
      ),
      true
    );
    v_summary := pg_catalog.jsonb_set(
      v_summary,
      '{clinical}',
      pg_catalog.jsonb_build_object(
        'episodes', 0, 'validated_episodes', 0, 'validation_rate', 0,
        'monthly', '[]'::jsonb, 'categories', '[]'::jsonb,
        'clinical_pathway_audits', 0, 'clinical_pathway_validated', 0,
        'clinical_death_audits', 0, 'clinical_death_validated', 0
      ),
      true
    );
  end if;

  return v_summary;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_gov_infographics_summary_secure(uuid,text,bigint,bigint[],text[],integer, bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_operational_signals(p_native_actor uuid,p_native_role text,p_native_primary bigint,p_native_rooms bigint[],p_native_permissions text[],p_year integer, p_room bigint)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare
  v_role text := p_native_role;
  v_quality_rooms bigint[] := p_native_rooms;
  v_today date := (now() at time zone 'Asia/Pontianak')::date;
  v_quality boolean := coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false);
  v_safety boolean := coalesce(('incident.read'=ANY(p_native_permissions)),false);
  v_risk boolean := coalesce(('risk.read'=ANY(p_native_permissions)),false);
  v_hr boolean := coalesce(('hr.read.performance'=ANY(p_native_permissions)),false);
  v_quality_data jsonb; v_episode jsonb; v_safety_data jsonb; v_risk_data jsonb; v_program jsonb;
begin
  if p_native_actor is null or v_role is null or not coalesce((p_native_actor IS NOT NULL),false)
    or p_year is null or p_year not between 2000 and 2100
    or not exists(select 1 from public.master_rooms m where m.is_active and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
  then raise exception 'Cakupan pemantauan tidak tersedia untuk akun ini.' using errcode='42501'; end if;
  if v_quality then
    select jsonb_build_object('records',count(*),'ready',count(*) filter(where r.status='ready'),
      'submitted_audits',(select count(*) from aureka_quality.clinical_pathway_audits c where c.status='submitted' and c.admission_date>=make_date(p_year,1,1) and c.admission_date<make_date(p_year+1,1,1) and (p_room is null or c.room_id=p_room) and (c.room_id=ANY(p_native_rooms))),
      'submitted_reviews',(select count(*) from aureka_quality.clinical_death_audits c where c.status='submitted' and (c.created_at at time zone 'Asia/Pontianak')::date>=make_date(p_year,1,1) and (c.created_at at time zone 'Asia/Pontianak')::date<make_date(p_year+1,1,1) and (p_room is null or c.room_id=p_room) and (c.room_id=ANY(p_native_rooms))))
    into v_quality_data from aureka_quality.quality_records r where r.profile_year=p_year and r.archived_at is null and r.status<>'archived' and (p_room is null or r.room_id=p_room) and r.room_id = ANY(v_quality_rooms);
    with src as materialized (
      select r.id,r.patient_index_id,
      coalesce(nullif(btrim(r.core_data->>'admission_at'),''),nullif(btrim(r.subject_json->>'admission_at'),'')) a,
      coalesce(nullif(btrim(r.core_data->>'discharge_at'),''),nullif(btrim(r.subject_json->>'discharge_at'),'')) d
      from aureka_quality.quality_records r
      where r.profile_year=p_year and r.archived_at is null and r.status='validated' and r.measurement_grain='patient_episode' and (p_room is null or r.room_id=p_room) and r.room_id = ANY(v_quality_rooms)
    ), parsed as (
      select id,patient_index_id,
      case when a ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}($|[T ])' and pg_input_is_valid(left(a,10),'date') then left(a,10)::date end admission_day,
      case when d ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}($|[T ])' and pg_input_is_valid(left(d,10),'date') then left(d,10)::date end discharge_day
      from src
    ), grouped as (
      select patient_index_id,admission_day,discharge_day,count(*) n from parsed
      where patient_index_id is not null and admission_day is not null and discharge_day>=admission_day group by 1,2,3
    ), attribution as (
      select a.record_id,count(distinct a.staff_id) n
      from aureka_quality.quality_record_staff_attributions a join src s on s.id=a.record_id
      where v_hr and lower(btrim(a.field_key)) in ('dpjp','dokter penanggung jawab pasien') group by a.record_id
    )
    select jsonb_build_object('records',(select count(*) from src),
      'linked_patient',(select count(*) from src where patient_index_id is not null),
      'complete_dates',(select count(*) from parsed where admission_day is not null and discharge_day>=admission_day),
      'invalid_sequence',(select count(*) from parsed where discharge_day<admission_day),
      'unique_candidate_records',coalesce((select sum(n) from grouped where n=1),0),
      'duplicate_candidate_records',coalesce((select sum(n) from grouped where n>1),0),
      'dpjp_unique',case when v_hr then (select count(*) from attribution where n=1) else null end,
      'dpjp_ambiguous',case when v_hr then (select count(*) from attribution where n>1) else null end)
    into v_episode;
  end if;
  if v_safety then
    select jsonb_build_object('records',count(*),'review_over_48h',count(*) filter(where status in ('submitted','under_review') and submitted_at<now()-interval '48 hours'))
    into v_safety_data from aureka_patient_safety.incidents i
    where i.incident_date>=make_date(p_year,1,1) and i.incident_date<make_date(p_year+1,1,1)
      and (p_room is null or i.room_id=p_room)
      and ((i.room_id=ANY(p_native_rooms)) or (i.room_id is null and p_room is null and v_role in ('ADMIN','PMKP')));
  end if;
  if v_risk then
    select jsonb_build_object('open_due',count(*) filter(where lower(r.status)='open' and r.due_date<v_today),
      'open_very_high',count(*) filter(where lower(r.status)='open' and lower(r.risk_level) in ('sangat tinggi','very high')),
      'mitigation_due',(select count(*) from aureka_risk.mitigation_plans m where m.status in ('approved','in_progress','pending_kabid','pending_director','pending_board') and m.target_date<v_today and (p_room is null or m.owner_room_id=p_room) and ((m.owner_room_id=ANY(p_native_rooms)) or (m.owner_room_id is null and p_room is null and v_role in ('ADMIN','PMKP')))))
    into v_risk_data from aureka_risk.risk_register r
    where (p_room is null or r.unit_id=p_room)
      and ((r.unit_id=ANY(p_native_rooms)) or (r.unit_id is null and p_room is null and v_role in ('ADMIN','PMKP')));
  end if;
  -- Existing governed action list applies actor/role authorization. Narrow it
  -- further by requested unit; no titles or descriptions leave this RPC.
  if v_role in ('ADMIN','PMKP','MANAGEMENT','DIREKTUR','DEWAN_PENGAWAS','KABID','PIC','VALIDATOR') then
    select jsonb_build_object('overdue',count(*) filter(where a->>'status' in ('terbuka','berjalan','selesai') and
        case when pg_input_is_valid(a->>'due_date','date') then (a->>'due_date')::date<v_today else false end),
      'awaiting_evaluation',count(*) filter(where a->>'status'='selesai'))
    into v_program from jsonb_array_elements(aureka_private.native_read_gov_program_list(p_native_actor,p_native_role,p_native_primary,p_native_rooms,p_native_permissions,null)->'actions') a
    where p_room is null or a->>'assigned_room_id'=p_room::text;
  end if;
  return jsonb_build_object('year',p_year,'room_id',p_room,'as_of',v_today,'scope','authorized_records_only',
    'quality',v_quality_data,'episode_integrity',v_episode,'safety',v_safety_data,'risk',v_risk_data,'program',v_program);
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_operational_signals(uuid,text,bigint,bigint[],text[],integer, bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_operational_signals_scoped(p_native_actor uuid,p_native_role text,p_native_primary bigint,p_native_rooms bigint[],p_native_permissions text[],p_year integer, p_room bigint, p_include_episode boolean)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare
  v_role text := p_native_role;
  v_quality_rooms bigint[] := p_native_rooms;
  v_today date := (now() at time zone 'Asia/Pontianak')::date;
  v_quality boolean := coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false);
  v_safety boolean := coalesce(('incident.read'=ANY(p_native_permissions)),false);
  v_risk boolean := coalesce(('risk.read'=ANY(p_native_permissions)),false);
  v_hr boolean := coalesce(('hr.read.performance'=ANY(p_native_permissions)),false);
  v_quality_data jsonb; v_episode jsonb; v_safety_data jsonb; v_risk_data jsonb; v_program jsonb;
begin
  if p_native_actor is null or v_role is null or not coalesce((p_native_actor IS NOT NULL),false)
    or p_year is null or p_year not between 2000 and 2100
    or not exists(select 1 from public.master_rooms m where m.is_active and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
  then raise exception 'Cakupan pemantauan tidak tersedia untuk akun ini.' using errcode='42501'; end if;
  if v_quality then
    select jsonb_build_object('records',count(*),'ready',count(*) filter(where r.status='ready'),
      'submitted_audits',(select count(*) from aureka_quality.clinical_pathway_audits c where c.status='submitted' and c.admission_date>=make_date(p_year,1,1) and c.admission_date<make_date(p_year+1,1,1) and (p_room is null or c.room_id=p_room) and (c.room_id=ANY(p_native_rooms))),
      'submitted_reviews',(select count(*) from aureka_quality.clinical_death_audits c where c.status='submitted' and (c.created_at at time zone 'Asia/Pontianak')::date>=make_date(p_year,1,1) and (c.created_at at time zone 'Asia/Pontianak')::date<make_date(p_year+1,1,1) and (p_room is null or c.room_id=p_room) and (c.room_id=ANY(p_native_rooms))))
    into v_quality_data from aureka_quality.quality_records r where r.profile_year=p_year and r.archived_at is null and r.status<>'archived' and (p_room is null or r.room_id=p_room) and r.room_id = ANY(v_quality_rooms);
    if p_include_episode is true then
    with src as materialized (
      select r.id,r.patient_index_id,
      coalesce(nullif(btrim(r.core_data->>'admission_at'),''),nullif(btrim(r.subject_json->>'admission_at'),'')) a,
      coalesce(nullif(btrim(r.core_data->>'discharge_at'),''),nullif(btrim(r.subject_json->>'discharge_at'),'')) d
      from aureka_quality.quality_records r
      where r.profile_year=p_year and r.archived_at is null and r.status='validated' and r.measurement_grain='patient_episode' and (p_room is null or r.room_id=p_room) and r.room_id = ANY(v_quality_rooms)
    ), parsed as (
      select id,patient_index_id,
      case when a ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}($|[T ])' and pg_input_is_valid(left(a,10),'date') then left(a,10)::date end admission_day,
      case when d ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}($|[T ])' and pg_input_is_valid(left(d,10),'date') then left(d,10)::date end discharge_day
      from src
    ), grouped as (
      select patient_index_id,admission_day,discharge_day,count(*) n from parsed
      where patient_index_id is not null and admission_day is not null and discharge_day>=admission_day group by 1,2,3
    ), attribution as (
      select a.record_id,count(distinct a.staff_id) n
      from aureka_quality.quality_record_staff_attributions a join src s on s.id=a.record_id
      where v_hr and lower(btrim(a.field_key)) in ('dpjp','dokter penanggung jawab pasien') group by a.record_id
    )
    select jsonb_build_object('records',(select count(*) from src),
      'linked_patient',(select count(*) from src where patient_index_id is not null),
      'complete_dates',(select count(*) from parsed where admission_day is not null and discharge_day>=admission_day),
      'invalid_sequence',(select count(*) from parsed where discharge_day<admission_day),
      'unique_candidate_records',coalesce((select sum(n) from grouped where n=1),0),
      'duplicate_candidate_records',coalesce((select sum(n) from grouped where n>1),0),
      'dpjp_unique',case when v_hr then (select count(*) from attribution where n=1) else null end,
      'dpjp_ambiguous',case when v_hr then (select count(*) from attribution where n>1) else null end)
    into v_episode;
    end if;
  end if;
  if v_safety then
    select jsonb_build_object('records',count(*),'review_over_48h',count(*) filter(where status in ('submitted','under_review') and submitted_at<now()-interval '48 hours'))
    into v_safety_data from aureka_patient_safety.incidents i
    where i.incident_date>=make_date(p_year,1,1) and i.incident_date<make_date(p_year+1,1,1)
      and (p_room is null or i.room_id=p_room)
      and ((i.room_id=ANY(p_native_rooms)) or (i.room_id is null and p_room is null and v_role in ('ADMIN','PMKP')));
  end if;
  if v_risk then
    select jsonb_build_object('open_due',count(*) filter(where lower(r.status)='open' and r.due_date<v_today),
      'open_very_high',count(*) filter(where lower(r.status)='open' and lower(r.risk_level) in ('sangat tinggi','very high')),
      'mitigation_due',(select count(*) from aureka_risk.mitigation_plans m where m.status in ('approved','in_progress','pending_kabid','pending_director','pending_board') and m.target_date<v_today and (p_room is null or m.owner_room_id=p_room) and ((m.owner_room_id=ANY(p_native_rooms)) or (m.owner_room_id is null and p_room is null and v_role in ('ADMIN','PMKP')))))
    into v_risk_data from aureka_risk.risk_register r
    where (p_room is null or r.unit_id=p_room)
      and ((r.unit_id=ANY(p_native_rooms)) or (r.unit_id is null and p_room is null and v_role in ('ADMIN','PMKP')));
  end if;
  -- Existing governed action list applies actor/role authorization. Narrow it
  -- further by requested unit; no titles or descriptions leave this RPC.
  if v_role in ('ADMIN','PMKP','MANAGEMENT','DIREKTUR','DEWAN_PENGAWAS','KABID','PIC','VALIDATOR') then
    select jsonb_build_object('overdue',count(*) filter(where a->>'status' in ('terbuka','berjalan','selesai') and
        case when pg_input_is_valid(a->>'due_date','date') then (a->>'due_date')::date<v_today else false end),
      'awaiting_evaluation',count(*) filter(where a->>'status'='selesai'))
    into v_program from jsonb_array_elements(aureka_private.native_read_gov_program_list(p_native_actor,p_native_role,p_native_primary,p_native_rooms,p_native_permissions,null)->'actions') a
    where p_room is null or a->>'assigned_room_id'=p_room::text;
  end if;
  return jsonb_build_object('year',p_year,'room_id',p_room,'as_of',v_today,'scope','authorized_records_only',
    'quality',v_quality_data,'episode_integrity',v_episode,'safety',v_safety_data,'risk',v_risk_data,'program',v_program);
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_operational_signals_scoped(uuid,text,bigint,bigint[],text[],integer, bigint, boolean) FROM PUBLIC;
COMMIT;
