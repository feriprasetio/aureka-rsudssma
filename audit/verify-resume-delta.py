"""Verify pinned source delta against historical manifests; no production access."""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
def read(path):
    return json.loads((ROOT / path).read_text(encoding="utf-8"))

def require(ok, message):
    if not ok:
        raise SystemExit(message)

def blobs(repo, ref):
    raw = subprocess.check_output(["git", "-C", repo, "ls-tree", "-r", "-z", ref])
    result = {}
    for item in raw.split(b"\0"):
        if not item:
            continue
        meta, path = item.split(b"\t", 1)
        _, kind, sha = meta.decode("ascii").split()
        if kind == "blob":
            result[path.decode("utf-8")] = sha
    return result

def counts(tree):
    return {
        "blobs": len(tree),
        "migrations": sum(p.startswith("supabase/migrations/") and p.count("/") == 2 and p.endswith(".sql") for p in tree),
        "edge_entrypoints": sum(p.startswith("supabase/functions/") and p.count("/") == 3 and p.endswith("/index.ts") for p in tree),
    }

def main(repo):
    d = read("audit/source-drift.json")
    old = blobs(repo, d["baseline_sha"])
    new = blobs(repo, d["candidate_sha"])
    require(d["baseline_unchanged"] and not d["release_allowed"], "Unsafe baseline or release status")
    entries = []
    for name in ("active-code-manifest.json", "excluded-code-manifest.json"):
        manifest = read(name)
        require(manifest["baseline_sha"] == d["baseline_sha"], "Historical baseline changed")
        entries.extend(manifest["entries"])
    require(len(entries) == len(old) and {x["path"]: x["sha"] for x in entries} == old, "Historical manifest differs from Git tree")
    require(sum(x["c"] == "UNVERIFIED" for x in entries) == d["historical_manifest_verification"]["unverified"], "Unverified classification count changed")
    inventory = read("audit/supabase-source-inventory.json")
    require(inventory["source_sha"] == d["candidate_sha"], "Wrong inventory source SHA")
    items = inventory["files"]
    require(len(items) == len({x["path"] for x in items}), "Duplicate inventory path")
    require({x["path"]: x["blob_sha"] for x in items} == {p: sha for p, sha in new.items() if p.startswith("supabase/")}, "Candidate Supabase inventory differs from Git tree")
    c = d["comparison"]
    require(counts(old) == c["baseline_counts"] and counts(new) == c["candidate_counts"], "Source counts differ")
    actual = {p for p in old.keys() | new.keys() if old.get(p) != new.get(p)}
    covered = set()
    for x in c["changes"]:
        path, previous = x["path"], x["previous_path"]
        require(old.get(previous or path) == x["old_blob"] and new.get(path) == x["new_blob"], "Delta blob mismatch: " + path)
        if previous:
            require(previous not in new and path not in old, "Unexpected rename: " + path)
            covered.add(previous)
        covered.add(path)
    require(covered == actual, "Unaccounted source delta")
    for name in ("migration-state.json", "functional-parity-matrix.json"):
        cp = read(name)["resume_delta_p00"]
        require(cp["source_sha"] == d["candidate_sha"] and cp["parity_baseline_sha"] == d["baseline_sha"] and not cp["release_allowed"], "Checkpoint mismatch: " + name)
    print(f"P00 metadata check: {len(old)} baseline blobs; {len(new)} candidate blobs; {len(actual)} changed paths; no rebaseline.")

if __name__ == "__main__":
    main(sys.argv[1])
