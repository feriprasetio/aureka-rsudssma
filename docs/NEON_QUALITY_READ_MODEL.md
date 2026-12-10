# Neon quality read-model checkpoint (not released)

Base target: a75abd82439072e55c2b2d7afb264a839f0c7227. Source parity baseline: 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311. The source is read-only. This first narrow slice mirrors the existing Rust harness shapes for indicator profiles, room month counts and reporting status. It does not copy source application rows or reconstruct production DDL.

- Quality read model: `db/neon/0001_quality_read_model.sql`. Forced RLS with no default grants and a closed room context; supplying the same transaction context from an untrusted request does not establish identity or authorization.
- Worker Rust adapter: `crates/aureka-worker/src/quality.rs`. Read-only rollback, server-authorized room/scope, deterministic cursor order, bound values, bounded rows, sanitized errors. An HTTP route is deliberately not registered.
- Verification: ephemeral GitHub CI PostgreSQL 17, local synthetic data, actual Worker query files, non-owner/non-BYPASSRLS role, pagination, room isolation, no-context/rollback behavior, and month/status projections. No persistent staging and no deployment in this workflow.
- Before this batch can support release: map source published-profile enums, cohort/RPC semantics, and grant ownership with object-level evidence. Complete session and permission checks, audited import and reconciliation, restore/rollback rehearsal and end-to-end Worker/Hyperdrive validation. Do not apply this migration to production or expose routes from this checkpoint. `release_allowed` remains false.
