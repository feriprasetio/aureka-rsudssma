# Rust workspace — isolated foundation

Draft phase 03, prepared in parallel because compiler/build infrastructure is independent of clinical rules. The unresolved phase 00–02 gates still prohibit merging or releasing this branch.

- `crates/contracts`: typed source-registry navigation roles and theme/mode contracts. Navigation eligibility is NOT authorization. No patient access is granted by these types.
- `apps/api`: native Axum/Tokio service with bounded SQLx pooling; liveness and readiness only, no patient or domain endpoint.
- `apps/web`: minimal Leptos CSR/WASM compilation target using Trunk. Not a parity implementation or a publishable landing page.
- Source SHA: `2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311`. No source application code or data copied.
- PostgreSQL integration tests use an isolated synthetic service; never production.
- No deployment credentials, real records or fallback demo clinical data. No automatic production deployment.
- Commit Cargo.lock after the resolver output is retrieved from CI. Do not merge while missing, or while audit, security and parity gates remain outstanding.
