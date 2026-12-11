"""Exact query and SQL dependency parity on a disposable synthetic CI database."""
import os
import pathlib
import re
import subprocess

root = pathlib.Path(__file__).resolve().parents[1]
source = (root / "crates/aureka-worker/src/quality_source_queries.rs").read_text()
def get(name):
    return re.search(r'pub const ' + name + r': &str = r#"(.*?)"#;', source, re.S).group(1)

inm = get("INM_PAGE")
spm = get("SPM_PAGE")
page_start = inm.index("  ), page_keys as materialized (")
page_end = inm.index("  ), reviews as (", page_start)
old_inm = inm[:page_start] + """  ), page as materialized (
   select r.id,r.room_id,r.profile_year,r.record_date,r.status,r.created_at,r.updated_at,r.measurement_grain,r.core_data
   from aureka_quality.quality_records r where r.profile_year=$1 and r.status='validated' and r.archived_at is null
   and r.room_id in (select room_id from profiles)
   order by r.created_at desc,r.id offset $2 limit $3
""" + inm[page_end:]
old_spm = spm.replace(
    "from aureka_quality.quality_records r where r.profile_year=$1 and r.status in ('ready','validated') and r.archived_at is null and r.measurement_grain='patient_episode' and r.room_id in (14,18,19,20,22,23,24,25,26,27,37) and ($2::text is null or r.id > $2::text::uuid) order by r.id limit $3",
    "from aureka_quality.spm_shared_records($1) r order by r.id limit $3 offset $2",
)
assert old_inm != inm and old_spm != spm
setup = """
BEGIN;
CREATE SCHEMA aureka_quality;
CREATE SCHEMA aureka_system;
CREATE TABLE aureka_quality.indicator_profiles (id uuid PRIMARY KEY, room_id bigint, code text, profile_year integer, status text, is_active boolean, indicator_type text, measurement_grain text);
CREATE TABLE aureka_quality.quality_records (id uuid PRIMARY KEY, room_id bigint, profile_year integer, record_date date, status text, created_at timestamptz NOT NULL, updated_at timestamptz, measurement_grain text, core_data jsonb, archived_at timestamptz);
CREATE TABLE aureka_quality.quality_record_responses (id uuid PRIMARY KEY, record_id uuid, indicator_id uuid, review_status text, response_code text, response_label text, raw_value jsonb);
CREATE TABLE aureka_system.user_profiles (user_id uuid, role_id uuid, is_active boolean, deactivated_at timestamptz, must_change_password boolean);
CREATE TABLE aureka_system.app_roles (id uuid, is_active boolean, code text);
CREATE TABLE aureka_quality.spm_indicators (profile_year integer, is_active boolean, owner_room_id bigint, code text, source_mode text, source_config jsonb);
INSERT INTO aureka_quality.indicator_profiles VALUES ('00000000-0000-0000-0000-000000000001', 14, '14.4', 2026, 'published', true, 'INM', 'patient_episode');
INSERT INTO aureka_quality.quality_records
SELECT md5(i::text)::uuid, CASE WHEN i%17=0 THEN 2 ELSE 14 END, 2026, '2026-01-01', CASE WHEN i%13=0 THEN 'ready' ELSE 'validated' END, '2026-01-01'::timestamptz + (i/10)*interval '1 second', now(), 'patient_episode', '{"indicator_values":{"14.4":{"answer":"synthetic"}}}'::jsonb, CASE WHEN i%19=0 THEN now() END
FROM generate_series(1,50000) i;
INSERT INTO aureka_quality.quality_record_responses
SELECT md5('review'||id::text)::uuid,id,'00000000-0000-0000-0000-000000000001','classified','1','synthetic','{"answer":"synthetic"}' FROM aureka_quality.quality_records WHERE room_id=14 AND substring(id::text,1,1)='a';
CREATE INDEX keyset_fixture_idx ON aureka_quality.quality_records(profile_year, created_at DESC, id) INCLUDE(room_id,status);
CREATE INDEX review_record_idx ON aureka_quality.quality_record_responses(record_id);
ANALYZE aureka_quality.quality_records;
ANALYZE aureka_quality.quality_record_responses;
"""
migration = (root / "db/neon/spm_inm_query_dependencies_candidate.sql").read_text()
migration = re.sub(r"(?m)^(BEGIN|COMMIT);\s*$", "", migration)
sql = setup + migration
for name, args, body in [
    ("old_inm", "y int,o bigint,l bigint", old_inm),
    ("new_inm", "y int,t text,i text,l bigint", inm),
    ("old_spm", "y int,o bigint,l bigint", old_spm),
    ("new_spm", "y int,i text,l bigint", spm),
]:
    sql += "\nCREATE FUNCTION " + name + "(" + args + ") RETURNS text LANGUAGE sql AS $q$ " + body + " $q$;\n"
sql += """
DO $test$
DECLARE
  previous jsonb; actual jsonb; expected jsonb;
  t text; i text; n int; manifest jsonb; fingerprint jsonb;
BEGIN
  manifest := aureka_quality.spm_shared_manifest(2026);
  fingerprint := aureka_system.inm_source_fingerprint(2026);
  IF (manifest->>'records')::bigint <> (SELECT count(*) FROM aureka_quality.spm_shared_records(2026))
  OR (fingerprint->>'records')::bigint <> (SELECT count(*) FROM aureka_quality.quality_records WHERE room_id=14 AND status='validated' AND archived_at IS NULL)
  THEN RAISE EXCEPTION 'manifest scope mismatch'; END IF;
  IF EXISTS (SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace CROSS JOIN LATERAL aclexplode(coalesce(p.proacl,acldefault('f',p.proowner))) a WHERE n.nspname IN ('aureka_quality','aureka_system') AND (p.proname LIKE 'spm_%' OR p.proname='inm_source_fingerprint') AND (p.prosecdef OR a.grantee=0 AND a.privilege_type='EXECUTE')) THEN RAISE EXCEPTION 'unsafe function privilege'; END IF;
  FOREACH n IN ARRAY ARRAY[0,400,800,1200,20000,40000] LOOP
    t := NULL; i := NULL;
    IF n > 0 THEN
      previous := old_inm(2026,n-1,1)::jsonb;
      t := previous->0->>'created_at'; i := previous->0->>'id';
      IF i IS NULL THEN RAISE EXCEPTION 'fixture too small'; END IF;
    END IF;
    expected := old_inm(2026,n,400)::jsonb;
    actual := new_inm(2026,t,i,400)::jsonb;
    IF actual IS DISTINCT FROM expected THEN RAISE EXCEPTION 'INM keyset parity failed at %',n; END IF;
    i := NULL;
    IF n > 0 THEN
      previous := old_spm(2026,n-1,1)::jsonb;
      i := previous->'rows'->0->>'id';
      IF i IS NULL THEN RAISE EXCEPTION 'fixture too small'; END IF;
    END IF;
    IF new_spm(2026,i,400)::jsonb IS DISTINCT FROM old_spm(2026,n,400)::jsonb THEN RAISE EXCEPTION 'SPM keyset parity failed at %',n; END IF;
  END LOOP;
END $test$;

CREATE INDEX keyset_fixture_spm_idx ON aureka_quality.quality_records(profile_year,id) WHERE archived_at IS NULL;
ANALYZE aureka_quality.quality_records;
DO $bench$
DECLARE
 t text; i text; si text; previous jsonb; started timestamptz;
 a double precision[] := '{}'; b double precision[] := '{}';
 c double precision[] := '{}'; d double precision[] := '{}';
 n integer := 40000;
BEGIN
 previous := old_inm(2026,n-1,1)::jsonb;
 t := previous->0->>'created_at'; i := previous->0->>'id';
 si := old_spm(2026,n-1,1)::jsonb->'rows'->0->>'id';
 PERFORM old_inm(2026,n,400); PERFORM new_inm(2026,t,i,400);
 PERFORM old_spm(2026,n,400); PERFORM new_spm(2026,si,400);
 FOR j IN 1..7 LOOP
   started := clock_timestamp(); PERFORM old_inm(2026,n,400);
   a := array_append(a,extract(epoch from clock_timestamp()-started)::double precision*1000);
   started := clock_timestamp(); PERFORM new_inm(2026,t,i,400);
   b := array_append(b,extract(epoch from clock_timestamp()-started)::double precision*1000);
   started := clock_timestamp(); PERFORM old_spm(2026,n,400);
   c := array_append(c,extract(epoch from clock_timestamp()-started)::double precision*1000);
   started := clock_timestamp(); PERFORM new_spm(2026,si,400);
   d := array_append(d,extract(epoch from clock_timestamp()-started)::double precision*1000);
 END LOOP;
 RAISE NOTICE 'INM_PAGE_BENCH offset=% page=400 baseline_ms=% optimized_ms=%',n,
   (SELECT round((percentile_cont(.5) within group(order by x))::numeric,3) FROM unnest(a) x),
   (SELECT round((percentile_cont(.5) within group(order by x))::numeric,3) FROM unnest(b) x);
 RAISE NOTICE 'SPM_PAGE_BENCH offset=% page=400 baseline_ms=% optimized_ms=%',n,
   (SELECT round((percentile_cont(.5) within group(order by x))::numeric,3) FROM unnest(c) x),
   (SELECT round((percentile_cont(.5) within group(order by x))::numeric,3) FROM unnest(d) x);
END $bench$;
ROLLBACK;
"""
subprocess.run(["psql", "-X", "-v", "ON_ERROR_STOP=1", os.environ["SYNTHETIC_DATABASE_URL"]], input=sql, text=True, check=True)
print("KEYSET_PARITY INM and SPM, 50000 records, 12 pages, private SQL functions: PASS")
