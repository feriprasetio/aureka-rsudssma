-- Transitional set-based queries; verified actor context supplied by Rust only.
-- Read-only invoker functions; never grant direct user execution.
BEGIN;
CREATE FUNCTION aureka_private.native_read_dpjp_icd10_workspace(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room bigint, p_year integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '20s'
AS $function$
declare
  v_rooms bigint[];
  v_result jsonb;
begin
  if p_native_actor is null or not coalesce((p_native_actor IS NOT NULL), false)
    or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)), false)
    or not coalesce(('patient.read.identifiable'=ANY(p_native_permissions)), false)
    or not coalesce(('patient.read.clinical_detail'=ANY(p_native_permissions)), false)
    or not coalesce(('patient.read.quality_profile'=ANY(p_native_permissions)), false)
    or (p_year is not null and p_year not between 2000 and 2100)
  then
    raise exception 'Akses rincian diagnosis ditolak.' using errcode = '42501';
  end if;

  select array_agg(m.id) into v_rooms from public.master_rooms m
  where (p_room is null or m.id = p_room) and (m.id=ANY(p_native_rooms));
  if v_rooms is null then
    raise exception 'Akses unit ditolak.' using errcode = '42501';
  end if;

  with source as materialized (
    select q.id, q.room_id, q.record_date, q.created_at, q.core_data as c, q.subject_json,
      coalesce(p.diagnosis_documents, d.diagnosis_documents) as documents,
      case when p.discharge_present is not null then p.mrn_normalized else m.mrn_normalized end as no_rm,
      case when p.discharge_present is not null then p.los_days else m.los_days end as los_days
    from aureka_quality.quality_records q
    left join aureka_private.episode_diagnosis_read_projection p on p.record_id = q.id
    left join lateral aureka_private.project_episode_diagnosis(q.core_data,q.subject_json) d on p.record_id is null
    left join lateral aureka_private.project_episode_metrics(q.core_data) m on p.discharge_present is null
    where q.room_id = any(v_rooms) and (p_year is null or q.profile_year = p_year)
      and q.measurement_grain = 'patient_episode' and q.archived_at is null and q.status <> 'archived'
  ), episode_fields as (
    select s.id, s.room_id, s.record_date, s.created_at, s.no_rm, s.los_days, docs.diagnosis,
      coalesce(nullif(btrim(s.c->>'icd10_code'), ''), nullif(btrim(s.c->>'icd10'), ''),
        nullif(btrim(f.fields->>'Kode ICD-10'), ''), nullif(btrim(f.fields->>'ICD-10'), ''),
        nullif(btrim(f.fields->>'Kode Diagnosa'), '')) as explicit_icd10,
      coalesce(nullif(btrim(f.fields->>'Diagnosa Utama'), ''), nullif(btrim(f.fields->>'Diagnosa Primer'), '')) as primary_diagnosis
    from source s
    cross join lateral (select coalesce(s.c->'form_data', '{}'::jsonb) || coalesce(s.c->'form_fields', '{}'::jsonb) as fields) f
    cross join lateral (
      select string_agg(t.document, E'\n' order by t.position) as diagnosis
      from (
        select btrim(v) as document, min(position) as position
        from unnest(s.documents) with ordinality as a(v, position)
        where nullif(btrim(v), '') is not null
          and lower(btrim(v)) is distinct from lower(btrim(s.c->>'patient_name'))
          and lower(btrim(v)) is distinct from lower(btrim(s.subject_json->>'patient_name'))
          and lower(btrim(v)) is distinct from lower(btrim(f.fields->>'Nama Pasien'))
        group by btrim(v)
      ) t
    ) docs
  ), bounded as materialized (
    select e.*, r.name as unit
    from episode_fields e join public.master_rooms r on r.id = e.room_id
    where e.diagnosis is not null or e.explicit_icd10 is not null
    order by e.record_date desc nulls last, e.created_at desc, e.id
    limit 15001
  ), numbered as (
    select b.*, row_number() over (order by record_date desc nulls last, created_at desc, id) as n from bounded b
  )
  select jsonb_build_object(
    'actor', p_native_actor,
    'can_override', coalesce(p_native_role in ('ADMIN','PMKP'), false),
    'truncated', count(*) > 15000,
    'episodes', coalesce(jsonb_agg(jsonb_build_object(
      'id', id, 'room_id', room_id, 'unit', unit, 'diagnosis', diagnosis,
      'no_rm', no_rm, 'los_days', los_days, 'explicit_icd10', explicit_icd10,
      'primary_diagnosis', primary_diagnosis
    ) order by n) filter (where n <= 15000), '[]'::jsonb)
  ) into v_result from numbered;
  return v_result;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_dpjp_icd10_workspace(uuid,text,bigint[],text[],bigint, integer) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_risk_control_effectiveness(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_risk_id uuid)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare v_result jsonb;
begin
 if p_native_actor is null or not coalesce((p_native_actor IS NOT NULL),false)
 or coalesce(p_native_role,'') not in ('ADMIN','PMKP')
 or not coalesce(('risk.read'=ANY(p_native_permissions)),false)
 then raise exception 'Akses evaluasi lintas modul ditolak.' using errcode='42501';end if;
 if not exists(select 1 from aureka_risk.risk_register r where r.id=p_risk_id and ((r.unit_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR r.unit_id=ANY(p_native_rooms)))
 then raise exception 'Risiko tidak tersedia dalam cakupan.' using errcode='42501';end if;
 with risk as materialized(select r.id,r.risk_score,r.residual_score,r.status from aureka_risk.risk_register r where r.id=p_risk_id),
 plans as materialized (
 select m.id,m.plan_code,m.status,pr.target_likelihood,pr.target_impact
 from aureka_risk.mitigation_plan_risks pr join aureka_risk.mitigation_plans m on m.id=pr.plan_id
 where pr.risk_id=p_risk_id and ((m.owner_room_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR m.owner_room_id=ANY(p_native_rooms))
 ), fmeas as materialized (
 select f.id from aureka_risk.fmea_analyses f where f.risk_register_id=p_risk_id
 and (f.analysis_type is distinct from 'reactive' or (coalesce(('incident.read.investigation_detail'=ANY(p_native_permissions)),false) and (p_native_role IN ('ADMIN','PMKP'))))
 ), links as (
 select l.action_id,l.source_kind,l.source_id
 from aureka_governance.action_source_links l
 where l.unlinked_at is null and ((l.source_kind='risk' and l.source_id=p_risk_id) or
 (l.source_kind='mitigation' and exists(select 1 from plans p where p.id=l.source_id)) or
 (l.source_kind='fmea' and exists(select 1 from fmeas f where f.id=l.source_id)))
 ), actions as materialized (
 select distinct a.id,a.title,a.status,a.due_date,a.improvement_method
 from links l join aureka_governance.actions a on a.id=l.action_id
 where ((a.assigned_room_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR a.assigned_room_id=ANY(p_native_rooms))
 ), eval as (
 select a.id,a.title,a.status,a.due_date,a.improvement_method,
 e.result,e.decision,e.evaluated_at,
 coalesce((select jsonb_agg(jsonb_build_object('kind',l.source_kind,'id',l.source_id) order by l.source_kind,l.source_id) from links l where l.action_id=a.id),'[]') sources
 from actions a left join lateral (select x.result,x.decision,x.evaluated_at from aureka_governance.action_evaluations x where x.action_id=a.id order by x.evaluated_at desc,x.id desc limit 1) e on true
 )
 select jsonb_build_object('risk_id',p_risk_id,'basis','linked_evaluation_evidence_v1',
 'baseline',(select risk_score from risk),'residual',(select residual_score from risk),
 'plans',(select coalesce(jsonb_agg(to_jsonb(p) order by p.plan_code),'[]') from plans p),
 'fmea_count',(select count(*) from fmeas),
 'action_count',(select count(*) from actions),
 'evaluated_count',(select count(*) from eval where evaluated_at is not null),
 'effective_count',(select count(*) from eval where result='efektif'),
 'actions',(select coalesce(jsonb_agg(to_jsonb(x) order by x.due_date nulls last,x.id),'[]') from (select * from eval order by due_date nulls last,id limit 100) x))
 into v_result;
 return v_result;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_risk_control_effectiveness(uuid,text,bigint[],text[],uuid) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_staff_education_summary(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_staff_id uuid)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare v_rows jsonb;
begin
  if p_native_actor is null or not coalesce(('hr.read.directory'=ANY(p_native_permissions)),false)
    or not coalesce((p_native_actor IS NOT NULL),false)
    or (coalesce(p_native_role,'') not in ('ADMIN','PMKP') and not exists(
      select 1 from aureka_quality.staff_team_assignments a where a.staff_id=p_staff_id and a.assignment_status='active' and (a.room_id=ANY(p_native_rooms))))
  then raise exception 'Akses riwayat pendidikan ditolak.' using errcode='42501'; end if;
  select coalesce(jsonb_agg(to_jsonb(x) order by x.start_at desc nulls last,x.participant_id),'[]'::jsonb) into v_rows
  from (
    select p.id participant_id,e.id event_id,e.title,e.event_type,e.start_at,p.status participant_status,
      (select count(*) from aureka_system.education_attendance a where a.event_id=e.id and a.participant_id=p.id and a.attendance_status='hadir') present_sessions,
      (select count(*) from aureka_system.education_attendance a where a.event_id=e.id and a.participant_id=p.id) recorded_sessions,
      (select count(*) from aureka_system.education_certificates c where c.event_id=e.id and c.participant_id=p.id and c.revoked_at is null and c.render_snapshot_sha256 is not null AND c.file_sha256 IS NOT NULL AND c.object_path IS NOT NULL) valid_certificates
    from aureka_system.education_participants p join aureka_system.education_events e on e.id=p.event_id
    where p.staff_id=p_staff_id and ((e.room_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR e.room_id=ANY(p_native_rooms))
    order by e.start_at desc nulls last,p.id limit 100
  ) x;
  return jsonb_build_object('staff_id',p_staff_id,'rows',v_rows,'limit',100);
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_staff_education_summary(uuid,text,bigint[],text[],uuid) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_staff_learning_evidence(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_staff_id uuid)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
declare v_result jsonb;
begin
 if p_native_actor is null or not coalesce((p_native_actor IS NOT NULL),false)
 or not coalesce(('hr.read.directory'=ANY(p_native_permissions)),false)
 or not coalesce(('hr.read.performance'=ANY(p_native_permissions)),false)
 or (coalesce(p_native_role,'') not in ('ADMIN','PMKP') and not exists(
 select 1 from aureka_quality.staff_team_assignments a where a.staff_id=p_staff_id and a.assignment_status='active' and (a.room_id=ANY(p_native_rooms))))
 then raise exception 'Akses bukti pembelajaran ditolak.' using errcode='42501';end if;
 with participants as materialized(
 select p.id participant_id,e.id event_id,e.title,e.event_type,e.room_id,e.start_at,e.end_at
 from aureka_system.education_participants p join aureka_system.education_events e on e.id=p.event_id
 where p.staff_id=p_staff_id and ((e.room_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR e.room_id=ANY(p_native_rooms))
 and (p.room_id is null or (p.room_id=ANY(p_native_rooms)))
 ), page as materialized(
 select * from participants order by start_at desc nulls last,participant_id limit 100
 ), evidence as (
 select p.*,
 (select count(*) from aureka_system.education_assessments a where a.event_id=p.event_id and a.participant_id=p.participant_id) assessments,
 (select count(*) from aureka_system.education_assessments a where a.event_id=p.event_id and a.participant_id=p.participant_id and a.passed is true) passed_assessments,
 (select count(*) from aureka_system.education_assessments a where a.event_id=p.event_id and a.participant_id=p.participant_id and a.passed is false) not_passed_assessments,
 (select count(*) from aureka_quality.oppe_fppe_evaluations v where v.staff_id=p_staff_id and v.status='validated' and v.validated_at is not null
 and p.end_at is not null and v.period_start>(p.end_at at time zone 'Asia/Pontianak')::date
 and v.period_start<=(p.end_at at time zone 'Asia/Pontianak')::date+180
 and (v.room_id=ANY(p_native_rooms)) and (p.room_id is null or v.room_id=p.room_id)
 and v.evaluation_type='oppe') later_oppe,
 (select count(*) from aureka_quality.oppe_fppe_evaluations v where v.staff_id=p_staff_id and v.status='validated' and v.validated_at is not null
 and p.end_at is not null and v.period_start>(p.end_at at time zone 'Asia/Pontianak')::date
 and v.period_start<=(p.end_at at time zone 'Asia/Pontianak')::date+180
 and (v.room_id=ANY(p_native_rooms)) and (p.room_id is null or v.room_id=p.room_id)
 and v.evaluation_type='fppe') later_fppe
 from page p
 )
 select jsonb_build_object('staff_id',p_staff_id,'basis','recorded_assessment_temporal_followup_v1','window_days',180,'total',(select count(*) from participants),'rows',
 coalesce((select jsonb_agg(to_jsonb(evidence) order by start_at desc nulls last,participant_id) from evidence),'[]'::jsonb)) into v_result;
 return v_result;
end;$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_staff_learning_evidence(uuid,text,bigint[],text[],uuid) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_signature_asset_recovery_status(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[])
 RETURNS TABLE(asset_id uuid, quarantined boolean, owner_ready boolean, replacement_exists boolean)
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
BEGIN
 IF p_native_actor IS NULL OR NOT (p_native_role IN ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS')) THEN
  RAISE EXCEPTION 'Role tidak berwenang melihat status aset.' USING ERRCODE='42501';
 END IF;
 RETURN QUERY
 SELECT a.id,coalesce(a.status='revoked' AND a.revoke_reason='security_quarantine_public_source',false),
 EXISTS(SELECT 1 FROM aureka_system.user_profiles u JOIN aureka_system.app_roles r ON r.id=u.role_id
 WHERE u.is_active AND u.deactivated_at IS NULL AND NOT coalesce(u.must_change_password,false) AND r.is_active
 AND r.code=a.required_role AND lower(trim(u.full_name))=lower(trim(a.signer_name))),
 EXISTS(SELECT 1 FROM aureka_system.legal_signature_assets b WHERE b.id<>a.id AND b.required_role=a.required_role
 AND lower(trim(b.signer_name))=lower(trim(a.signer_name)) AND b.status IN ('active','pending_authorization'))
 FROM aureka_system.legal_signature_assets a;
END $function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_signature_asset_recovery_status(uuid,text,bigint[],text[]) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_quality_excel_header_mapping_list(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room_id bigint, p_profile_year integer, p_importer_key text)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE
 SECURITY INVOKER
 SET search_path TO ''
 SET statement_timeout TO '30s'
AS $function$
DECLARE
  v_rows jsonb;
BEGIN
  IF p_native_actor IS NULL THEN
    RAISE EXCEPTION 'Autentikasi diperlukan.' USING ERRCODE='28000';
  END IF;
  IF p_profile_year IS NULL OR p_profile_year < 2000 OR p_profile_year > 2100 THEN
    RAISE EXCEPTION 'Tahun profil tidak valid.' USING ERRCODE='22023';
  END IF;
  IF p_importer_key IS NOT NULL AND length(btrim(p_importer_key)) NOT BETWEEN 1 AND 80 THEN
    RAISE EXCEPTION 'Jenis workbook tidak valid.' USING ERRCODE='22023';
  END IF;
  IF NOT (p_room_id=ANY(p_native_rooms)) THEN
    RAISE EXCEPTION 'Akses baca pemetaan Excel untuk unit ini tidak diberikan.' USING ERRCODE='42501';
  END IF;

  SELECT COALESCE(
    jsonb_agg(to_jsonb(m) ORDER BY importer_key,target_type,target_key),
    '[]'::jsonb
  )
  INTO v_rows
  FROM aureka_quality.quality_excel_header_mappings m
  WHERE room_id=p_room_id
    AND profile_year=p_profile_year
    AND (p_importer_key IS NULL OR importer_key=p_importer_key);

  RETURN jsonb_build_object(
    'room_id',p_room_id,
    'profile_year',p_profile_year,
    'mappings',v_rows
  );
END;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_quality_excel_header_mapping_list(uuid,text,bigint[],text[],bigint, integer, text) FROM PUBLIC;

COMMIT;
