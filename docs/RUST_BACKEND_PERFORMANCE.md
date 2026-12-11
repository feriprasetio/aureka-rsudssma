# Rust backend performance audit — 2026-12-11
Scope: existing production-target Rust repository, native computation engine and Cloudflare Worker. No runtime activation, credential changes, patient data, paid resources, or clinical formula changes.

## Measured
CI run 48777006620, candidate a0b2278660d9a6db03bd87fe22f3146f32a992a4, release-mode synthetic hydration, 5,000 records, 40,000 reviews, median of five trials: baseline 386.424 ms, optimized 74.266 ms. Exact fixture output parity passed. 5.20x speedup, 80.78% elapsed time reduction for this specific stage. This is not an end-to-end or Cloudflare CPU benchmark. Previous verified Worker build: 1,944,275 bytes WASM, gzip 777,093 bytes (run 48773309887).
## Implemented
- Consume owned JSON rows, mutate nested maps rather than deep-clone each review; borrowed review keys; preallocate bounded index and output containers.
- Borrow outpatient form entries with the existing form_fields-over-form_data precedence, including explicit nulls.
- Worker: use borrowed PostgreSQL JSON text and measure source bytes before parsing; eliminate repeated serialization and move page records/reviews, reject oversized accumulated inputs. Raw-byte cumulative cap is intentionally conservative compared to reserialized compact JSON. Preserve source bounds and duplicate checks.
- Reuse route path, no change in dispatch precedence.
- Add synthetic baseline parity and reproducible release benchmark. Formatting fix for existing NARA bridge; preserve all authorization and privacy checks.

## Remaining work before operational maximum-performance claim
- Measure p50/p95/p99, throughput, memory and CPU on authenticated production-equivalent Worker; verify complete source data and all runtime connections first.
- Profile SPM double calculation, repeated profile normalization, INM/SPM offset pagination and source fingerprint costs at realistic cardinalities. Do not substitute approximate metrics or weaken source attestation.
- Compare index candidates using actual query plans on representative data; no blanket index deployment. Test keyset pagination with stable ordering and identical record coverage before replacing OFFSET.
- Verify Wasm size, free-tier CPU and database quotas, cold start and concurrent latency. No cached role/authorization, no shared cache of private clinical data. Native Rust API remains candidate; do not route production traffic until release gates pass.

## Cross-engine and database follow-up
2026-12-11: PostgreSQL catalog audit covered 148 application tables across 11 schemas, 639 application indexes (none invalid), plus the separate managed identity database (9 tables). The reserved postgres database is not accessible to this connector. `quality_records` has 39 indexes; `candidate_responses_indicator` and `idx_qi_responses_indicator` are identical valid nonunique btree indexes on `indicator_id`; no index was dropped. All six SPM/INM dependency functions were absent at audit time. The candidate migration aligns INM fingerprint scope with the archived-row exclusion. Worker page queries now use fixed keyset ordering, with SPM predicates pushed directly into the base query rather than scanning the set-returning function for every page. Existing native offset-based interfaces remain compatible and are not replaced. New parity CI uses 50,000 synthetic rows, tied timestamps and deep pages, checks private SQL ACLs and unchanged JSON. Governance and OPPE use single-pass counts, CSV avoids arrays of intermediate lines, and encounter cohort uses next-admission lookup and median selection. No production data, credentials, index removal or billing changes. New timings and runtime load tests are required before production performance claims.
