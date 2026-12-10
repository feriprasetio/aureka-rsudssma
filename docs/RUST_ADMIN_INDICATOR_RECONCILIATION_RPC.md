# Administrative, indicator review and warning reconciliation RPC conversion

2026-12-10. Catalog-only source inspection. No application data read or changed.

Added candidates: three admin/unit routines (is_admin, admin_list_rooms, admin_save_room), three profile self-service routines (set_my_username, sync_my_email, update_my_profile), two indicator-review RPCs plus two scoped evidence/authorization helpers, two warning-review RPCs and source-classification protection guard. Total 13 additional source routine mappings.

- Room name/code changes and linked risk-register rename are transactional; advisory lock serializes sort-order allocation among candidate writers.
- Self-service primary room may only be selected from existing active assignments or current active room, preventing new room privilege acquisition. Password rotation must be completed before these writes.
- Indicator review proposals and decisions check role, explicit permissions, domain scope, current published profile snapshot, validated training evidence, independent reviewer, and transactional governance audit. Snapshot JSONB stays in PostgreSQL canonical representation to avoid floating-point conversion.
- Source warnings require matching warning hash, restricted decision types, explicit rationale and ADMIN/PMKP authorization. ICU/HCU 2026 verified-existing-data branch retains exact source warning and provenance requirements; all matching rows are locked and verified prior to writes. No source metric values are synthesized. The non-admin guard intentionally rejects editing records with protected classifications, including removing them, rather than allowing source-trigger unchanged protected values.
- Candidates are internal Rust modules, not production HTTP routes. Remaining standalone bulk classification/deletion/apply, indicator review workspace, full governance audit helpers, RLS, trigger behavior for other writers and API/Worker integration are not complete. Exact error semantics, lock ordering/concurrency, profile snapshots and existing DB schema compatibility unverified. No manual tests, builds, merge, grants, deployment or live data migration performed.
- Ledger: 59/359 source routine entries explicitly linked to candidate implementations, 300 not reconciled in this ledger. This is inventory linkage, not overall backend completion; existing code may cover additional entries.
