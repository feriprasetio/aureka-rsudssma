# Native Neon + Cloudflare Worker activation (candidate)
 
## Scope and safety
All 359 SQL source routines and 11 source Edge Function names have candidate mappings. This is not verified production parity. Three legacy endpoints are deliberately retired (410). All active candidate Worker routes remain disabled. No deployment, live migration, production database changes, tests or build invoked in this batch. No API key or actual hospital data accessed or transmitted. Do not deploy before the release gates.
 
## 1. Neon
- Use an isolated migration branch first. Apply reviewed canonical tables, constraints, relational helpers, native access-session and append-only audit candidates, RLS policies, and data conversion in dependency order. Candidate SQL files are not a single executable migration set.
- Preserve all audit evidence; compare source/target counts, keys, fingerprints, and consent/retention requirements. Do not copy production patient data to an unapproved test environment.
- Provision dedicated least-privilege roles with no ownership, BYPASSRLS or superuser powers: aureka_native_auth_runtime, aureka_native_quality_runtime, aureka_nara_runtime, aureka_calculator_runtime, aureka_public_feed_runtime, aureka_document_ingest_runtime. Implement and validate per-role forced RLS, session resolution and column grants. Never reuse a Neon administrator connection string in a Worker.
- Authentication requires password compatibility, opaque session lifecycle and frontend token contract. Legacy email recovery/resend, confirmation and refresh are not yet fully ported.
 
## 2. Cloudflare bindings (backend Worker, not frontend Pages)
In Workers & Pages, select the backend Worker aureka-rsudssma after creating/validating it. Use Hyperdrive connections for the corresponding Neon restricted roles. Disable query caching on identity, audit, calculator and other volatile/sensitive queries. Configure actual IDs in crates/aureka-worker/wrangler.toml or environment-specific configuration. The existing HYPERDRIVE ID is a placeholder; do not deploy it. 
Bindings required by the candidate:
- HYPERDRIVE — dedicated synthetic readiness probe.
- AUTH_HYPERDRIVE — native auth runtime.
- NARA_HYPERDRIVE — NARA runtime.
- CALCULATOR_HYPERDRIVE — authorized INM/SPM runtime.
- PUBLIC_FEED_HYPERDRIVE — narrowly projected public feed runtime.
- DOCUMENT_HYPERDRIVE — approved document ingestion runtime.
- Future private R2 object service binding only after lifecycle/ownership/retention verification. Source documents remain under zero-file policy; do not re-enable retired binary upload routes.
 
## 3. Manual NARA secrets
Official reference: https://developers.cloudflare.com/workers/configuration/secrets/
In Cloudflare Dashboard > Workers & Pages > select backend Worker > Settings > Variables and Secrets > Add > Secret. Enter the name and actual key, save. Do not use Text variable, frontend environment variables or GitHub commit for key values. Configure at least one approved provider:
 
| Secret | Provider |
| --- | --- |
| GROQ_API_KEY | Groq |
| NVIDIA_API_KEY | NVIDIA |
| GEMINI_API_KEY | Google Gemini (also required for approved document embeddings) |
| DEEPSEEK_API_KEY | DeepSeek (optional, disabled by default) |
| LLM7_API_KEY | LLM7 (optional, disabled by default) |
 
Optional secret value may contain up to three raw keys separated by commas; never paste curl commands. Do not share any secret with the assistant. Keep separate keys for staging and production. API availability, model identifiers, billing limits and institutional privacy approval must be checked independently.
 
Optional Text variables: AI_PROVIDER_ORDER=groq,nvidia,gemini,deepseek,llm7; GROQ_MODEL; NVIDIA_MODEL; GEMINI_MODEL; DEEPSEEK_MODEL; LLM7_MODEL. The last two providers also require AI_ENABLE_DEEPSEEK=1 or AI_ENABLE_LLM7=1 only if explicitly approved. Model overrides are not secrets. Current defaults are source-derived candidates, not verified availability. 
CLI from crates/aureka-worker, only when the approved Worker is ready:
 
    npx wrangler versions secret put GEMINI_API_KEY
    npx wrangler versions secret put GROQ_API_KEY
 
Enter only the key when prompted. Repeat for enabled providers. Use version-managed release when avoiding accidental deployment; wrangler secret put immediately deploys a new version. Dashboard secret changes can also create/deploy versions, so keep all release gates disabled until review.
 
## 4. Release gates
Default values remain zero. Do not set them to one merely because keys are present. After isolated build, differential tests, role/RLS tests, data and scope verification, frontend compatibility and sign-off:
- AUREKA_NATIVE_AUTH_ENABLED=1
- AUREKA_CALCULATORS_ENABLED=1
- AUREKA_NARA_ENABLED=1 and NARA_ALLOW_EXTERNAL_AI=1 for approved general nonidentifying requests.
- NARA_ALLOW_APPROVED_AGGREGATES=1 only for reviewed single-unit validated logbook monthly count context; small-cell suppression and access checks must pass.
- AUREKA_DOCUMENT_INGEST_ENABLED=1 only after per-document independently reviewed content-bound approval and Gemini secret.
 
NARA and Tanya share the Rust provider route. User request must include privacy_confirmed=true, validated session and turn identifiers. New candidate rejects clinical workspace, attachment payloads and arbitrary tasks; history, all operational domains and legacy tasks are not equivalent yet. Frontend must handle this explicitly. NARA should never send patient identifiers or confidential content to external providers.
 
## 5. Final readiness
Finish role and policy migration, native session renewal/recovery, remaining 73 hybrid/native SQL conversions or documented database-native equivalents, all non-edge business endpoint adapters, full NARA skill and task parity, private R2 object lifecycle and source data cutover. Verify source-equivalent calculations, profile definitions, rounding/time parsing, limits, Worker memory/timeout behavior, stale authorization, public disclosure and caching. No manual build/test execution performed for this candidate. Release requires independent evidence of successful CI and staging integration. Roll back by keeping the original approved data source and backend active until staged cutover passes. Never label route mapping as 100% deployed migration.
