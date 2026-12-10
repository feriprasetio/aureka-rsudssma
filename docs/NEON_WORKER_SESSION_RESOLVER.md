# Worker session resolver: scoped database grant check

Base 2e09fc416c18a08edaf6b84e9be242f9fcd37e6e (quality aggregation branch); pinned source 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311. This adds a read-only Worker resolver over the existing identity schema and no HTTP routes. It does not cryptographically verify, mint, refresh, revoke, or import tokens or passwords. No production resources or real records are accessed.

## Interface and release boundary

`identity::resolve_verified(client, claims, requested_room)` accepts an opaque, freshly verified proof, not data copied from a request. The companion token-verifier checkpoint supports a synthetic-only issuer, not a production identity provider. It returns a session profile consisting of role, primary room and rotation status; `can_read_quality(room)` evaluates only the exact room checked in the database. Invalid claims, mismatched subject/session, revoked/expired or not-yet-issued sessions, disabled accounts, deactivated profiles and unknown/inactive roles are denied. A rotation-required identity can resolve but cannot read quality data. The permission decision must be rechecked within the same business transaction once business routes are mounted to avoid a stale grant.

No enterprise provisioning, active credential verification, JWT signing/audience/issuer checking, refresh rotation, throttle, recovery, migration of passwords, or permission checks for other modules are claimed. Do not mount routes until external verification and same-transaction binding exist. Keep `release_allowed` false.

## Source evidence and known conservative differences

The source password-rotation guard is `20261022090000_enforce_password_rotation_before_sensitive_data_access.sql`. The source quality scope in `20261130084729_quality_read_scope_and_cursor_performance.sql` allows ADMIN/PMKP cross-unit and other roles with primary room or active assignment. Target uses same branches on an explicitly requested room and additionally denies an inactive room or unknown role. Those narrower decisions are explicit migration differences to reconcile; the source predicate did not exclude inactive rooms in its room-array SQL.

## Controls and test

No new source-derived privileges outside one identity read group. Canonical tables remain FORCE RLS; grants are SELECT on needed columns only, not password/refresh digests, user names or email. Role is NOLOGIN and memberships must be separately provisioned, never granted to a browser credential. All settings are transaction-local and rolled back. Failure to establish intended runtime role and non-owner, non-BYPASSRLS enforcement stops resolution.

The CI workflow runs 22 synthetic scope/lifecycle cases in disposable PostgreSQL 18 and checks Worker formatting, locked WASM compilation, and warnings. No persistent staging and no deployment.
