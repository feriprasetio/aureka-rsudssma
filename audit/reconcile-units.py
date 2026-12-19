"""Extract public reference metadata only. Emit a read-only comparison on request."""
import argparse
import json
import re
import subprocess
from pathlib import Path

PIN = "d25b6a335add22456e0f4bfc931d59f083d61952"
SEED = "supabase/migrations/20260911060211_foundation_clean_rebuild.sql"
PATCH = "scripts/reconcile-pmkp-2026.sql"
LAYOUT = "data/quality-audit-layout-2026.json"


def extract(source):
    def git(*args):
        return subprocess.check_output(["git", "-C", source, *args], text=True).strip()

    def read(path):
        return git("show", f"{PIN}:{path}")

    if git("rev-parse", "HEAD") != PIN:
        raise ValueError("Review source drift before updating this reference")
    seed = read(SEED)
    block = seed.split("insert into public.master_rooms(code,name,sort_order) values")[1].split("on conflict")[0]
    units = {}
    for code, name, order in re.findall(r"\('([^']+)','([^']+)',(\d+)\)", block):
        # The seed has generated IDs. Resolve by exact label against the profile snapshot.
        if name in units:
            raise ValueError("Duplicate seed label")
        units[name] = dict(code=code, order=int(order), source_path=SEED,
                           source_lines=seed[:seed.index(block)].count("\n")+2, profiles=[])
    patch = read(PATCH)
    match = re.search(r"VALUES\((\d+),'([^']+)','([^']+)',(\d+),true\)", patch)
    pid, code, name, order = match.groups()
    if len(units) != 37 or name in units or int(pid) != 38:
        raise ValueError("Review reference changes")
    units[name] = dict(code=code, order=int(order), id=int(pid), source_path=PATCH,
                       source_lines=patch[:match.start()].count("\n")+1, profiles=[])
    paths = git("ls-tree", "-r", "--name-only", PIN, "data/quality-profile-2026").splitlines()
    seen = set()
    for path in paths:
        if not path.endswith(".json"):
            continue
        for i, row in enumerate(json.loads(read(path))):
            unit = units[row["unit_name"]]
            key = (row["profile_year"], row["code"])
            if key[0] != 2026 or key in seen or unit.setdefault("id", row["room_id"]) != row["room_id"]:
                raise ValueError("Duplicate, wrong year or inconsistent unit assignment")
            seen.add(key)
            unit["profiles"].append(dict(code=key[1], ref=f"{path}#/{i}"))
    rows = sorted(units.values(), key=lambda u: u["id"])
    ids = [u["id"] for u in rows]
    layout = sorted(r["roomId"] for r in json.loads(read(LAYOUT)))
    if ids != layout or ids != list(range(1,39)) or len(seen) != 189:
        raise ValueError("Incomplete or duplicate reference IDs or profiles")
    if any(len({u[k] for u in rows}) != len(rows) for k in ("order", "code")):
        raise ValueError("Duplicate order or code")
    for name, unit in units.items():
        unit.update(name=name, object_id=f"room:{unit['id']}", source_blob=git("rev-parse", PIN+":"+unit["source_path"]))
    return rows


def comparison(rows):
    def values(items):
        return ",\n".join("("+",".join(str(x) if isinstance(x,int) else "'"+x.replace("'","''")+"'" for x in item)+")" for item in items)
    rooms = values((u["id"],u["code"],u["name"],u["order"]) for u in rows)
    profiles = values((u["id"],p["code"]) for u in rows for p in u["profiles"])
    return f"""WITH expected(id,code,name,sort_order) AS (VALUES {rooms}),
    profiles(room_id,code) AS (VALUES {profiles}),
    actual AS (SELECT room_id,code FROM aureka_quality.indicator_profiles
               WHERE is_active AND status='published' AND profile_year=2026)
    SELECT count(*) FILTER (WHERE e.id IS NOT NULL AND m.is_active AND
      (e.code,e.name,e.sort_order)=(m.code,m.name,m.sort_order)) AS exact_active,
      count(m.id) AS total_rooms,
      (SELECT count(*) FROM (TABLE profiles EXCEPT ALL TABLE actual) missing) AS missing_pairs,
      (SELECT count(*) FROM (TABLE actual EXCEPT ALL TABLE profiles) extra) AS extra_pairs
    FROM expected e FULL JOIN public.master_rooms m USING(id);"""


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("--comparison-sql", action="store_true")
    args = parser.parse_args()
    rows = extract(args.source)
    if args.comparison_sql:
        print(comparison(rows))
    else:
        print(json.dumps(dict(source_sha=PIN, target_path="db/neon/quality_catalog.sql",
            scope="2026 profile metadata and audit layout. Seed sort order is not a generated ID. No assignments or historical authority inferred.",
            layout=LAYOUT, status="partial", units=rows), indent=2, ensure_ascii=False))
