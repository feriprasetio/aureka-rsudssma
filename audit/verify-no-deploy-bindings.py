"""Fail closed on unsafe development bindings; does not deploy or access Cloudflare."""
import json
import re
from collections import Counter
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

def require(ok, message):
    if not ok:
        raise SystemExit(message)

def main():
    report = json.loads((ROOT / "audit/migration-lineage-summary.json").read_text(encoding="utf-8"))
    inventory = json.loads((ROOT / "audit/supabase-source-inventory.json").read_text(encoding="utf-8"))
    require(report["source_sha"] == inventory["source_sha"], "Source SHA mismatch")
    require(sum(report["counts"].values()) == report["observed_count"] == report["candidate_count"] == inventory["migration_count"], "Lineage count mismatch")
    require(report["release_allowed"] is False, "Audit cannot authorize release")

    evidence = json.loads((ROOT / "audit/migration-lineage.json").read_text(encoding="utf-8"))
    require(evidence["source_sha"] == inventory["source_sha"], "Lineage source SHA mismatch")
    expected = {r["path"]: r["blob_sha"] for r in inventory["files"] if re.fullmatch(r"supabase/migrations/[^/]+\.sql", r["path"])}
    records = evidence["records"]
    require(len(records) == len(expected) == report["candidate_count"], "Missing migration evidence")
    require({r["path"]: r["blob"] for r in records} == expected, "Evidence does not cover exact candidate blobs")
    require(len({r["version"] for r in records}) == len(records), "Duplicate migration versions")
    counts = Counter()
    for r in records:
        require(re.fullmatch(r"\d{14}", r["version"]) and r["path"].split("/")[-1].startswith(r["version"] + "_"), "Invalid version provenance")
        content = r["content_versions"]
        names = r["same_name_versions"]
        require(isinstance(r["version_exists"], bool), "Missing version evidence")
        require(all(re.fullmatch(r"\d{14}", v) for v in content + names), "Invalid matching version")
        require(len(set(content)) == len(content) and len(set(names)) == len(names), "Duplicate candidate match")
        if len(content) > 1:
            result = "AMBIGUOUS_CONTENT"
        elif len(content) == 1:
            result = "EXACT_CONTENT_SAME_VERSION" if content[0] == r["version"] else "EXACT_CONTENT_DIFFERENT_VERSION"
        elif r["version_exists"]:
            result = "VERSION_PRESENT_CONTENT_UNPROVEN"
        elif len(names) == 1:
            result = "NAME_ALIAS_CONTENT_UNPROVEN"
        elif len(names) > 1:
            result = "AMBIGUOUS_NAME"
        else:
            result = "NO_MATCHING_VERSION_NAME_OR_CONTENT"
        require(result == r["classification"], "Incorrect lineage classification")
        counts[result] += 1
    require(dict(counts) == report["counts"] == evidence["counts"], "Inconsistent per-path summary")
    require(sum(r["version_exists"] for r in records) == report["version_membership_matches"], "Version count mismatch")
    require(evidence["release_allowed"] is False, "Lineage cannot authorize release")


    overlay = json.loads((ROOT / "audit/classification-overlay.json").read_text(encoding="utf-8"))
    previous = json.loads((ROOT / "excluded-code-manifest.json").read_text(encoding="utf-8"))
    unknown = {r["path"]: r["sha"] for r in previous["entries"] if r["c"] == "UNVERIFIED"}
    entries = overlay["entries"]
    require(overlay["source_sha"] == inventory["source_sha"], "Classification source mismatch")
    require(len(entries) == len(unknown) == 65 and {r["path"]: r["blob_sha"] for r in entries} == unknown, "Classification overlay does not cover historical unknown paths")
    require(dict(Counter(r["proposed_classification"] for r in entries)) == overlay["counts"], "Classification counts mismatch")
    require(all(r["prior_classification"] == "UNVERIFIED" and r["exclusion_approved"] is False and r["runtime_verification"] == "PENDING" and r["evidence_paths"] for r in entries), "Premature exclusion or verification")
    require(overlay["release_allowed"] is False, "Classification cannot authorize release")

    worker = ROOT / "crates/aureka-worker"
    require(not (worker / "wrangler.staging.toml").exists(), "Persistent staging config forbidden")
    cfg = tomllib.loads((worker / "wrangler.toml").read_text(encoding="utf-8"))
    require(cfg.get("name") == "aureka-rsudssma", "Unexpected production target")
    require(cfg.get("workers_dev") is False and cfg.get("preview_urls") is False, "Public preview enabled")
    require(not cfg.get("routes") and not cfg.get("route"), "Unapproved route")
    # Operator already provisioned this exact private bucket; a binding alone
    # does not authorize storage access, upload routes or production release.
    require(cfg.get("r2_buckets", []) in ([], [{"binding": "STORAGE", "bucket_name": "aureka-storage-production"}]), "Unapproved storage binding")
    require("account_id" not in cfg, "Committed config must not select an account")
    require(cfg.get("hyperdrive", []) in ([], [{"binding": "HYPERDRIVE", "id": "0" * 32}]), "Live Hyperdrive requires a separately reviewed release configuration")
    for name in ("AUREKA_NATIVE_AUTH_ENABLED", "AUREKA_NARA_ENABLED", "AUREKA_CALCULATORS_ENABLED",
                 "NARA_ALLOW_EXTERNAL_AI", "NARA_ALLOW_APPROVED_AGGREGATES", "AUREKA_DOCUMENT_INGEST_ENABLED"):
        require(cfg.get("vars", {}).get(name) == "0", f"Unapproved runtime activation: {name}")
    state = json.loads((ROOT / "migration-state.json").read_text(encoding="utf-8"))
    require(state.get("release_allowed") is False, "No-deploy audit cannot authorize production")
    require(not cfg.get("env"), "Unreviewed environment override")
    print("Migration lineage per-path consistency and no-deploy binding guard: PASS.")

if __name__ == "__main__":
    main()
