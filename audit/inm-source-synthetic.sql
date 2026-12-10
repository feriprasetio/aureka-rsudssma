-- Only invoked against the ephemeral CI PostgreSQL service.
CREATE ROLE anon NOLOGIN;
CREATE ROLE authenticated NOLOGIN;
CREATE ROLE service_role NOLOGIN;
CREATE SCHEMA aureka_quality;
CREATE TABLE aureka_quality.indicator_profiles (
 id uuid PRIMARY KEY, room_id bigint NOT NULL, code text NOT NULL, profile_year integer NOT NULL,
 status text NOT NULL, is_active boolean NOT NULL, indicator_type text NOT NULL
);
CREATE TABLE aureka_quality.quality_records (
 id uuid PRIMARY KEY, room_id bigint NOT NULL, profile_year integer NOT NULL, record_date date,
 status text NOT NULL, archived_at timestamptz, created_at timestamptz NOT NULL, updated_at timestamptz,
 measurement_grain text, core_data jsonb NOT NULL
);
CREATE TABLE aureka_quality.quality_record_responses (
 id uuid PRIMARY KEY, record_id uuid NOT NULL, indicator_id uuid NOT NULL,
 review_status text, response_code integer, response_label text, raw_value jsonb
);
INSERT INTO aureka_quality.indicator_profiles
SELECT id::uuid, room, code, extract(year from now() at time zone 'Asia/Pontianak')::int,
       'published', active, kind
FROM (VALUES
 ('00000000-0000-0000-0000-000000000001',1,'1.1',true,'INM'),
 ('00000000-0000-0000-0000-000000000002',11,'11.1',true,'INM'),
 ('00000000-0000-0000-0000-000000000003',1,'inactive',false,'INM'),
 ('00000000-0000-0000-0000-000000000004',2,'other',true,'IMP')
) t(id,room,code,active,kind);
INSERT INTO aureka_quality.quality_records
SELECT ('10000000-0000-0000-0000-'||lpad(n::text,12,'0'))::uuid,
 CASE WHEN n=7 THEN 11 WHEN n=11 THEN 2 ELSE 1 END,
 extract(year from now() at time zone 'Asia/Pontianak')::int,
 CASE WHEN n=5 THEN NULL WHEN n=6 THEN date '1800-01-01' ELSE date '2026-02-01' END,
 CASE WHEN n=10 THEN 'draft' ELSE 'validated' END,
 CASE WHEN n=12 THEN now() END,
 timestamptz '2026-02-01 00:00:00+00' + (n/2)*interval '1 second',
 timestamptz '2026-02-02 00:00:00+00', 'daily_metric',
 jsonb_build_object('indicator_values', CASE n
   WHEN 1 THEN '{"1.1":{"numerator":8,"denominator":10}}'::jsonb
   WHEN 2 THEN '{"00000000-0000-0000-0000-000000000001":{"numerator":5}}'::jsonb
   WHEN 3 THEN '{"1.1":null,"00000000-0000-0000-0000-000000000001":{}}'::jsonb
   WHEN 4 THEN '{"1.1":[]}'::jsonb
   WHEN 8 THEN '{"1.1":false}'::jsonb
   WHEN 9 THEN '{"1.1":"synthetic"}'::jsonb ELSE '{}'::jsonb END,
   'source_import', jsonb_build_object('exclude_from_profile_year_metrics', CASE WHEN n=8 THEN 'true'::jsonb WHEN n=9 THEN '"true"'::jsonb ELSE 'false'::jsonb END,'note','synthetic'),
   'form_fields','{"Synthetic":"form"}'::jsonb,'form_data','{"Synthetic":"fallback"}'::jsonb,
   'record_date','2026-02-01','admission_at','2026-01-31','admit','{"synthetic":true}'::jsonb)
FROM generate_series(1,12) n;
INSERT INTO aureka_quality.quality_record_responses
SELECT ('20000000-0000-0000-0000-'||lpad(n::text,12,'0'))::uuid,
 ('10000000-0000-0000-0000-'||lpad(n::text,12,'0'))::uuid,
 CASE WHEN n=7 THEN '00000000-0000-0000-0000-000000000002'::uuid ELSE '00000000-0000-0000-0000-000000000001'::uuid END,
 CASE WHEN n=5 THEN 'pending' ELSE 'classified' END,1,'synthetic','{"numerator":2,"denominator":4}'::jsonb
FROM generate_series(1,12) n;
