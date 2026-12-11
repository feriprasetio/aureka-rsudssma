# Native auth schema rehearsal and production-only release boundary

## Verified starting point (2026-12-11, read-only Neon catalog)
Production has the six identity foundation relations, all with forced RLS. It lacks access_sessions, login_rate_windows, native_security_events, must_change_password_at, pgcrypto in extensions, and the aureka_native_auth_runtime role. No application RLS policies were observed. No credentials or patient rows were read. Do not replay the already-applied 0001 foundation on production.

## Dependency order to rehearse
1. 0001_identity_foundation.sql (fresh CI database only)
2. 0002_password_rotation_metadata.sql
3. native_auth_sessions_candidate.sql
4. native_security_events_candidate.sql
5. native_auth_schema_ci.sql (synthetic only; transaction rolled back)
6. native_auth_catalog_preflight.sql (read-only catalog, can be run on production)

The new CI service is discarded with the job. No Neon branch, Cloudflare preview or staging deployment is created. This rehearses structural dependencies, digest constraints, bcrypt compatibility, audit immutability and closed privileges. It does not prove authorized runtime queries or data migration. In particular, the native Worker needs reviewed column grants and scoped policies, independent role/session checks, and real password hash compatibility. Do not grant table-owner/BYPASSRLS privileges or add permissive policies simply to make tests green. The native-auth feature flag remains disabled.

## Release control
The Cloudflare Workers Build trigger was updated to root /crates/aureka-worker, branch main, path include release/production-approved.json, deploy command beginning with the existing check-production-release.mjs. Ordinary code merges must not trigger production deployment. The approval marker is intentionally not created in this PR. Before adding it, verify all release evidence, explicit institutional cutover approval, actual least-privilege bindings, configured API origin and exact candidate artifact. Keep the current system operational until a rollback-capable cutover is approved.

Neon branch protection was attempted but the API returned 422: unsupported on the current plan. No plan upgrade or paid change was made. Protection or an approved compensating control is required before production data cutover.
