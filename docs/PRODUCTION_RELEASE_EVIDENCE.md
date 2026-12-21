# Exact production release evidence (validate only)

This control does not deploy anything, verify external attestations on its own,
or make the application production-ready. Leave release_allowed false until
the independently reviewed evidence is complete. Do not commit any production
identifiers beyond approved Git SHAs and non-sensitive references. Never commit
clinical data, credentials, approval screenshots or restricted audit results.

1. In main, freeze the candidate commit approved for production. Obtain CI,
   reconciled data, UAT, and authorization evidence for that full candidate SHA.
   Build and verify the deployable Worker and Pages payloads from that exact
   revision. Freeze their bytes and record SHA-256 digests.
2. Set production_release_evidence in migration-state.json with one item per
   gate: functional_parity, security, production_data_reconciliation,
   performance, rollback, uat, and production_cutover_approval. Every item needs
   result "pass", candidate_sha equal to the candidate revision and a
   non-sensitive reference to actual evidence. Set release_allowed true only
   when verification is complete.
3. Add release/production-approved.json with schema_version 1, candidate_sha
   (40 lowercase hexadecimal characters), and artifacts.pages_sha256 and
   artifacts.worker_sha256 (64 lowercase hexadecimal characters each). The
   released commit must change this marker; only migration-state.json may
   additionally change. The first parent of the approval commit on main must
   be the tested candidate. If main moves, revalidate on the new candidate.
4. Use a clean Git checkout with the first parent available. Supply file paths
   via AUREKA_RELEASE_PAGES_ARTIFACT and AUREKA_RELEASE_WORKER_ARTIFACT, then run
   node audit/check-production-release.mjs. The uploader must subsequently
   consume the exact files that were hashed; do not rebuild them after the
   check or substitute other assets. If signed artifacts or provenance checks
   are available, verify them before proceeding.

The existing Cloudflare marker command alone cannot pass without both verified
artifacts. Do not bypass the check, do not create a placeholder approval
marker, and do not authorize a Cloudflare build that rebuilds bytes after the
check. Credential setup, reviewed upload orchestration, and readback/smoke
remain separate steps. No preview or permanent staging deployment is needed.

## Exact Worker-only activation path

The manual **Approved exact Worker release (manual)** workflow downloads the exact approved candidate artifact from GitHub, verifies the package ZIP and both payload digests, and runs the existing committed release guard. Configure a protected worker-production-release environment with an independently reviewed Workers Scripts Write token and required reviewer protection before any activation. Default activate=false validates only. With explicit activation and current active/latest UUID leases, it uploads the exact Rust JS/WASM bytes using deploy=false, inherits and compares every binding and runtime setting from the existing active Worker, verifies module readback, checks unchanged deployment and subdomain, then activates 100% of Worker traffic and reports the rollback UUID. No Pages publication, route modification, feature flag enablement or automatic rollback is performed. Complete live acceptance after activation. The legacy Cloudflare Git trigger must not rebuild after approval; use this exact-artifact route instead. Do not retry historical failed builds.

## Same-origin clinical catalog

The Pages service proxy forwards a body-less POST to `/api/v1/quality/catalog`. The Rust Worker verifies the production origin and application session, rejects cookies, queries and non-empty bodies, and reads the catalog through the scoped worksheet function in a read-only transaction. The RPC determines role and room scope. Staff requests continue to require authentication independently of any offline migration.

Provision the following bindings independently in the protected release environment. Keep the feature disabled during migration. The paired uploader inherits existing bindings and checks the actual Hyperdrive origin, TLS, database, cache and role before upload. It does not create credentials or switch these features on.

| Capability | Opt-in flag | Uncached Hyperdrive | Database role | Rate limiter |
| --- | --- | --- | --- | --- |
| Catalog | AUREKA_QUALITY_CATALOG_ENABLED | WORKSHEET_HYPERDRIVE | aureka_worksheet_runtime | CATALOG_RATE_LIMITER |
| Private drafts | AUREKA_EPISODE_DRAFTS_ENABLED | EPISODE_HYPERDRIVE | aureka_episode_runtime | EPISODE_RATE_LIMITER |

Run `bash audit/quality-parity/episodes.sh --worker-drafts` with the pinned Rust, wasm-bindgen and Wrangler tools for the synthetic Pages-to-PostgreSQL rehearsal. Confirm the separate GitHub gateway configuration when publishing to that origin. Complete the release evidence and protected acceptance checks above before enabling clinical reads or writes.
