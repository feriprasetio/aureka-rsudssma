# AUREKA deployment policy: GitHub Pages primary; Cloudflare Pages publishing paused

GitHub Pages (https://feriprasetio.github.io/aureka-rsudssma/) and Cloudflare Pages are both production release destinations. Both build the same main source and Google-only Neon configuration; only asset base paths and hosting adapters differ. GitHub Pages publishes the production build automatically on main. Synthetic fixture builds remain isolated in CI and must never be published. Both use the canonical Pages API and its Rust Worker service binding. GitHub authentication is bearer-only through three exact managed-session endpoints; no cross-origin cookies or legacy password routes. The GitHub origin covers all repositories on that account, not just one path, so review the account's hosted sites and use a dedicated custom domain for stronger isolation before processing sensitive clinical data.

Cloudflare Pages: existing Direct Upload project https://aureka-rsudssma.pages.dev, production branch main. No Git integration, push-triggered or PR-triggered production deployments. Candidate builds and regression tests do not consume Pages deployments.

## Temporary owner-directed pause

GitHub Pages is the only actively published user-facing frontend. Keep the existing Cloudflare Pages deployment online as the canonical API gateway and retain the Rust Worker, Neon Auth, and storage services. Do not redirect API, health, readiness or OAuth/session requests. Do not redirect the old public frontend until GitHub Pages production login and workspace authorization are verified; then implement a route-specific redirect without breaking the API gateway. Cloudflare Pages publishing is explicitly disabled in the manual deployment workflow. Resume only by owner-approved PR restoring the original job condition and all existing approval safeguards.

## GitHub Google authentication without a Pages release

GitHub Pages uses https://aureka-github-auth.feri-prasetio.workers.dev for only three managed session routes (exchange, active readback, logout). The dedicated Worker has a service binding to the existing Rust Worker and does not use Pages deployments. It rejects unrelated origins, routes, methods, cookies, query strings, and malformed bearer tokens. Authorization and rate limiting remain server-side. Deploy the gateway independently, verify live preflight and unauthorized denial, then validate real Google sign-in with an authorized account before considering the production login ready. No unrestricted clinical routes are exposed by this gateway.

## One approval, one release (after explicit resumption)
1. Build the root candidate from a successful main push or workflow_dispatch, with the reviewed production Neon Auth URL. No upload in that workflow. Reject synthetic URLs and GitHub Pages subpath artifacts.
2. Verify exact commit, artifact ID, run ID, SHA-256, root routes, CSP, Pages service binding and browser evidence; Google OAuth and server-side workspace authorization must pass release acceptance. Do not use preview or synthetic artifacts.
3. Configure the GitHub environment cloudflare-pages-production with owner-required reviewers, prevent self-review where available, restrict to main, and keep the scoped Pages Write token exclusively in this environment. Only after confirming these controls set environment variable AUREKA_PAGES_APPROVAL_GATE_CONFIGURED=1 and CLOUDFLARE_ACCOUNT_ID. If independent review is unavailable, keep this workflow disabled and use a separately owner-approved manual Direct Upload instead.
4. For each approved release read Cloudflare's latest deployment ID (NONE if project has never deployed). Dispatch the manual release workflow with the approved run_id, artifact_id, candidate_sha, pages_sha256, expected_latest and authorization DEPLOY-ONCE. Approve the environment job for those exact inputs. No broad or standing release authorization.
5. Workflow serializes releases, rejects reruns, stale latest IDs, nonterminal previous deployment and recent duplicate SHA (including canonical and latest). One Wrangler invocation only; if it errors or its response is uncertain, inspect Cloudflare deployment history; do not retry automatically. A new attempt requires fresh owner approval and reviewed candidate. 
6. Verify deployment IDs, both production URLs and matching main SHA, HTML/WASM MIME, CSP, health, login and authorization. Keep production online. Subsequent releases require a new explicit approval and updated expected_latest; no permanent first-deployment lock.

Do not change database, backend Worker or auth provider configuration as part of Pages publishing. Never commit credentials. Environment protection configuration is a release prerequisite, not implied by the workflow file.

## Wrangler Worker packaging check (no production deployment)

Run from the Worker crate, not the monorepo root. After installing the pinned Rust toolchain, WASM target and worker-build 0.8.4 as in Cloudflare edge foundation CI:

```sh
cd crates/aureka-worker
worker-build --release
npx --yes wrangler@4.173.1 deploy --dry-run --no-bundle
````

The CI check uses a temporary output directory. It does not publish code, change bindings or prove connectivity. Do not run bare `npx wrangler deploy` against production: the checked-in Wrangler file is a non-deployable candidate with missing approved Hyperdrive bindings and different auth flags from live production. Production remains on the existing protected exact-artifact release and owner-approved recovery workflows; do not replace them with an ungated CLI invocation. Reconcile configuration with live bindings and all release evidence before authorizing a future Wrangler production path.
