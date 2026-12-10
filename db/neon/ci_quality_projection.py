"""Run reusable SQL and the actual pinned source RPCs in ephemeral CI only."""
import itertools
import json
import random
import subprocess
import sys
from pathlib import Path

PORT = "5432"
PSQL = ["psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1", "-p", PORT,
        "-U", "postgres", "-d", "aureka_ci"]
ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(sys.argv[1])
SOURCE_SHA = "2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311"

def sql(commands):
    return subprocess.check_output(PSQL, input=commands, text=True).strip().splitlines()

assert subprocess.check_output(["git", "-C", str(SOURCE), "rev-parse", "HEAD"], text=True).strip() == SOURCE_SHA
fixture = """
DO $$
BEGIN
    IF current_database() <> 'aureka_ci' THEN
        RAISE EXCEPTION 'require disposable CI database';
    END IF;
END
$$;
CREATE SCHEMA aureka_quality;
CREATE SCHEMA auth;
CREATE ROLE anon;
CREATE ROLE authenticated;
CREATE FUNCTION auth.uid() RETURNS uuid LANGUAGE sql STABLE AS
$$ SELECT '00000000-0000-4000-8000-000000000001'::uuid $$;
CREATE FUNCTION aureka_system.has_quality_room_access(room bigint) RETURNS boolean LANGUAGE sql STABLE AS
$$ SELECT room::text = current_setting('fixture.allowed_room', true) $$;
CREATE TABLE aureka_quality.quality_records (
    room_id bigint,
    profile_year integer,
    measurement_grain text,
    status text,
    record_date date,
    period_start date,
    updated_at timestamptz,
    created_at timestamptz,
    archived_at timestamptz
);
"""
source = SOURCE / "supabase" / "migrations"
source_sql = "\n".join((source / name).read_text() for name in (
    "20261111120000_quality_room_month_counts_fast.sql",
    "20261113190000_quality_room_reporting_status.sql",
))
model = (ROOT / "db" / "neon" / "quality_aggregate_projection.sql").read_text()
rng = random.Random(3519)
dates = [None, "2026-12-31", "2027-01-01", "2027-02-28", "2027-12-31", "2028-01-01"]
stamps = [None, "2027-01-18T12:30:00+07", "2027-02-17T07:05:05Z", "2027-01-08T16:00:01-04"]
grains = [None, "monthly", "daily", "per_encounter"]
statuses = [None, "draft", "ready", "validated", "archived"]
rows = [
    dict(room_id=30, profile_year=2027, measurement_grain="monthly", status="ready",
         record_date="2027-01-02", period_start="2026-12-31", updated_at=None, created_at=stamps[1], archived_at=None),
    dict(room_id=30, profile_year=2027, measurement_grain="daily", status="validated",
         record_date="2026-12-31", period_start="2027-01-05", updated_at=stamps[2], created_at=stamps[1], archived_at=None),
]
rows.extend(
    dict(room_id=rng.choice([30, 31]), profile_year=rng.choice([2026, 2027, 2028]),
         measurement_grain=rng.choice(grains), status=rng.choice(statuses),
         record_date=rng.choice(dates), period_start=rng.choice(dates),
         updated_at=rng.choice(stamps), created_at=rng.choice(stamps),
         archived_at=rng.choice([None, None, None, stamps[1]]))
    for _ in range(140)
)
fixture_json = json.dumps(rows, separators=(",", ":"))
tests = list(itertools.product([30, 31, 32], [2026, 2027, 2028], [None, *grains[1:], "absent"]))
lines = [fixture, source_sql, "SET TIME ZONE 'UTC';",
         "INSERT INTO aureka_quality.quality_records SELECT * FROM "
         f"jsonb_populate_recordset(NULL::aureka_quality.quality_records, $json${fixture_json}$json$::jsonb);",
         "PREPARE target_projection(jsonb,integer,bigint,text) AS " + model + ";"]
for room, year, grain in tests:
    sql_grain = "NULL" if grain is None else "'" + grain + "'"
    lines.append(f"SET fixture.allowed_room='{room}';")
    lines.append("SELECT jsonb_build_object('counts',COALESCE((SELECT jsonb_agg(to_jsonb(c) "
                 "ORDER BY room_id,month,measurement_grain) FROM "
                 f"public.aureka_quality_room_month_counts({year},{sql_grain}) c),'[]'::jsonb),"
                 "'reporting',COALESCE((SELECT jsonb_agg(to_jsonb(r) ORDER BY room_id,month) FROM "
                 f"public.aureka_quality_room_reporting_status({year}) r),'[]'::jsonb));")
    lines.append(f"EXECUTE target_projection($json${fixture_json}$json$,{year},{room},{sql_grain});")
results = [json.loads(s) for s in sql("\n".join(lines))]
assert len(results) == 2 * len(tests), len(results)
for x, case in enumerate(tests):
    assert results[2*x] == results[2*x+1], (case, results[2*x], results[2*x+1])
print(f"{len(tests)}/{len(tests)} matched pinned SQL RPCs; {len(rows)} synthetic records")
