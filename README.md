# AUREKA RSUD Sultan Syarif Mohamad Alkadrie — Rust

## Current architecture and repository maintenance

GitHub Pages publishes the Rust/Leptos frontend from main; Cloudflare Worker and Neon PostgreSQL remain the backend and database target. Cloudflare Pages publishing is paused. Supabase Auth is the owner-directed identity-provider cutover target (PR #250); existing Neon/Firebase compatibility routes must remain until the new login and authorization pass end-to-end acceptance. Do not infer production readiness from merged code. See [deployment policy](docs/CLOUDFLARE_PAGES_SINGLE_DEPLOY.md) and [release evidence](docs/PRODUCTION_RELEASE_EVIDENCE.md).

The GitHub Pages workflow accepts the repository variable `AUREKA_GITHUB_PAGES_MODE`. Set it to `connected` after the production release gates pass and the Cloudflare gateway serves the managed session and quality routes. In connected mode the workflow publishes the browser-tested Supabase artifact at the existing project URL and verifies the live mode marker. An unset variable or `dashboard` selects the read-only artifact. Failed connected checks stop publication and preserve the last successful site.


Repository hygiene is implemented in `scripts/repository-hygiene.py`: guarded cleanup on trusted main changes to maintenance code, daily guarded cleanup, and manual dry-run by default. Only unchanged, old, merged, unprotected, unreferenced branch tips and allowlisted old PR preview artifacts (three-day threshold and ten newest retained) can be removed; active PRs, production artifacts, release evidence, and database resources are excluded. Never delete historical migration or clinical verification files until their replacement is validated.

## Historical migration evidence

**Status: active migration and integration — full production acceptance not yet verified.** This is the independently tested clean-Rust foundation published on the default branch so the actual code is visible in GitHub. It is not a complete replacement of AUREKA, does not process patient records, and is not authorized for production cutover.

## Source and scope

- Source baseline: [2bf2b9c2332e](https://github.com/feriprasetio/AUREKA-Hospital-Quality-Intelligence/commit/2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311) (read only).
- Published native Axum/Tokio/SQLx and Leptos CSR/WASM foundation, typed module/role/theme contracts, independently tested route resolver, and safe pure Rust computation kernels.
- The registry role matrix is **not** an authorization engine. Business endpoints, authentication, clinical formulas, UI parity, data migration and deployment remain incomplete.
- The live source build differs from the pinned baseline; no automatic rebaseline.
- No legacy application source, patient records, or credentials copied. JS in `audit/` is migration-only tooling.

## Source code

| Component | Path |
| --- | --- |
| Rust workspace | [Cargo.toml](Cargo.toml) |
| Native backend | [apps/api/src/lib.rs](apps/api/src/lib.rs), [main.rs](apps/api/src/main.rs) |
| WASM frontend | [apps/web/src/main.rs](apps/web/src/main.rs) |
| Shared contracts | [crates/contracts/src/lib.rs](crates/contracts/src/lib.rs) |
| Route resolver | [crates/contracts/src/navigation.rs](crates/contracts/src/navigation.rs) |
| Computation kernels | [crates/engine](crates/engine) — ordered sum, SPM rollup and governed monthly/multi-month calculations, Realcost reconciliation, logbook evidence preview, CP rates, incident grading, patient aggregate validation |
| Migration checkpoint | [migration-state.json](migration-state.json) |

## Build and test (isolated development only)

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --release -p aureka-api
cargo build --locked --release --target wasm32-unknown-unknown -p aureka-web
cd apps/web && trunk build --release --locked
```

Use only a dedicated synthetic PostgreSQL database for integration tests. Do not configure production credentials. GitHub Pages is the active frontend publication path; Cloudflare Pages publishing remains paused. Historical statements below describe the original migration snapshots, not current runtime readiness.

## Verified evidence

- [Native + WASM foundation and cargo-audit CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48450184312). One allowed unmaintained-dependency advisory remains for review (RUSTSEC-2024-0436).
- [Route differential CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48450353408): 42,865 synthetic cases matched the pinned source implementation.
- [Computation kernel differential CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48452103894): 43 cases; 5,136 synthetic Realcost rows and 5,130 logbook rows. Native and WASM builds pass. Not full business workflow parity.
- [Clinical and safety differential CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48457987724): 570/570 synthetic cases, native/WASM engine builds pass. No clinical workflow or authorization parity claimed.
- [SPM differential CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48458815256): 2,976/2,976 monthly and aggregation cases matched; native and WASM engine builds pass.
- [Access navigation differential CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48459725333): 29,952/29,952 source navigation cases; session gate and unit scope unit tests pass. No server auth or data authorization parity claimed.
- [Server authentication adapter CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48460942561): five authentication tests, seven total backend unit tests, full locked workspace regression pass. Optional development session endpoint; no live authentication or production clinical authorization claim. See [server auth documentation](docs/SERVER_AUTH.md).
- [Local computation REST API CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48461833150): seven synthetic calculators, HTTP validation and full workspace checks pass. No production business endpoints.
- [Leptos browser preview CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48467740702): seven calculators and nine theme/mode selections, mobile-width and invalid-input checks pass.
- [Approved palette browser CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48468321167): six palettes × 18 tokens and system-mode switching pass. Local synthetic preview only; not full application visual parity.
- [Static dependency audit](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48447479842): 1,270 source files inventoried.

## Remaining gates

See [migration-state.json](migration-state.json), [functional-parity-matrix.json](functional-parity-matrix.json), and historical phase PRs [#1](https://github.com/feriprasetio/aureka-rsudssma/pull/1), [#2](https://github.com/feriprasetio/aureka-rsudssma/pull/2), [#3](https://github.com/feriprasetio/aureka-rsudssma/pull/3), [#4](https://github.com/feriprasetio/aureka-rsudssma/pull/4). Publishing a development snapshot does not close or waive migration phase gates. Production cutover requires explicit approval after the full migration and tests.

Public projection differential CI: [526 synthetic cases](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48468888139). No production publication route.

Public feed projection: [694 synthetic differential cases](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48469419130). No live feed or public route.

Public feed port retains the source whitelist and suppresses entire unsafe partitions; the INM feed removes profile-code provenance and limits trends to six same-unit months. The closed-period helper accepts a trusted Asia/Pontianak current month; clock integration and publication approval are not implemented. This is not a comprehensive privacy audit.

Batch development: see [public/safety/data scope](docs/BATCH_PUBLIC_SAFETY_DATA.md). Survey differential CI [210 cases](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48470207697) and snapshot unit tests pass. Full workspace and browser verification pending.

Staging quality read adapter [mock CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48471082530) passed; live staging/RLS validation pending.

Quality workspace batch: [3,822 synthetic source differential cases passed](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48471927272). Full workspace/browser gate pending. See [scope](docs/BATCH_QUALITY_WORKSPACE.md).

Quality workspace batch merged after [full native/WASM/browser CI](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48472098320). New import and clinical contracts batch pending CI: [scope](docs/BATCH_IMPORT_CLINICAL_CONTRACTS.md).

Import and clinical contracts: [1,407 synthetic cases, full workspace CI passed](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48473524957). Structured forms and tabular batch: [scope](docs/BATCH_WORKSPACE_FORMS.md), pending CI.

Structured workspace and tabular batch merged after [full CI and browser checks](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48474605934); 965 source differential cases passed. Governance/workforce batch pending verification: [scope](docs/BATCH_GOVERNANCE_WORKFORCE.md).

Governance/workforce [3,308 source differential cases passed](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48475343890); full workspace CI pending.

Governance/workforce merged after [full CI and browser forms](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48475547265). Staging session UI batch pending verification: [scope](docs/STAGING_SESSION_UI.md).

Staging session adapter: [mock CI passed](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48476288511); full browser and workspace gate pending.

## Production-only consolidation (2026-12-10)

PR #24 was merged to main after 21 CI workflows passed. The previously omitted native XLSX inspection and pure NARA artifact/routing components were recovered in PR #25; the corrected predecessor passed [native workbook/NARA parity](https://github.com/feriprasetio/aureka-rsudssma/actions/runs/48499570356) (480 table cases, 270 visual cases, 324 workbook routing cases, and synthetic XLSX inspection). This is not a production import or AI runtime. See [consolidation scope](docs/NATIVE_WORKBOOK_NARA_CONSOLIDATION.md), [release preparation](docs/NATIVE_WORKBOOK_NARA_RELEASE.md), and [production-only environment decision](docs/PRODUCTION_ONLY_CONSOLIDATION.md). Historical PRs #1–4 and #23 are reconciled as merge ancestry, retaining the newer verified implementation and audit checkpoints; phase acceptance remains separate. No automatic deployment.
