# Supabase to Rust/Neon migration batch 01

Development only; no Pages or production deployment.

- P00: exact source tree inventory at d25b6a335add22456e0f4bfc931d59f083d61952; 332 migrations, 11 Edge entrypoints. Every file still needs effective contract/dead-code classification. Prior parity baseline unchanged.
- P02: Neon staging branch ready; dedicated restricted probe role, Hyperdrive created with caching disabled. Direct Neon tests returned zero rows without context and one own row/zero foreign rows for both synthetic units. Worker-to-Hyperdrive execution not yet verified.
- P03: initial six identity tables with FK/indexes and forced RLS, no permissive policies/grants. Based on source foundation and username/rotation migrations; not a full schema or source-equivalent auth service. No password hashes or real users migrated. Later profile, RBAC, grants, audit and recovery migrations must be reconciled against effective source DDL.
- Staging binding is restricted to synthetic probes; it must not be reused as the production application role. R2 remains unavailable. No production credentials or patient data.
- CI: synthetic PostgreSQL 18 schema and unit isolation tests plus existing native/WASM workflows. No deployment workflow.
