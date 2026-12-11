# AUREKA free-first Functions — candidate, not released
PMKP uses Neon Free, one authenticated schedule route at 00:05 Asia/Pontianak, previous closed month coverage and current risk inventory. No LLM in reporting. Counts are not indicator attainment or compliance. The daily trigger stays disabled until restricted-role runtime and genuine trigger delivery pass.

NARA uses the banded snapshot view and deterministic Indonesian narrative over three fixed topics; it supports JSON and a deterministic SSE event. No Neon AI Gateway requests, prepaid credits, unrestricted chat or external operational data. The existing Rust NARA route has a local guidance fallback and optional Workers AI for four exact public educational prompts only. No user question, identifiers, operational context or documents passed to Workers AI. The legacy provider path requires a separate explicit billing opt-in, disabled by default. The free AI path requires two opt-in flags plus a global atomic cap of 10 calls per UTC day. Neither AI mode is enabled. A free Workers plan and model access must be confirmed independently; no upgrade, card, credits or automatic billing allowed. If model fails, use local guidance. Local Ollama is optional and not configured; do not expose a hospital workstation publicly.

## Gates
- Run CI, verify dependency lock/build, use current production branch. Existing Managed Auth declaration remains; use targeted Functions deployment to avoid replaying failed Auth provisioning.
- Production automation schema was created earlier. Inspect permissions and role attributes; do not re-run initial migration. Apply new additive quota grant only after review.
- Configure separate TLS verify-full credentials for runtime roles and server-only origin secret. Never use database owner credentials. Confirm RLS and negative tests under actual role. Keep credentials outside repository.
- Deploy PMKP, verify genuine scheduled delivery and stored snapshot; then enable daily trigger. Deploy deterministic NARA, verify authorized response and spoofed/unauthorized rejection. Wire existing authorized Worker/dashboard, verify actual authentication. Keep flags disabled if prerequisites fail.
- Workers AI: verify billing plan in Console, model availability, quota and authorization. No paid fallback. Do not enable until approved; all inference is optional.
- No real patient data in tests or CI; no publication of internal aggregates.

## Deployment record
Both Function source bundles were deployed to Neon production via the Functions API after successful CI run 48755454594. The schedule was created disabled. Credential configuration was blocked; runtime roles remain NOLOGIN and NARA remains disabled. Do not mistake completed deployment for successful database execution. Live unauthenticated smoke tests are in the Neon Functions CI. No AI Gateway inference, payment, paid plan activation, or Cloudflare production redeployment performed.

## Follow-up verification, 2026-12-11
Production unauthorized/spoofed requests rejected (CI 48756233354). The revised reporting query returns identical JSON on the production data for November 2026, with single scans of monthly validation and risk register instead of two each. A one-off warm-cache owner read-only EXPLAIN measured 0.366 ms original and 0.252 ms combined execution, 54 versus 52 shared buffer hits; not a runtime-role or load-test guarantee. Duplicate scheduled deliveries now avoid recomputing existing snapshots.
Managed Better Auth is now provisioned in database aureka_identity; app ADMIN mapping and verified sign-in remain separate gates. Do not grant administrative application access on an unverified email. The PMKP/NARA runtime roles remain NOLOGIN and the schedule remains disabled because secure credential setup must be completed in an approved environment. No secrets should be printed or committed.

The shared Rust offline guidance module is also available directly in the NARA browser workspace, independent of database, auth provider or external AI; no free-text prompts or real clinical data enter this local guidance component. Existing synthetic conversation and artifact previews remain explicitly labelled.
