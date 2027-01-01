-- Invoker-only relational candidate matching and review evidence. No public grants.
BEGIN;
CREATE FUNCTION aureka_quality.spo_content_snapshot(s aureka_quality.standard_operating_procedures)
 RETURNS jsonb
 LANGUAGE sql
 SECURITY INVOKER
 IMMUTABLE
 SET search_path TO ''
AS $function$
 select jsonb_build_object('title',s.title,'document_number',s.document_number,'revision_number',s.revision_number,'page_count',s.page_count,'issue_date',s.issue_date,'approval_title',s.approval_title,'approval_name',s.approval_name,'approval_identifier',s.approval_identifier,'understanding',s.understanding,'purpose',s.purpose,'policy',s.policy,'procedure_steps',s.procedure_steps,'related_units',s.related_units,'flowchart',s.flowchart,'source_sha256',s.source_sha256)
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.spo_content_snapshot(aureka_quality.standard_operating_procedures) FROM PUBLIC;
CREATE FUNCTION aureka_quality.indicator_review_snapshot(p aureka_quality.indicator_profiles)
 RETURNS jsonb
 LANGUAGE sql
 SECURITY INVOKER
 IMMUTABLE
 SET search_path TO ''
AS $function$
 select jsonb_build_object('version',p.version,'year',p.profile_year,'room_id',p.room_id,'title',p.title,'unit',p.unit_of_measure,'target_operator',p.target_operator,'target_value',p.target_value,'target_text',p.target_text,'numerator',p.numerator_definition,'denominator',p.denominator_definition,'grain',p.measurement_grain,'schema',p.schema_json,'options',p.options_json)
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.indicator_review_snapshot(aureka_quality.indicator_profiles) FROM PUBLIC;
CREATE FUNCTION aureka_quality.indicator_review_has_evidence(p aureka_quality.indicator_profiles)
 RETURNS boolean
 LANGUAGE sql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
AS $function$
 select exists(select 1 from aureka_quality.quality_records r join aureka_quality.quality_record_responses x on x.record_id=r.id and x.indicator_id=p.id where r.room_id=p.room_id and r.profile_year=p.profile_year and r.status='validated' and r.archived_at is null and x.review_status in ('classified','not_required'))
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.indicator_review_has_evidence(aureka_quality.indicator_profiles) FROM PUBLIC;
CREATE FUNCTION aureka_quality.clinical_pathway_procedure_match(p_template_code text, p_procedure text, p_cancelled text)
 RETURNS boolean
 LANGUAGE sql
 SECURITY INVOKER
 IMMUTABLE
 SET search_path TO 'pg_catalog'
AS $function$
with x as (select trim(regexp_replace(lower(coalesce(p_procedure,'')),'[^a-z0-9]+',' ','g')) words)
select coalesce(
  lower(trim(coalesce(p_cancelled,''))) in ('','tidak','no','false','0','tidak batal')
  and words !~ '(^| )(batal|cancel|cancelled|canceled|tidak jadi|ditunda|bukan|riwayat|suspek)( |$)'
  and case p_template_code
    when 'mastektomi-c50-9' then words ~ '(^| )(mastektomi|mastectomy)( |$)'
    when 'histerektomi-z90-710-z90-711' then words ~ '(^| )(histerektomi|hysterectomy)( |$)'
    when 'sectio-caesarea-elektif-o82-0' then words ~ '(^| )(sectio caesarea elektif|seksio sesarea elektif|sectio cesarea elektif|sc elektif|elektif sc|elective caesarean|elective cesarean)( |$)' and words !~ '(^| )(cito|emergency|darurat|emergensi)( |$)'
    else false end, false)
from x;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.clinical_pathway_procedure_match(text, text, text) FROM PUBLIC;
CREATE FUNCTION aureka_quality.clinical_pathway_candidate_match(p_template_code text, p_template_name text, p_icd10 text, p_diagnosis text)
 RETURNS text
 LANGUAGE sql
 SECURITY INVOKER
 IMMUTABLE
 SET search_path TO 'pg_catalog'
AS $function$
with normalized as (
 select upper(coalesce(p_diagnosis,'')) as diagnosis,
 trim(regexp_replace(lower(coalesce(p_diagnosis,'')),'[^a-z0-9]+',' ','g')) as words,
 trim(regexp_replace(lower(coalesce(p_template_name,'')),'[^a-z0-9]+',' ','g')) as template_words
), codes as (
 select replace(m[1],'.','') as code from regexp_matches(upper(coalesce(p_icd10,'')),'\m([A-Z][0-9]{2}(?:\.?[A-Z0-9]{1,4})?)\M','g') as m
), diagnosis_codes as (
 select replace(m[1],'.','') as code from normalized n cross join lateral regexp_matches(n.diagnosis,'\m([A-Z][0-9]{2}(?:\.?[A-Z0-9]{1,4})?)\M','g') as m
)
select case
 when n.words='' then null
 when n.words ~ '(^| )(suspek|suspect|rule out|r o|dd|d d|diagnosis banding|tidak ada|bukan|negatif|riwayat)( |$)' then null
 when exists(select 1 from codes c join diagnosis_codes d on d.code=c.code or (length(c.code)=3 and left(d.code,3)=c.code)) then 'possible_code_match'
 when n.template_words<>'' and strpos(' '||n.words||' ',' '||n.template_words||' ')>0 then 'possible_name_match'
 when case p_template_code
  when 'mastektomi-c50-9' then n.words ~ '(^| )(mastektomi|mastectomy|kanker payudara|ca mammae|ca mamae|carcinoma mammae|carcinoma payudara|karsinoma payudara|breast cancer)( |$)'
  when 'histerektomi-z90-710-z90-711' then n.words ~ '(^| )(histerektomi|hysterectomy)( |$)'
  when 'sectio-caesarea-elektif-o82-0' then n.words ~ '(^| )(sectio caesarea elektif|seksio sesarea elektif|sectio cesarea elektif|sc elektif|elektif sc|elective caesarean|elective cesarean)( |$)'
  when 'soft-tissue-tumor-d21-9' then n.words ~ '(^| )(soft tissue tumou?r|tumor jaringan lunak|stt)( |$)'
  when 'stroke-haemoragic-i61-9' then n.words ~ '(^| )(stroke (hemoragik|hemoragic|haemorrhagic|hemorrhagic|hemoragis|haemoragik|haemoragic)|perdarahan intraserebral|intracerebral hemorrhage|intracerebral haemorrhage)( |$)'
  when 'stroke-ischemic-i63' then n.words ~ '(^| )(stroke (iskemik|ischemic|ischaemic|non hemoragik|non hemorrhagic|non haemorrhagic|infark)|infark serebral|cerebral infarction|snh)( |$)'
  when 'dbd-warning-sign-a91' then n.words ~ '(^| )(dbd|demam berdarah dengue|dengue hemorrhagic fever|dengue haemorrhagic fever|dhf)( |$)'
  when 'asfiksia-bayi-baru-lahir-p21-9' then n.words ~ '(^| )(asfiksia|asphyxia) (ringan|sedang|neonatal|neonatus|bayi|lahir|perinatal|birth)( |$)' and n.words !~ '(^| )(berat|severe)( |$)'
  else false end then 'possible_name_match'
 else null end from normalized n;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.clinical_pathway_candidate_match(text, text, text, text) FROM PUBLIC;CREATE FUNCTION aureka_private.native_read_clinical_pathway_patient_candidates(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_template_code text,p_room_id bigint)
 RETURNS TABLE(source_quality_record_id uuid, patient_index_id uuid, medical_record_no text, patient_name text, sex text, date_of_birth date, admission_date date, discharge_date date, unit_id bigint, unit_name text, dpjp text, diagnosis text, match_status text, existing_audit_id uuid)
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_template aureka_quality.clinical_pathway_templates%rowtype;
begin
  if p_native_actor is null then
    raise exception 'Autentikasi diperlukan.' using errcode='42501';
  end if;

  select * into v_template
  from aureka_quality.clinical_pathway_templates t
  where t.code = p_template_code and t.status = 'published'
  order by t.version desc limit 1;

  if not found then
    raise exception 'Format Clinical Pathway tidak ditemukan atau belum diterbitkan.' using errcode='P0002';
  end if;

  return query
  select
    qr.id,
    qr.patient_index_id,
    pi.no_rm,
    coalesce(nullif(trim(pi.nama_pasien),''), qr.core_data->'form_fields'->>'Nama Pasien',''),
    coalesce(pi.jenis_kelamin,''),
    pi.tanggal_lahir,
    coalesce(aureka_quality.history_iso_day(qr.core_data->>'admission_at'), qr.record_date),
    aureka_quality.history_iso_day(qr.core_data->>'discharge_at'),
    qr.room_id,
    coalesce(mr.name, qr.core_data->'form_fields'->>'unit_name','Unit tidak tercatat'),
    coalesce(nullif(trim(qr.core_data->'form_fields'->>'DPJP'),''),'Belum tercatat'),
    case when proc.procedure_match then concat_ws(' · ',nullif(dx.diagnosis,''),'Tindakan: ' || (qr.core_data->'form_fields'->>'Jenis Tindakan')) else dx.diagnosis end,
    matched.match_status,
    ca.id
  from aureka_quality.quality_records qr
  join aureka_quality.patient_index pi on pi.patient_id=qr.patient_index_id AND pi.room_ids <@ p_native_rooms
  left join public.master_rooms mr on mr.id=qr.room_id
  cross join lateral (
    select coalesce(nullif(trim(qr.core_data->'form_fields'->>'Diagnosa Tegak'),''),
      nullif(trim(qr.core_data->'form_fields'->>'Diagnosa Operasi'),''),
      nullif(trim(qr.core_data->'form_fields'->>'Diagnosa'),''),'') as diagnosis
  ) dx
  cross join lateral (
    select aureka_quality.clinical_pathway_procedure_match(
      v_template.code, qr.core_data->'form_fields'->>'Jenis Tindakan',
      qr.core_data->'form_fields'->>'Batal Operasi'
    ) as procedure_match
  ) proc
  cross join lateral (
    select coalesce(
      aureka_quality.clinical_pathway_candidate_match(v_template.code,v_template.name,v_template.icd10,dx.diagnosis),
      case when proc.procedure_match then 'possible_name_match' end
    ) as match_status
  ) matched
  left join lateral (
    select a.id
    from aureka_quality.clinical_pathway_audits a
    where a.source_quality_record_id=qr.id
      and a.template_code=p_template_code
      and a.status <> 'archived'
    order by a.created_at desc
    limit 1
  ) ca on true
  where qr.patient_index_id is not null
    and qr.measurement_grain='patient_episode'
    and qr.archived_at is null
    and qr.status <> 'archived'
    and (qr.room_id=ANY(p_native_rooms))
    and (p_room_id is null or qr.room_id=p_room_id)
    and matched.match_status is not null
  order by coalesce(qr.record_date,qr.period_start) desc nulls last, qr.created_at desc
  limit 250;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_clinical_pathway_patient_candidates(uuid,text,bigint[],text[],text,bigint) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_read_indicator_review_workspace(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_indicator_id uuid,p_search text)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare p aureka_quality.indicator_profiles%rowtype; v jsonb; risk_allowed boolean; training_allowed boolean;
begin
 if not (p_native_actor IS NOT NULL AND p_native_role IN ('ADMIN','PMKP') AND 'quality.read.aggregate'=ANY(p_native_permissions)) then raise exception 'Akses kajian ditolak.' using errcode='42501';end if;
 select * into p from aureka_quality.indicator_profiles where id=p_indicator_id and (room_id=ANY(p_native_rooms));
 if not found then raise exception 'Indikator tidak tersedia.' using errcode='42501';end if;
 risk_allowed:=coalesce(('risk.read'=ANY(p_native_permissions)),false); training_allowed:=coalesce((p_native_role IN ('ADMIN','PMKP')),false);
 with rows as materialized(select l.id,l.kind,l.profile_version,l.status,l.rationale,l.risk_id,case when l.kind='risk' then concat(r.risk_code,' · ',r.unit_name) end risk_label,
 (l.status='pending' and l.proposed_by<>p_native_actor) can_review,l.status in ('pending','approved') can_withdraw,
 l.profile_snapshot=aureka_quality.indicator_review_snapshot(p) and p.status='published' and p.is_active and (l.kind<>'risk' or r.status not in ('archived','inactive','cancelled','canceled','dibatalkan')) and (l.kind<>'training' or aureka_quality.indicator_review_has_evidence(p)) live
 from aureka_quality.indicator_review_links l left join aureka_risk.risk_register r on r.id=l.risk_id where l.indicator_id=p.id and ((l.kind='risk' and risk_allowed and r.id is not null and ((r.unit_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR r.unit_id=ANY(p_native_rooms))) or (l.kind='training' and training_allowed))),
 risks as(select r.id,concat(r.risk_code,' · ',r.unit_name) label from aureka_risk.risk_register r where risk_allowed and ((r.unit_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR r.unit_id=ANY(p_native_rooms)) and r.status not in ('archived','inactive','cancelled','canceled','dibatalkan') and position(lower(btrim(coalesce(p_search,''))) in lower(concat(r.risk_code,' ',r.unit_name,' ',r.risk_event)))>0 order by r.risk_code,r.id limit 50)
 select jsonb_build_object('indicator_id',p.id,'version',p.version,'target_text',p.target_text,'risk_allowed',risk_allowed and p.is_active and p.status='published' and p.target_value is not null and nullif(btrim(p.target_operator),'') is not null,'training_allowed',training_allowed and p.is_active and p.status='published' and aureka_quality.indicator_review_has_evidence(p),'total',(select count(*) from rows),'rows',coalesce((select jsonb_agg(to_jsonb(x) order by x.id) from (select * from rows order by id limit 100) x),'[]'::jsonb),'risks',coalesce((select jsonb_agg(to_jsonb(r) order by r.label,r.id) from risks r),'[]'::jsonb)) into v;
 return v;
end;$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_read_indicator_review_workspace(uuid,text,bigint[],text[],uuid,text) FROM PUBLIC;
COMMIT;
