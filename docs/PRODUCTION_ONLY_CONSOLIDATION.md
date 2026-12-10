# Production-only consolidation decision — 2026-12-10

Owner requested moving existing staging work into main/production and removing the persistent staging environment. This changes the environment topology, not the clinical or security acceptance criteria.

- GitHub main is the sole intended code integration and production release branch. Code consolidation is not permission to activate incomplete services. No deploy job is introduced.
- Neon production previously had zero application tables. Applied the existing versioned identity foundation DDL (29 statements in one transaction); verified six empty tables, all with forced RLS, against the previous staging schema: 44 column definitions, 55 constraints, 19 indexes, six table ACL/RLS fingerprints matched. No synthetic probe schema or rows were transferred; source Supabase was not changed. No production user or patient data was migrated.
- Cloudflare Pages production branch is already main, direct-upload project without an active deployment. The existing Worker has an R2 binding, not the staging Hyperdrive. The production R2 bucket is left unchanged.
- Remove the committed persistent staging Wrangler configuration. The remaining default Wrangler config targets the intended production Worker name but contains a placeholder Hyperdrive, no routes, no public preview and no R2 binding; this is intentionally non-deployable. Do not repurpose test-role credentials.
- Persistent staging infrastructure retirement must be recorded only after successful API verification; no claim of removal before that. Historic evidence/test names remain for auditability. All test fixtures run only in ephemeral CI.
- Still blocked: effective schema, actual authorized production connection, data migration, 12 modules and 2 public routes end-to-end parity, RLS and auth, storage, NARA, UAT, backup/restore and release gates. The protected-runtime acceptance phase needs an owner-approved safe equivalent without persistent staging. Keep release_allowed false.

## Verified infrastructure retirement

- Deleted the unused Cloudflare Hyperdrive named `aureka-neon-staging` after checking current Worker and Pages bindings; subsequent listing returned zero Hyperdrive configurations. The production Worker and R2 bucket were not modified.
- Deleted Neon branch `aureka-staging` after verifying it was non-default, had no child branch, had zero business rows and only two synthetic probe rows, and the six identity tables on production matched the recorded fingerprints. Subsequent listing confirmed `production` as the only branch and default. The Neon connector exposes only the application database; the reserved maintenance database is not accessible through it.
- No synthetic data, credentials, actual clinical records, or staging connection was promoted to production. The production Hyperdrive is deliberately not configured; creation and activation require the remaining runtime authorization gates.
- The source application continues unaffected. Code consolidation to main remains subject to CI; release_allowed stays false.
