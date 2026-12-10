# Production release and rollback: AUREKA Rust

This is an operator checklist, not a deployment workflow or an approval record. Only the new repository and its intended production resources are in scope. Keep legacy AUREKA serving until the new release is accepted. Use ephemeral, synthetic-only CI; do not create a persistent staging environment.

## 1. Record release evidence against one candidate

Record the exact source baseline, candidate SHA, immutable artifact digests and CI run links. An operator must attest to each gate in `audit/check-production-release.mjs`. A green merge or health check is not sufficient.

| Gate | Minimum evidence |
| --- | --- |
| Functional parity | Active internal modules and public routes mapped to source behavior. Exercise real browser workflows with the Rust Worker, not just the native HTTP harness. Verify Clinical Pathway navigation, room scope, metrics and date boundaries, forms, exports and relevant storage. Record remaining exceptions without silently dropping source features. |
| Security | Confirm approved institutional authentication, revocation, role and unit isolation, non-owner Neon login, forced RLS where required, private storage and publication rules. Confirm that fixture authentication and loopback paths are absent from the release artifacts. |
| Data reconciliation | An authorized operator reconciles source and destination by unit, period, counts and key aggregates, records exceptions and approves resolution. The working reports, patient data and credentials stay in the restricted institutional environment. |
| Performance | Compare representative authenticated and public flows against the existing app using fixed datasets, load profiles and agreed thresholds. Save both results and the test conditions. Confirm the Worker WASM is strictly below the repository's 3,000,000-byte limit. |
| Rollback | Rehearse application and database recovery independently; name the operator, agreed recovery-time and recovery-point targets, and how to reconcile writes after a cutover. Record evidence, not only procedures. |
| Acceptance and cutover | Record authorized UAT sign-off and accepted operational checklists. Verify the release window, which system may accept writes, exact candidate commit and owners for verification and recovery. |

Keep production blocked if any gate is missing, inconclusive or applies to an older candidate. Run `node audit/check-production-release.mjs` against the candidate before any release step. The script is an operator check and does not intercept Cloudflare builds.

### Recovery evidence already collected (synthetic only)

- [Quality restore rehearsal](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48528726851): PostgreSQL 18 logical backup restored into a disposable database. The checks cover the snapshot boundary, replay and next generation, forced RLS and function permissions.
- [Identity restore rehearsal](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48528832328): synthetic identity schema and rows restored in isolated CI, including scope checks, sequence continuity and dump comparison.
- Neither rehearses the running Cloudflare deployment pair, an actual Neon recovery point, or switching service back to legacy. Record a timed rehearsal with a compatible artifact pair and scoped authorized data-recovery verification before marking the production rollback gate passed.

## 2. Verify the deploy path before touching main or production

- Confirm how Cloudflare Pages is wired and whether it has a previous approved production deployment. A Direct Upload project does not need automatic deployments for migration commits. Use only the approved release build for the intended production project.
- Check Workers Builds branch filters, path filters, root directory and deploy command in Cloudflare. A broad `main` trigger running `wrangler deploy` can run without this repository's gate. Do not rely on a missing binding or past build failure as the safeguard. If the trigger can bypass the gate, stop and have the authorized operator align it with the intended release path before a release-eligible merge. Do not switch on a new auto-deploy path merely to test it.
- Use the approved production bindings and secret store. A placeholder Hyperdrive ID or a database owner credential is not acceptable. Verify query-cache policy for authenticated reads, the runtime role and private storage. No test fixtures or tokens may enter this environment.

Current test boundary: [Workerd with disposable PostgreSQL](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48582957148) passed nine local readiness checks and eight Quality request checks, including scoped data, denied cross-unit access and revoked sessions. The Quality transport exists only in the explicit test build. This has not tested the production TLS handshake, provider pooling or institutional login. The [separate Chromium Mutu test](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48582957143) reaches PostgreSQL through a native test server, not through Workerd. Do not join their evidence into a single end-to-end production result.

## 3. Release, observe and recover

1. Record the currently serving release and available recovery targets. Verify the legacy fallback without changing its code or routing. Confirm the actual Neon restore window and approved recovery point; confirm who can restore and who can inspect the result.
2. Once all gates pass and the release is authorized, use the approved path on the exact `main` commit. Check the Worker version and Pages deployment match the candidate; verify the production binding path through approved non-destructive checks. Leave legacy traffic unchanged until those checks pass.
3. Verify public entry, approved test-account login, at least one correct scoped read per critical workflow, representative error handling and browser navigation. Do not submit synthetic patient records to production. Check that aggregate comparisons still match and that approved telemetry is clean.
4. Stop or revert on failed authorization or isolation, data mismatch, a critical workflow failure, inability to trace the release artifact, or breach of the agreed reliability threshold. If the new app has accepted writes, stop additional writes and reconcile them before switching users back. Do not enable both systems for writes unless reconciliation explicitly supports it.
5. Restore the previous verified Worker and Pages versions as a compatible pair when available. The first Pages deployment has no prior Pages release to select: keep or return users to the verified legacy service instead. Recheck login, authorized scope, data access and telemetry following recovery.
6. Application rollback does not restore Neon data. Use a separately authorized restore only after confirming scope, preserving changes needed for reconciliation and reviewing the loss window. Never restore over live writes as part of an automatic application rollback.

Provider references: [Cloudflare Workers rollback](https://developers.cloudflare.com/workers/versions-and-deployments/rollbacks/), [Cloudflare Pages rollback](https://developers.cloudflare.com/pages/configuration/rollbacks/), [Neon instant restore overview](https://neon.com/faqs).
