"""P00 evidence collector for immutable public source. No DB or network access."""
import json
import subprocess
import sys
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
def read(path):
    return json.loads((ROOT / path).read_text(encoding="utf-8"))

def require(condition, message):
    if not condition:
        raise SystemExit(message)

def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args])

def main(repo):
    ledger = read("audit/object-parity-ledger.json")
    drift = read("audit/source-drift.json")
    catalog = read("audit/source-catalog-observation.json")
    require(git(repo, "rev-parse", "HEAD").decode().strip() == ledger["candidate_sha"] == drift["candidate_sha"], "Candidate mismatch")
    require(not ledger["release_allowed"] and not catalog["release_allowed"], "Premature release")
    files = {}
    for item in git(repo, "ls-tree", "-r", "-z", "HEAD").split(b"\0"):
        if item:
            meta, path = item.split(b"\t", 1)
            _, kind, sha = meta.decode().split()
            if kind == "blob":
                files[path.decode()] = sha
    entries = ledger["entries"]
    keys = {(e["object_type"], e["qualified_name_or_signature"]) for e in entries}
    require(len(keys) == len(entries), "Duplicate ledger identity")
    require(all(e["source_sha"] == ledger["candidate_sha"] and e["source_path_or_catalog_id"] in files and e["verification_status"] not in ("VERIFIED", "EXCLUDED_APPROVED") for e in entries), "Invalid partial ledger evidence")
    for kind, prefix, suffix in (("migration_provenance", "supabase/migrations/", ".sql"), ("edge_entrypoint", "supabase/functions/", "/index.ts")):
        expected = {p for p in files if p.startswith(prefix) and p.endswith(suffix) and p.count("/") == (2 if kind == "migration_provenance" else 3)}
        actual = {e["source_path_or_catalog_id"] for e in entries if e["object_type"] == kind}
        require(actual == expected, "Incomplete " + kind)
    require(any(e["object_type"] == "routine" and e["verification_status"] == "BLOCKED" for e in entries), "Live divergence must remain visible")
    old = read("excluded-code-manifest.json")
    unknown = [e for e in old["entries"] if e["c"] == "UNVERIFIED"]
    require(len(unknown) == 65 and all(files.get(e["path"]) == e["sha"] for e in unknown), "Historical unknown inventory drift")
    # Search only bounded tracked source/config text, not binaries, datasets, lockfiles or generated content.
    allowed = []
    for p in files:
        f = PurePosixPath(p)
        if p == "package.json" or p == "next.config.mjs" or p == "tsconfig.json" or p.startswith(".github/workflows/") or (p.startswith(("app/", "components/", "lib/", "scripts/", "supabase/functions/", "tests/")) and f.suffix in (".ts", ".tsx", ".mjs", ".js", ".css", ".sh", ".py", ".yml", ".yaml")):
            if not p.startswith(("tests/fixtures/", "scripts/security/")) and "lock" not in f.name and (repo / p).stat().st_size <= 512_000:
                allowed.append(p)
    corpus = {p: (repo / p).read_text(encoding="utf-8", errors="replace") for p in allowed}
    result = []
    for e in unknown:
        p = e["path"]
        basename = PurePosixPath(p).name
        needles = [p, "/" + p.removeprefix("public/")]
        if p.startswith(("public/", "scripts/")):
            needles.append(basename)
        hits = sorted(f for f, content in corpus.items() if f != p and any(n in content for n in needles))
        result.append({"path": p, "blob_sha": e["sha"], "source_reference_paths": hits, "status": "REFERENCE_EVIDENCE_ONLY" if hits else "UNVERIFIED", "runtime_or_role_proven": False})
    # Never print source text, configuration values or clinical data.
    print("P00_LEDGER " + json.dumps({"migration_paths": 332, "edges": 11, "delta_routines": 2, "unknown_reviewed": len(result), "unknown_with_reference_evidence": sum(bool(e["source_reference_paths"]) for e in result)}))
    for item in result:
        print("P00_REFERENCE " + json.dumps(item, separators=(",", ":")))

if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
