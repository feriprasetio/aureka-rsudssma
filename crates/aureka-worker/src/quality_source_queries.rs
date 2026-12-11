// Shared private SQL projections copied from candidate native repositories.
// No dynamic SQL or client-supplied table/column names.
pub const INM_SCOPE: &str = r#"SELECT (aureka_system.inm_source_fingerprint($1)||jsonb_build_object('profile_rows',coalesce((
  select jsonb_agg(jsonb_build_object(
   'id',p.id,'room_id',p.room_id,'code',p.code,'title',p.title,'indicator_type',p.indicator_type,'category',p.category,
   'unit_of_measure',p.unit_of_measure,'target_text',p.target_text,'target_operator',p.target_operator,'target_value',p.target_value,
   'numerator_definition',p.numerator_definition,'denominator_definition',p.denominator_definition,'measurement_grain',p.measurement_grain,
   'schema_json',p.schema_json,'options_json',p.options_json,'version',p.version,'profile_year',p.profile_year
  ) order by p.room_id,p.code,p.id)
  from aureka_quality.indicator_profiles p where p.profile_year=$1 and p.status='published' and p.is_active and p.indicator_type ilike 'INM%'
 ),'[]'::jsonb)))::text"#;
pub const INM_PAGE: &str = r#"SELECT (coalesce((
  with profiles as materialized (
   select p.id,p.room_id from aureka_quality.indicator_profiles p
   where p.profile_year=$1 and p.status='published' and p.is_active and p.indicator_type ilike 'INM%'
  ), page_keys as materialized (
   select id,created_at from (
   (select r.id,r.created_at from aureka_quality.quality_records r where r.profile_year=$1 and r.status='validated' and r.archived_at is null
   and r.room_id in (select room_id from profiles)
   and $2::text is null
   order by r.created_at desc,r.id limit $4)
   union all
   (select r.id,r.created_at from aureka_quality.quality_records r where r.profile_year=$1 and r.status='validated' and r.archived_at is null
   and r.room_id in (select room_id from profiles)
   and r.created_at = $2::text::timestamptz and r.id > $3::text::uuid
   order by r.created_at desc,r.id limit $4)
   union all
   (select r.id,r.created_at from aureka_quality.quality_records r where r.profile_year=$1 and r.status='validated' and r.archived_at is null
   and r.room_id in (select room_id from profiles)
   and r.created_at < $2::text::timestamptz
   order by r.created_at desc,r.id limit $4)
   ) bounded order by created_at desc,id limit $4
  ), page as materialized (
   select r.id,r.room_id,r.profile_year,r.record_date,r.status,r.created_at,r.updated_at,r.measurement_grain,r.core_data
   from page_keys k join aureka_quality.quality_records r on r.id=k.id
  ), reviews as (
   select rr.record_id,jsonb_agg(jsonb_build_object('record_id',rr.record_id,'indicator_id',rr.indicator_id,
    'review_status',rr.review_status,'response_code',rr.response_code,'response_label',rr.response_label,'raw_value',rr.raw_value)
    order by rr.indicator_id,rr.id) as rows
   from aureka_quality.quality_record_responses rr join page r on r.id=rr.record_id join profiles p on p.id=rr.indicator_id
   group by rr.record_id
  )
  select jsonb_agg(jsonb_build_object('id',r.id,'room_id',r.room_id,'profile_year',r.profile_year,
   'record_date',r.record_date,'status',r.status,'created_at',r.created_at,'updated_at',r.updated_at,'measurement_grain',r.measurement_grain,
   'indicator_values',r.core_data->'indicator_values','source_import',r.core_data->'source_import',
   'core_record_date',r.core_data->>'record_date','admission_at',r.core_data->>'admission_at','admit',r.core_data->'admit',
   'form_fields',r.core_data->'form_fields','form_data',r.core_data->'form_data','review_rows',coalesce(v.rows,'[]'::jsonb))
   order by r.created_at desc,r.id)
  from page r left join reviews v on v.record_id=r.id
 ),'[]'::jsonb))::text"#;
pub const PERIODS: &str = r#"SELECT (with bounds as (select date_trunc('month',now() at time zone 'Asia/Pontianak')::date as cutoff),
 periods as (
  select distinct to_char(q.record_date,'YYYY-MM') as period
  from aureka_quality.quality_records q cross join bounds b
  where q.status='validated' and q.archived_at is null and q.record_date<b.cutoff
   and q.record_date>=b.cutoff-interval '24 months'
   and exists(select 1 from aureka_quality.indicator_profiles p
    where p.room_id=q.room_id and p.profile_year=q.profile_year and p.status='published' and p.is_active and p.indicator_type ilike 'INM%')
  order by period desc limit 3
 )
 select coalesce(jsonb_agg(period order by period desc),'[]'::jsonb) from periods)::text"#;
pub const SPM_PAGE: &str = r#"SELECT (with profiles as materialized(select id,code,room_id from aureka_quality.spm_shared_profiles($1)),
 src as materialized(select r.id,r.room_id,r.record_date,r.status,r.created_at,r.updated_at,r.core_data from aureka_quality.quality_records r where r.profile_year=$1 and r.status in ('ready','validated') and r.archived_at is null and r.measurement_grain='patient_episode' and r.room_id in (14,18,19,20,22,23,24,25,26,27,37) and ($2::text is null or r.id > $2::text::uuid) order by r.id limit $3),
 projected as(
 select s.id,s.room_id,s.record_date,s.status,s.created_at,s.updated_at,
 jsonb_build_object('record_date',s.core_data->'record_date','admission_at',s.core_data->'admission_at',
 'source_import',jsonb_build_object('exclude_from_profile_year_metrics',s.core_data->'source_import'->'exclude_from_profile_year_metrics'),
 'form_fields',(select coalesce(jsonb_object_agg(key,value),'{}') from jsonb_each(case when jsonb_typeof(coalesce(s.core_data->'form_fields',s.core_data->'form_data'))='object' then coalesce(s.core_data->'form_fields',s.core_data->'form_data') else '{}'::jsonb end) where key in ('Tanggal pengamatan','Tanggal Masuk','Tanggal Audit','Tanggal Aduan','Tanggal Dilayani','Tanggal Permintaan')),
 'indicator_values',(select coalesce(jsonb_object_agg(v.key,aureka_quality.spm_project_response(v.value)),'{}') from jsonb_each(case when jsonb_typeof(s.core_data->'indicator_values')='object' then s.core_data->'indicator_values' else '{}'::jsonb end) v
 where exists(select 1 from profiles p where p.room_id=s.room_id and v.key in (p.code,p.id::text)))) as core_data
 from src s),
 reviews as(select x.record_id,x.indicator_id,x.review_status,x.response_code,x.response_label,aureka_quality.spm_project_response(x.raw_value) as raw_value from aureka_quality.quality_record_responses x join src s on s.id=x.record_id join profiles p on p.id=x.indicator_id and p.room_id=s.room_id)
 select jsonb_build_object('rows',(select coalesce(jsonb_agg(to_jsonb(projected) order by id),'[]') from projected),'reviews',(select coalesce(jsonb_agg(to_jsonb(reviews) order by record_id,indicator_id),'[]') from reviews)))::text"#;
pub const LIVE_AGGREGATES: &str = r#"WITH bounds AS (
            SELECT date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')::date cutoff,
            extract(year FROM date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')-interval '1 day')::integer yr,
            to_char(now() AT TIME ZONE 'Asia/Pontianak','YYYY-MM-DD') today
        ), inc AS MATERIALIZED (
            SELECT i.incident_type,i.status,i.incident_date FROM aureka_patient_safety.incidents i CROSS JOIN bounds b
            WHERE i.status IN ('submitted','under_review','investigation','closed')
            AND i.incident_date>=make_date(b.yr,1,1) AND i.incident_date<b.cutoff
        ), inc_month AS (SELECT to_char(incident_date,'YYYY-MM') label,count(*) count FROM inc GROUP BY 1),
        classes AS (SELECT CASE upper(btrim(incident_type)) WHEN 'KPC' THEN 'KPC' WHEN 'KNC' THEN 'KNC'
            WHEN 'KTC' THEN 'KTC' WHEN 'KTD' THEN 'KTD' WHEN 'SENTINEL' THEN 'Sentinel' ELSE NULL END label,count(*) count FROM inc GROUP BY 1),
        levels AS (SELECT risk_level label,count(*) count FROM aureka_risk.risk_register GROUP BY 1),
        risk_month AS (SELECT to_char(created_at AT TIME ZONE 'Asia/Pontianak','YYYY-MM') label,count(*) count
            FROM aureka_risk.risk_register CROSS JOIN bounds b WHERE created_at>=make_date(b.yr,1,1)::timestamp AT TIME ZONE 'Asia/Pontianak'
            AND created_at<b.cutoff::timestamp AT TIME ZONE 'Asia/Pontianak' GROUP BY 1)
        SELECT jsonb_build_object('safety',jsonb_build_object('period',b.yr::text,'payload',jsonb_build_object(
            'monthly',(SELECT jsonb_agg(to_jsonb(x) ORDER BY label) FROM inc_month x),
            'classifications',(SELECT CASE WHEN count(*) FILTER(WHERE label IS NULL)>0 THEN NULL ELSE jsonb_agg(to_jsonb(x) ORDER BY label) END FROM classes x),
            'actions',(SELECT jsonb_build_array(jsonb_build_object('label','Terbuka','count',count(*) FILTER(WHERE status<>'closed')),
                jsonb_build_object('label','Ditutup','count',count(*) FILTER(WHERE status='closed'))) FROM inc))),
            'risk',jsonb_build_object('period','Posisi '||b.today||' / tren '||b.yr::text,'payload',jsonb_build_object(
            'levels',(SELECT jsonb_agg(to_jsonb(x) ORDER BY label) FROM levels x),
            'monthly',(SELECT jsonb_agg(to_jsonb(x) ORDER BY label) FROM risk_month x),
            'controls',(SELECT jsonb_build_array(jsonb_build_object('label','Terkendali/diterima','count',count(*) FILTER(WHERE status IN ('Controlled','Accepted'))),
                jsonb_build_object('label','Belum terkendali','count',count(*) FILTER(WHERE status IN ('Open','In Progress')))) FROM aureka_risk.risk_register))))::text FROM bounds b"#;
