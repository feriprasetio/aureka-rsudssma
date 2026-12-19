# Quality parity evidence

Use the exact revisions in checkpoint.json. The existing matrix and migration state remain in scope, including the protected production gates. This directory covers reference contracts and synthetic tests. A successful probe is not evidence of a production grant, clinical write or deployment.

## Reproduce the source comparison

Use Node 24, Python 3, Git, Rust from the repository toolchain and a Docker daemon with a disposable PostgreSQL 18 Alpine image. Start in the target repository root with SOURCE pointing to a clean source checkout at the recorded commit. CACHE_PARENT must be a private directory outside both checkouts. Use a dedicated directory per extraction revision.

```bash
set -euo pipefail
node audit/quality-parity/extract.mjs "$SOURCE" "$CACHE_PARENT"
roots=("$CACHE_PARENT"/*)
test "${#roots[@]}" = 1
export AUREKA_QUALITY_CACHE="${roots[0]}"
for task in layout observations workbook; do
  node "audit/quality-parity/$task.mjs" "$SOURCE" "$AUREKA_QUALITY_CACHE"
done
python3 audit/quality-parity/revisions.py "$SOURCE" "$AUREKA_QUALITY_CACHE"
node audit/quality-parity/revised-forms.mjs "$SOURCE" "$AUREKA_QUALITY_CACHE"
cargo test --locked -p aureka-engine --test quality_forms -- --include-ignored
bash audit/quality-parity/worksheets.sh
```

The source oracle runs pinned TypeScript functions, including selected pure helpers from the actual editor. Review their line ranges before advancing the pin. The extraction index records Git blobs and SHA-256 digests. Separate derived fixtures use dependency digests. Only the 86 changed entries are evaluated in the additional migration fixture. The isolated replay reads three bounded catalog patches from Git objects and has no production service connection. It does not apply RPC definitions or clinical backfills.

contracts.json uses stable year and code references. The cache pointers resolve exact definitions, schema, field options, ordered choices and expected calculations. Technical profile IDs and versions are absent from the published Git reference. The synthetic record identifiers have no production meaning. Never publish the cache or use the reference to seed an operational database.

## Interpret results

Read tests.json with diff.json. The worksheet test covers private numeric sheets, isolation and revision history. Clinical acceptance requires the effective versioned profile presented to an authorized user. The staff catalog currently exposes only limited metadata. No historical form is substituted when an effective version is missing. The High Alert simulation is local and sends no observation.

FINAL_REPORT.json leaves unknown denominators unset. Reference counts are lower bounds. No verified calculation, header comparison or synthetic permission test closes an entire category by itself.
