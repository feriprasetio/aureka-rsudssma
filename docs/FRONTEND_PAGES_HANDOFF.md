# Cloudflare Pages build handoff — not release authorization

Keep the existing Leptos/Rust WASM static frontend and separate Rust Worker/Neon backend. The current build is a development preview; do not enable automatic production or public preview deployments.

## Proposed Pages settings (not applied to the account)

| Field | Value |
| --- | --- |
| Repository | feriprasetio/aureka-rsudssma |
| Root directory | repository root |
| Build command | bash scripts/build-pages-preview.sh |
| Output directory | apps/web/dist |
| Framework preset | None |
| Production deployment | Disabled until parity, authorization, privacy, and release approval |
| Preview branch deployment | Disabled unless protected isolated preview is explicitly approved |

Build script reuses the repository's existing pinned Rust toolchain, locked Cargo dependencies and checksum-pinned Linux x86_64 Trunk 0.22.1 from rust-foundation.yml. Requires rustup, curl, tar and sha256sum in the build environment. It does not set secrets, provision a Pages project, call a deploy API, or alter Worker bindings. The existing _headers file is copied by Trunk. Keep noindex; noindex is not authentication. Use Cloudflare Access for any nonpublic preview and verify authorization independently.

Use the root public URL already in Trunk.toml; retain source hash navigation. Do not implement a blanket redirect to legacy GitHub Pages or a catch-all API proxy. Fragment links never reach the server; code verification and private routes must be handled by the authenticated application/API. Legacy domain cutover is a separate release action.

Documentation: https://developers.cloudflare.com/pages/configuration/build-configuration/ and https://developers.cloudflare.com/pages/configuration/headers/.

No new deployment workflow added. Build and integration tests are not performed in this migration batch; existing CI may run automatically on PR creation. QA must reconcile all parallel navigation changes, include the NARA models copy-dir from PR #61, inspect static artifacts and verify security gates before release.
