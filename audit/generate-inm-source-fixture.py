"""Run exact old and candidate source SQL on localhost synthetic CI only."""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = Path(sys.argv[1]).resolve()
OUTPUT = Path(sys.argv[2]).resolve()
PIN = "d25b6a335add22456e0f4bfc931d59f083d61952"
assert subprocess.check_output(["git", "-C", str(SOURCE), "rev-parse", "HEAD"], text=True).strip() == PIN
PSQL = ["psql", "-h", "127.0.0.1", "-U", "aureka_ci", "-d", "aureka_synthetic", "-v", "ON_ERROR_STOP=1", "-X", "-qAt"]

def run(sql):
    return subprocess.check_output(PSQL, input=sql, text=True).strip()

run((ROOT / "audit/inm-source-synthetic.sql").read_text())
old = (SOURCE / "supabase/migrations/20261208115227_public_live_dashboard.sql").read_text()
pattern = r"create or replace function public\.aureka_live_dashboard_inm_page\([\s\S]*?end;\$\$;"
match = re.search(pattern, old, re.IGNORECASE)
assert match, "Pinned effective routine not found"
run(match.group(0))
year = "extract(year from now() at time zone 'Asia/Pontianak')::int"
def page(offset, limit):
    return json.loads(run(f"SELECT public.aureka_live_dashboard_inm_page({year},{offset},{limit});"))

profiles = json.loads(run("SELECT jsonb_agg(jsonb_build_object('id',id,'code',code) ORDER BY id) FROM aureka_quality.indicator_profiles WHERE is_active AND indicator_type ILIKE 'INM%';"))
cases = [{"name": f"{offset}:{limit}", "effective": page(offset, limit)} for offset, limit in [(0,400),(0,4),(4,400),(9,400)]]
assert len(cases[0]["effective"]) == 9
run((SOURCE / "supabase/migrations/20261210000200_public_inm_minimal_source.sql").read_text())
for c in cases:
    offset, limit = map(int, c["name"].split(":"))
    c["candidate"] = page(offset, limit)
assert cases[0]["effective"] != cases[0]["candidate"]
OUTPUT.write_text(json.dumps({"profiles": profiles, "cases": cases}))
print("Synthetic SQL fixture generated; effective and candidate definitions tested separately.")
