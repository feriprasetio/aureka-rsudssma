# Rust catalog business-rule conversion batch

Source: read-only live Supabase function catalog, 2026-12-10. The pinned repository baseline is unchanged. No source rows were accessed.

## Implemented candidates

- `crates/engine/src/catalog_rules.rs`: calculate_risk_score, risk_level, action_evaluation_contract, minutes_decisions_valid, normalize_username, realcost_canonical_candidate_state, indicator_review_snapshot, spo_content_snapshot, nara_normalize_diagnosis, quality_reconciliation_normalize_label, clinical_pathway_procedure_match, patient_directory_episode_fields, project_episode_diagnosis, normalize_no_rm, publication_safe_partition (15 functions).
- `crates/engine/src/catalog_workflow.rs`: guard_oppe_assessment_transition, guard_oppe_fppe_evaluation_transition, guard_staff_identity_keys, guard_staff_directory_status (4 functions).
- Both modules exported from the Rust engine.

## Outstanding

These are pure candidates, not production RPC endpoints or trigger replacements. No manual compilation or tests executed. PostgreSQL text/JSON numeric and locale equivalence remain pending; publication intentionally fails closed for non-integer counts, initial OPPE/FPPE insert rejects unexpected validation fields. SQL three-valued logic and malformed-input handling may differ. Clinical projections contain private data and must only be called on authorized rows. OPPE/FPPE guards must be integrated with authenticated actor resolution, row locks, current roster, atomic persistence and audit trails before replacing source triggers. No new grants, routes or release activation. Remaining source routines, views, policies, Edge Functions, storage and runtime migration are incomplete.
