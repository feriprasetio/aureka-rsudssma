# AUREKA deployment policy: continuous preview, approved production

GitHub Pages: keep the existing automatic synthetic preview workflow on relevant changes to main. No clinical records, secrets or operational staff credentials in the preview bundle.

Cloudflare Pages: existing Direct Upload project https://aureka-rsudssma.pages.dev, production branch main. No Git integration, push-triggered or PR-triggered production deployments. Candidate builds and regression tests do not consume Pages deployments.

## One approval, one release
1. Build the root candidate from a successful main push or workflow_dispatch, with the reviewed production Neon Auth URL. No upload in that workflow. Reject synthetic URLs and GitHub Pages subpath artifacts.
2. Verify exact commit, artifact ID, run ID, SHA-256, root routes, CSP, Pages service binding and browser evidence; Google OAuth and server-side workspace authorization must pass release acceptance. Do not use preview or synthetic artifacts.
3. Configure the GitHub environment cloudflare-pages-production with owner-required reviewers, prevent self-review where available, restrict to main, and keep the scoped Pages Write token exclusively in this environment. Only after confirming these controls set environment variable AUREKA_PAGES_APPROVAL_GATE_CONFIGURED=1 and CLOUDFLARE_ACCOUNT_ID. If independent review is unavailable, keep this workflow disabled and use a separately owner-approved manual Direct Upload instead.
4. For each approved release read Cloudflare's latest deployment ID (NONE if project has never deployed). Dispatch the manual release workflow with the approved run_id, artifact_id, candidate_sha, pages_sha256, expected_latest and authorization DEPLOY-ONCE. Approve the environment job for those exact inputs. No broad or standing release authorization.
5. Workflow serializes releases, rejects reruns, stale latest IDs, nonterminal previous deployment and recent duplicate SHA (including canonical and latest). One Wrangler invocation only; if it errors or its response is uncertain, inspect Cloudflare deployment history; do not retry automatically. A new attempt requires fresh owner approval and reviewed candidate. 
6. Verify deployment ID and canonical production URL, HTML/WASM MIME, CSP, health, login and authorization. Keep production online. Subsequent releases require a new explicit approval and updated expected_latest; no permanent first-deployment lock.

Do not change database, backend Worker or auth provider configuration as part of Pages publishing. Never commit credentials. Environment protection configuration is a release prerequisite, not implied by the workflow file.
