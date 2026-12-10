# Native SPM, INM and monthly reporting candidates

2026-12-10. Source catalog definitions only; no production application records, secrets or reference values retrieved, transferred, or changed.

## Added
- SPM: annual profile initialization, shared-source policy, scoped internal manifest/page and source summary, idempotent workbook receipt, row-key validation, numeric method and denominator validation, validated-row protection and atomic per-row audit. Native PostgreSQL retains the set-based projections and digest operations under invoker security; no PUBLIC grants.
- INM: active actor and aggregate permission checks, source fingerprint, period discovery, private repeatable-read snapshot reader with thirteen-profile and bounded 100,000-record requirements, source page projection, public-safe safety/risk partitions, and server attestation registration. The uncalled attestation-consumption candidate is preserved at the conversion commit, not in this integration build. Include it only in a tested atomic publication transaction. It is not counted as a completed candidate mapping.
- Quality: monthly review, stale-source check, previous-calendar-month immutable validation receipt and scoped room reporting counts. Explicit Pontianak timezone for local calendar periods.

## Status and limits
23 new source routine candidate links (11 SPM, 7 INM/public feed including one native fingerprint dependency, 5 monthly). 161/359 explicitly mapped, 198 not yet reconciled. Mapping counts do not equal completed or production-ready migration.

The source conversion was initially untested. The integration candidate passed native library compilation and Rust formatting only; no production grants, data transfer, deployment or live database write. SQL/Rust compile and type parity, source fingerprint visibility under invoker RLS, null-room uniqueness, audit completeness, shared-source privilege isolation, concurrent source writers and exact calendar/decimal semantics remain unverified. SPM per-row writes are correctness-oriented candidates, not benchmarked for throughput. INM raw source rows must remain internal; only trusted calculator output may become an attestation, and publication must consume it within the same transaction. Do not expose any internal raw feed endpoint. Final INM calculation integration, publication workflow, service role bindings, session-bound RLS and Worker runtime remain incomplete.
