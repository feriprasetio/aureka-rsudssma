-- Differential fixture only. Never apply outside the disposable CI database.
DO $$ BEGIN
  IF current_database() <> 'aureka_spm_ci' THEN
    RAISE EXCEPTION 'SPM disposable fixture required';
  END IF;
END $$;
SET TIME ZONE 'UTC';
CREATE SCHEMA aureka_quality;
CREATE SCHEMA aureka_system;
CREATE SCHEMA spm_legacy_reference;
CREATE TABLE aureka_quality.indicator_profiles (
  id integer PRIMARY KEY, room_id bigint, code text, profile_year integer,
  status text, is_active boolean, measurement_grain text, indicator_type text
);
CREATE TABLE aureka_quality.quality_records (
  id integer PRIMARY KEY, room_id bigint, profile_year integer, status text, archived_at timestamptz,
  measurement_grain text, record_date date, created_at timestamptz, updated_at timestamptz, core_data jsonb
);
CREATE TABLE aureka_quality.quality_record_responses (
  record_id integer, indicator_id integer, review_status text, response_code text, response_label text, raw_value jsonb
);
-- Dependency shapes only; this test does not exercise policy or INM execution.
CREATE TABLE aureka_quality.spm_indicators (profile_year integer, is_active boolean, owner_room_id bigint, code text, source_mode text, source_config jsonb);
CREATE TABLE aureka_system.app_roles (id uuid, is_active boolean, code text);
CREATE TABLE aureka_system.user_profiles (user_id uuid, role_id uuid, is_active boolean, deactivated_at timestamptz, must_change_password boolean);

-- Source pin 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311; migration
-- 20261129024705_aureka_spm_shared_metric_source_contract.sql, blob bca68489a4337064fee168c92fbf0c062cc079c5.
-- Verbatim internal function bodies with only these three function qualifiers rewritten.
create or replace function spm_legacy_reference.spm_shared_profiles(p_year integer)
returns setof aureka_quality.indicator_profiles language sql stable security invoker set search_path='' as $$
 select i.* from aureka_quality.indicator_profiles i
 join (values (14::bigint,'14.4'),(18,'18.4'),(19,'19.8'),(20,'20.8'),(22,'22.7'),(23,'23.5'),(24,'24.8'),(25,'25.12'),(26,'26.7'),(27,'27.9'),(37,'37.6')) s(room_id,code)
 on s.room_id=i.room_id and s.code=i.code where i.profile_year=p_year and i.status='published' and i.is_active and i.measurement_grain='patient_episode'
$$;

create or replace function spm_legacy_reference.spm_shared_records(p_year integer)
returns setof aureka_quality.quality_records language sql stable security invoker set search_path='' as $$
 select r.* from aureka_quality.quality_records r where r.profile_year=p_year and r.status in ('ready','validated') and r.archived_at is null
 and r.measurement_grain='patient_episode' and r.room_id in (14,18,19,20,22,23,24,25,26,27,37)
$$;

create or replace function spm_legacy_reference.spm_shared_manifest(p_year integer)
returns jsonb language sql stable security invoker set search_path='' as $$
 with p as materialized(select * from spm_legacy_reference.spm_shared_profiles(p_year)),
 r as materialized(select id,room_id,record_date,status,created_at,updated_at,core_data from spm_legacy_reference.spm_shared_records(p_year)),
 s as materialized(select x.record_id,x.indicator_id,x.review_status,x.response_code,x.response_label,x.raw_value from aureka_quality.quality_record_responses x join r on r.id=x.record_id join p on p.id=x.indicator_id),
 f as(select extract(month from record_date)::integer as month_num,count(*) as n,count(*) filter(where status='validated') as verified from r where record_date>=make_date(p_year,1,1) and record_date<make_date(p_year+1,1,1) group by 1)
 select jsonb_build_object('year',p_year,'profiles',(select coalesce(jsonb_agg(to_jsonb(p) order by p.room_id,p.code),'[]') from p),'records',(select count(*) from r),
 'fingerprint',encode(sha256(convert_to((select coalesce(string_agg(md5(to_jsonb(p)::text),'' order by p.id),'') from p)||':'||(select coalesce(string_agg(md5(to_jsonb(r)::text),'' order by r.id),'') from r)||':'||(select coalesce(string_agg(md5(to_jsonb(s)::text),'' order by s.record_id,s.indicator_id,md5(to_jsonb(s)::text)),'') from s),'UTF8')),'hex'),
 'falls',(select jsonb_agg(jsonb_build_object('month',m.month_num,'denominator',coalesce(f.n,0),'validated_records',coalesce(f.verified,0)) order by m.month_num) from generate_series(1,12) m(month_num) left join f on f.month_num=m.month_num))
$$;

INSERT INTO aureka_quality.indicator_profiles VALUES
 (1,14,'14.4',2027,'published',true,'patient_episode','synthetic'),
 (2,18,'18.4',2027,'published',true,'patient_episode','synthetic'),
 (3,18,'18.4',2027,'published',false,'patient_episode','synthetic'),
 (4,18,'18.4',2027,'draft',true,'patient_episode','synthetic'),
 (5,18,'18.4',2027,'published',true,'daily','synthetic'),
 (6,18,'18.5',2027,'published',true,'patient_episode','synthetic'),
 (7,14,'14.4',2026,'published',true,'patient_episode','synthetic');

INSERT INTO aureka_quality.quality_records
 SELECT id,room,y,status,archived::timestamptz,grain,d::date,
        '2027-01-01T00:00:00Z'::timestamptz,'2027-01-02T00:00:00Z'::timestamptz,
        jsonb_build_object('synthetic',id)
 FROM (VALUES
 (1,14,2027,'validated',NULL,'patient_episode','2027-01-01'),
 (2,14,2027,'ready',NULL,'patient_episode','2027-01-31'),
 (3,18,2027,'validated',NULL,'patient_episode','2027-12-31'),
 (4,37,2027,'ready',NULL,'patient_episode','2026-12-31'),
 (5,37,2027,'validated',NULL,'patient_episode','2028-01-01'),
 (6,14,2027,'ready',NULL,'patient_episode',NULL),
 (7,14,2027,'ready','2027-01-10','patient_episode','2027-01-03'),
 (8,14,2027,'draft',NULL,'patient_episode','2027-01-04'),
 (9,14,2027,'reopened',NULL,'patient_episode','2027-01-04'),
 (10,50,2027,'validated',NULL,'patient_episode','2027-01-05'),
 (11,14,2027,'validated',NULL,'daily','2027-01-06'),
 (12,14,2026,'ready',NULL,'patient_episode','2026-01-01')
 ) q(id,room,y,status,archived,grain,d);
INSERT INTO aureka_quality.quality_record_responses VALUES
 (1,1,'classified','1','synthetic','{}'),
 (2,1,'pending','0','synthetic','{"x":1}'),
 (2,3,'classified','1','inactive profile','{}'),
 (7,1,'classified','1','archived record','{}');
