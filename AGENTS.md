# AUREKA Rust continuation: instructions for contributors and agents

The source reference is `feriprasetio/AUREKA-Hospital-Quality-Intelligence`. Source policy provenance: candidate commit `d25b6a335add22456e0f4bfc931d59f083d61952`, `AGENTS.md` blob `8936f37fff50319c8abfbafe4534e373f9858de1`. The earlier parity baseline remains authoritative where not explicitly revalidated. Do not silently rebaseline. The source repository is read-only.

## Scope and stack
- Owner direction 2026-12-10: consolidate migration code through PRs into `main`; production is the only persistent target environment. No separate staging database, Worker, preview deployment, or staging credentials. Use isolated ephemeral CI PostgreSQL/browser tests. Never confuse a main-branch code merge with authorization to activate live service. No force push or bypass of review/CI.
- Reuse `crates/engine`, `crates/contracts`, `crates/aureka-worker`, `apps/web`; `apps/api` is a temporary native test harness, not the production backend.
- Target: Rust Worker, Hyperdrive, least-privilege Neon PostgreSQL, private R2, Leptos CSR/Trunk and pure CSS. Supabase Auth is the owner-directed identity-provider cutover target (PR #250); do not use Supabase as a replacement clinical database. Preserve existing provider/session compatibility until verified cutover. No duplicate computation engine, restored dead components, external UI kits, or unapproved dependency changes.
- Review the active-code/excluded manifests, migration state, parity matrix, source drift and object ledger before edits. Follow the P00–P19 dependency order in the approved roadmap; independent synthetic work may proceed with explicit scope, but no dependent phase is promoted when a gate is open.
- Read DESIGN.md and SECURITY.md before changes. Clinical formulas, order, rounding, definitions, status, unit scope, RBAC, RLS, and user-visible behavior must match evidence, not guesswork. Preserve explicit source version differences.

## Efficient review
Use scoped rg or Git tree/path queries. Do not dump lockfiles, generated build directories, dependencies, large datasets, or patient/fixture records into agent context. Build tools may consume lockfiles normally. Do not add speculative APIs or dependencies.

## Verification and checkpoints
- Native workspace: `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`.
- Run source differential tests at the appropriate pinned SHA, synthetic PostgreSQL role/unit tests, frontend WASM/Trunk build and browser tests, Worker WASM and native dependency checks; require total uncompressed Worker WASM strictly below 3,000,000 bytes. Worker isolated lock must be committed and reproducible before release.
- Run dependency, secret, and security scans; record warnings and failures, including unavailable tests. No automatic deployment. Keep release_allowed false until all release gates pass; CI and main-branch consolidation are not release or full parity. Protected validation required by the roadmap must be satisfied by a safe equivalent approved by the owner before cutover.
- Update migration-state.json and functional-parity-matrix.json each batch with exact source/target SHA, changed files, commands, CI evidence, remaining blockers, next gate. Use object-level evidence for completion; no invented percentage or unapproved exclusion.
- Never transfer real patient records, production credentials or private security findings to a public repo. No production database writes/deletes, billing changes, production cutover, or Pages deployment without explicit approvals as applicable.
