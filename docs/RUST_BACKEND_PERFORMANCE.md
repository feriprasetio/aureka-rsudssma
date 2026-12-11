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
