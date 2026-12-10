# Application catalog conversion candidates (not a release)

Source: read-only Supabase application catalog inspected on 2026-12-10. Source rows were not retrieved. This is separate from the pinned source repository baseline; source drift remains to be reconciled.

## Coverage

| Schema | Source application tables | Candidate coverage |
| --- | ---: | ---: |
| aureka_governance | 13 | 13 |
| aureka_patient_safety | 6 | 6 |
| aureka_private | 7 | 7 |
| aureka_quality | 57 | 57 |
| aureka_risk | 7 | 7 |
| aureka_system | 40 | 40 |
| public | 6 | 6 |
| nara_legacy_reconciliation | 4 | 4 |
| **Total** | **140** | **140** |

Four previously implemented identity/room tables are counted as candidate coverage, not effective source DDL equivalence. Six Quality tables were prepared in previous commits; 130 more table definitions were authored in this batch (1,548 columns), with 282 FK candidates and 349 secondary-index candidates plus a separate function-dependent index. The original 57 secondary indexes and 33 constraints from the Quality relations extension are not included in those batch counts. Auth, storage, realtime, cron, net, vault and provider-managed migration tables are excluded from the 140 application-table denominator; replacements require provider-specific implementation.

## Ordered candidate assembly

For an empty isolated development database only. Do not apply to production, do not grant runtime access and do not import source rows. Identity key type compatibility, defaults, indexes and dependency ordering have not been executed or validated. If pgvector is already installed in a different schema, reconcile extension placement first.

1. `db/migrations/0001_identity_foundation.sql`
2. `db/neon/quality_canonical_storage_candidate.sql`
3. `db/neon/quality_canonical_relations_candidate.sql`
4. `db/neon/quality_clinical_tables_candidate.sql`
5. `db/neon/quality_oppe_spm_tables_candidate.sql`
6. `db/neon/quality_realcost_tables_candidate.sql`
7. `db/neon/quality_imports_tables_candidate.sql`
8. `db/neon/quality_governance_tables_candidate.sql`
9. `db/neon/governance_tables_candidate.sql`
10. `db/neon/patient_safety_tables_candidate.sql`
11. `db/neon/risk_tables_candidate.sql`
12. `db/neon/private_tables_candidate.sql`
13. `db/neon/system_documents_tables_candidate.sql`
14. `db/neon/system_education_tables_candidate.sql`
15. `db/neon/system_meetings_tables_candidate.sql`
16. `db/neon/system_portal_support_tables_candidate.sql`
17. `db/neon/system_knowledge_tables_candidate.sql`
18. `db/neon/public_nara_tables_candidate.sql`
19. `db/neon/nara_legacy_tables_candidate.sql`
20. `db/neon/catalog_native_dependencies_candidate.sql`
21. `db/neon/indexes_governance_candidate.sql`
22. `db/neon/indexes_patient_safety_candidate.sql`
23. `db/neon/indexes_private_candidate.sql`
24. `db/neon/indexes_quality_a_candidate.sql`
25. `db/neon/indexes_quality_b_candidate.sql`
26. `db/neon/indexes_risk_candidate.sql`
27. `db/neon/indexes_system_a_candidate.sql`
28. `db/neon/indexes_system_b_candidate.sql`
29. `db/neon/indexes_public_candidate.sql`
30. `db/neon/indexes_nara_legacy_candidate.sql`
31. `db/neon/relations_aureka_governance_candidate.sql`
32. `db/neon/relations_aureka_patient_safety_candidate.sql`
33. `db/neon/relations_aureka_private_candidate.sql`
34. `db/neon/relations_aureka_quality_candidate.sql`
35. `db/neon/relations_aureka_risk_candidate.sql`
36. `db/neon/relations_aureka_system_candidate.sql`
37. `db/neon/relations_public_candidate.sql`
38. `db/neon/relations_nara_legacy_reconciliation_candidate.sql`

## Remaining conversion

- Source actor defaults using auth.uid() were deliberately not recreated: authenticated Rust request handlers must supply trusted actor UUIDs and enforce scope. Never accept caller-supplied actor IDs as authorization.
- The earlier source auth identity, account and membership candidate must be reconciled column by column; FK and index scripts are not verification of key compatibility.
- Candidate table grants are closed and RLS is forced. Source policies, trigger functions, SQL views, RPCs, Edge Functions, transactional write paths, storage and realtime replacements are not equivalent yet.
- Legacy NARA and private recovery tables are schema-only candidates, not authority to copy historical backup or patient data.
- The five computed columns (four Realcost and one knowledge search vector), one source sequence and the native date-expression index are restored in the candidate scripts. Source sequence current values are not copied.
- No manual build/test/CI rerun or deployment was performed for this batch. Automatic PR workflows may run. Keep release_allowed=false until approved authorization, migration, integration and clinical/privacy gates are met.
