# Neon production structural migration — 2026-12-11

Source: exact catalog rehearsal candidate a751dbd1cd94629a8b4c877fbc9bbc90feb43084, GitHub Actions run 48707804651 (success). Production-only Neon branch, no persistent staging. Identity foundation and native-auth schema were previously applied; the remaining candidate assembly was applied in additive, independently committed transactions with short lock and statement timeouts.

One equivalent fresh-schema adjustment: the original quality_record_responses record_id FK was created with the final named ON DELETE CASCADE definition instead of creating a temporary non-cascade FK and dropping/replacing it. No pre-existing table, constraint, clinical row, credential or production identity was removed. The final constraint was checked in the same transaction.

Post-migration read-only catalog verification:
- aureka_auth: 5 tables
- aureka_governance: 13
- aureka_patient_safety: 6
- aureka_private: 7
- aureka_quality: 57
- aureka_risk: 7
- aureka_system: 40
- nara_legacy_reconciliation: 4
- public: 6
- Total 145 tables, 145 forced RLS, 305 foreign keys, 635 indexes, zero application RLS policies.
- pgcrypto 1.4, pg_trgm 1.6 and vector 0.8.7 in extensions. The CI vector image had 1.0.0; structural DDL succeeded on actual Neon 0.8.7, but runtime/vector parity still needs testing.

This is a structural catalog migration, not a production release or verified functional parity. No application data imported, no new runtime grants, no feature activation, no Hyperdrive credential provisioning, no external AI processing, and no deployment. Additional domain-specific SQL, scoped authorization policies, actual application runtime and approved source-data reconciliation remain release blockers. All release gates must remain closed.
