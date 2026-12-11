-- Relational dependencies for the Rust SPM and INM repositories.
-- Invoker-security only; no PUBLIC access. Requires source-shaped tables and
-- runtime roles with narrowly scoped RLS. Raw source rows are internal only.
BEGIN;
CREATE FUNCTION aureka_quality.spm_shared_profiles(p_year integer)
 RETURNS SETOF aureka_quality.indicator_profiles
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
 select i.* from aureka_quality.indicator_profiles i
 join (values (14::bigint,'14.4'),(18,'18.4'),(19,'19.8'),(20,'20.8'),(22,'22.7'),(23,'23.5'),(24,'24.8'),(25,'25.12'),(26,'26.7'),(27,'27.9'),(37,'37.6')) s(room_id,code)
 on s.room_id=i.room_id and s.code=i.code where i.profile_year=p_year and i.status='published' and i.is_active and i.measurement_grain='patient_episode'
$function$;

CREATE FUNCTION aureka_quality.spm_shared_records(p_year integer)
 RETURNS SETOF aureka_quality.quality_records
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
 select r.* from aureka_quality.quality_records r where r.profile_year=p_year and r.status in ('ready','validated') and r.archived_at is null
 and r.measurement_grain='patient_episode' and r.room_id in (14,18,19,20,22,23,24,25,26,27,37)
$function$;

CREATE FUNCTION aureka_quality.spm_shared_manifest(p_year integer)
 RETURNS jsonb
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
 with p as materialized(select * from aureka_quality.spm_shared_profiles(p_year)),
 r as materialized(select id,room_id,record_date,status,created_at,updated_at,core_data from aureka_quality.spm_shared_records(p_year)),
 s as materialized(select x.record_id,x.indicator_id,x.review_status,x.response_code,x.response_label,x.raw_value from aureka_quality.quality_record_responses x join r on r.id=x.record_id join p on p.id=x.indicator_id),
 f as(select extract(month from record_date)::integer as month_num,count(*) as n,count(*) filter(where status='validated') as verified from r where record_date>=make_date(p_year,1,1) and record_date<make_date(p_year+1,1,1) group by 1)
 select jsonb_build_object('year',p_year,'profiles',(select coalesce(jsonb_agg(to_jsonb(p) order by p.room_id,p.code),'[]') from p),'records',(select count(*) from r),
 'fingerprint',encode(sha256(convert_to((select coalesce(string_agg(md5(to_jsonb(p)::text),'' order by p.id),'') from p)||':'||(select coalesce(string_agg(md5(to_jsonb(r)::text),'' order by r.id),'') from r)||':'||(select coalesce(string_agg(md5(to_jsonb(s)::text),'' order by s.record_id,s.indicator_id,md5(to_jsonb(s)::text)),'') from s),'UTF8')),'hex'),
 'falls',(select jsonb_agg(jsonb_build_object('month',m.month_num,'denominator',coalesce(f.n,0),'validated_records',coalesce(f.verified,0)) order by m.month_num) from generate_series(1,12) m(month_num) left join f on f.month_num=m.month_num))
$function$;

CREATE FUNCTION aureka_quality.spm_shared_policy(p_year integer, p_actor uuid)
 RETURNS boolean
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
 select p_year between 1900 and 2200 and exists(
 select 1 from aureka_system.user_profiles u join aureka_system.app_roles r on r.id=u.role_id
 where u.user_id=p_actor and u.is_active and u.deactivated_at is null and not coalesce(u.must_change_password,false) and r.is_active
 and r.code in ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS','PIC','VALIDATOR'))
 and (select count(*) from aureka_quality.spm_indicators i where i.profile_year=p_year and i.is_active and i.owner_room_id is null and
 ((i.code='SPM-019' and i.source_mode='quality_linked' and i.source_config @> '{"source_room_ids":[14,18,19,20,22,23,24,25,26,27,37],"source_statuses":["ready","validated"],"source_indicator_codes":["14.4","18.4","19.8","20.8","22.7","23.5","24.8","25.12","26.7","27.9","37.6"],"window_start_time":"06:00","window_end_time":"14:00"}'::jsonb
 and jsonb_array_length(i.source_config->'source_room_ids')=11 and jsonb_array_length(i.source_config->'source_indicator_codes')=11 and jsonb_array_length(i.source_config->'source_statuses')=2)
 or (i.code='SPM-022' and i.source_mode='quality_denominator_linked' and i.source_config @> '{"source_room_ids":[14,18,19,20,22,23,24,25,26,27,37],"source_statuses":["ready","validated"],"source_measurement_grain":"patient_episode","period_date_field":"record_date"}'::jsonb
 and jsonb_array_length(i.source_config->'source_room_ids')=11 and jsonb_array_length(i.source_config->'source_statuses')=2)))=2
$function$;

CREATE FUNCTION aureka_quality.spm_project_response(v jsonb)
 RETURNS jsonb
 LANGUAGE sql
 IMMUTABLE
 SET search_path TO ''
AS $function$
 select case when jsonb_typeof(v)='object' then (select coalesce(jsonb_object_agg(key,value),'{}') from jsonb_each(v) where key in ('answer','code','code_only','mapping_status','source_code','review_required','review_status','source_value','source_label','numerator','denominator','time','start','end','minutes','value','occurrence','resolution_action','eligible','classified_by')) else null end
$function$;

CREATE FUNCTION aureka_system.inm_source_fingerprint(p_year integer)
 RETURNS jsonb
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
 with profiles as materialized (
  select i.* from aureka_quality.indicator_profiles i
  where i.profile_year=p_year and i.status='published' and i.is_active and i.indicator_type ilike 'INM%'
 ), records as materialized(
  select r.id,r.room_id,r.profile_year,r.record_date,r.status,r.created_at,r.updated_at,r.core_data
  from aureka_quality.quality_records r where r.profile_year=p_year and r.status='validated' and r.archived_at is null
  and r.room_id in (select room_id from profiles)
 ), responses as materialized(
  select rr.record_id,rr.indicator_id,rr.review_status,rr.response_code,rr.response_label,rr.raw_value
  from aureka_quality.quality_record_responses rr
  join records r on r.id=rr.record_id join profiles i on i.id=rr.indicator_id
 ), digests as (
  select
   (select count(*) from profiles) profiles,
   (select count(*) from records) records,
   (select coalesce(string_agg(md5(to_jsonb(p)::text),'' order by p.id),'') from profiles p) p_digest,
   (select coalesce(string_agg(md5(to_jsonb(r)::text),'' order by r.id),'') from records r) r_digest,
   (select coalesce(string_agg(md5(to_jsonb(s)::text),'' order by s.record_id,s.indicator_id,md5(to_jsonb(s)::text)),'') from responses s) s_digest
 )
 select jsonb_build_object('profiles',profiles,'records',records,'fingerprint',
  encode(sha256(convert_to(p_digest||':'||r_digest||':'||s_digest,'UTF8')),'hex')) from digests
$function$;

REVOKE ALL ON FUNCTION aureka_quality.spm_shared_profiles(integer),aureka_quality.spm_shared_records(integer),aureka_quality.spm_shared_manifest(integer),aureka_quality.spm_shared_policy(integer,uuid),aureka_quality.spm_project_response(jsonb),aureka_system.inm_source_fingerprint(integer) FROM PUBLIC;
COMMIT;
