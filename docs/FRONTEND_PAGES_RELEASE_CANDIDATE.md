# Frontend Pages release candidate — synthetic preview only

Target requested: aureka-rsudssma.pages.dev. Base is integrated SPM/CP candidate PR #84 (5dee0320) atop PR #76 (59ab59d3, 35 successful workflow runs at that exact SHA). Integrates the later frontend revisions #61 (animation), #71 (category), and #83 (staging transport), retaining earlier integrated fixes. Mock staging data now matches the backend's actual session and per-row scope contract. Non-loopback builds do not mount the staging login. Adds targeted regression checks and a read-only CI workflow. Its formatting step emits a patch and requires clean committed formatting before distributing a validated artifact; it does not write to GitHub or deploy. Any new commit needs its own checks.

## Pages handoff
- Framework: None; root: repository root; build: bash scripts/build-pages-preview.sh; output: apps/web/dist.
- Static asset integrity checks include _headers, original NARA GLB, WASM and Pages size bound.
- Keep noindex, authentication boundary and no-deploy guard. A Pages preview is not access control. Protect preview with authorized Cloudflare Access before any private use.
- No production login, session refresh/revocation, R2 or Neon production business endpoints are enabled. All fixtures must remain clearly marked. Do not deploy as a replacement for the production hospital system until source parity, authorization, clinical validation and privacy acceptance are complete.
- No account configuration, live deploy, main merge, or release approval in this change. No local compiler was available; new GitHub CI must establish the result.
