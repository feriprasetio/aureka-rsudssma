"""Fail closed on unsafe development bindings; does not deploy or access Cloudflare."""
import json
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
    for name in ("wrangler.toml", "wrangler.staging.toml"):
        cfg = tomllib.loads((ROOT / "crates/aureka-worker" / name).read_text(encoding="utf-8"))
        require(cfg.get("workers_dev") is False and cfg.get("preview_urls") is False, "Public preview enabled: " + name)
        require(not cfg.get("routes") and not cfg.get("route") and not cfg.get("r2_buckets"), "Unapproved route or storage: " + name)
        if name == "wrangler.toml":
            require("account_id" not in cfg, "Default config must not select an account")
            require(len(cfg.get("hyperdrive", [])) == 1 and cfg["hyperdrive"][0]["id"] == "0" * 32, "Default config must retain placeholder")
    print("Migration lineage aggregate consistency and no-deploy binding guard: PASS.")

if __name__ == "__main__":
    main()
