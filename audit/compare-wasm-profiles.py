"""Compare complete synthetic profile evidence, never choose or deploy a release."""
import json
import sys
from pathlib import Path
from statistics import median


def summary(path, profile):
    data = json.loads(path.read_text())
    if data["profile"] != profile or len(data["runs"]) != 3:
        raise ValueError("Incomplete or mislabeled run")
    runs = data["runs"]
    if any(r["errors"] or len(r["sum_samples"]) != 5 or r["warm"]["wasm_transfer"] != 0
           or r["cold"]["hidden_lab_nodes"] != 0 for r in runs):
        raise ValueError("Failed browser/correctness/cache regression")
    wasm = [a for a in data["assets"] if a["name"].endswith(".wasm")]
    if not wasm:
        raise ValueError("Missing WASM")
    return {
        "raw_bytes": sum(a["raw_bytes"] for a in wasm),
        "gzip_bytes": sum(a["gzip_bytes"] for a in wasm),
        "brotli_bytes": sum(a["brotli_bytes"] for a in wasm),
        "cold_lcp_ms": median(r["cold"]["lcp_ms"] for r in runs),
        "warm_lcp_ms": median(r["warm"]["lcp_ms"] for r in runs),
        "cold_longtask_ms": median(r["cold"]["longtask_ms"] for r in runs),
        "cold_cls": median(r["cold"]["cls"] for r in runs),
        "route_ms": median(r["route_ms"] for r in runs),
        "sum_dispatch_ms": round(median(s["dispatch_ms"] for r in runs for s in r["sum_samples"]), 2),
        "sum_next_paint_proxy_ms": round(median(s["next_paint_proxy_ms"] for r in runs for s in r["sum_samples"]), 2),
    }


root = Path(sys.argv[1])
profiles = {name: summary(root / (name + ".json"), name)
            for name in ("baseline", "size-s", "size-z")}
base = profiles["baseline"]
for name, stats in profiles.items():
    print(name, json.dumps(stats, sort_keys=True))
    if name != "baseline":
        print("  relative_brotli_reduction_pct:",
              round(100 * (1 - stats["brotli_bytes"] / base["brotli_bytes"]), 2))
        print("  cold_lcp_delta_ms:", stats["cold_lcp_ms"] - base["cold_lcp_ms"])
        print("  calculation_dispatch_delta_ms:", round(stats["sum_dispatch_ms"] - base["sum_dispatch_ms"], 2))
print("Synthetic paired comparison only. No production SLA, INP certification or automatic promotion.")
