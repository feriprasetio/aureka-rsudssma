# Governance and risk workflow conversion candidates

2026-12-10. Source definitions and target schema candidates inspected; no actual application data read, written or transferred.

## Risk
- `crates/engine/src/risk_workflow.rs`: risk score/residual validation, FMEA RPN, high-risk source and downgrade guards, role/unit predicates, mitigation state machine.
- `apps/api/src/quality_repository/risk_workflow.rs`: transactional rating updates, relationship insertion with ordered source/target locks, mitigation approval/return/start/evaluation/closure, workflow event persistence and linked residual locks.
- Role and primary room are resolved by the existing actor-role repository helper, which additionally denies disabled credentials and incomplete password rotation.

## Governance
- `apps/api/src/quality_repository/governance_rpc.rs`: identity and audit helpers, permission matrix/edit, settings read/edit, audit read and sensitive access event, action-source link/unlink/read, effectiveness evaluation with source validation and independent domain permissions.
- The source catalog's 13 domains have specific-ID metadata lookups. Full catalog enumeration remains unimplemented and is not counted as a routine mapping. Governance closure blocks unavailable/inactive linked sources, and directors cannot close linked actions without PMKP/admin review.
- `db/neon/governance_audit_immutable_candidate.sql`: database-native append-only audit guard including TRUNCATE; intentionally retained as a SQL trigger because Rust alone cannot enforce other database writers.

## Limitations
These are unregistered internal candidates, not complete deployed APIs. Risk/FMEA insert and unrelated update paths must share the rating/relationship invariants; mitigation link writers must lock their parent plan. Reactive FMEA candidate rating updates require additional investigation permission; source parity and exact role handling remain unverified. Risk relationship changes require edit access to both ends. Settings audit values, sensitive-access metadata and audit read exposure require classification review before grants; audit metadata is intended for trusted server operations only. Other governance workflows (program, proposal, recommendation, priority, full source catalog) remain. RLS, actual auth/session binding, Worker runtime adapters, lock ordering and all SQL/compile/differential behavior remain unverified. No manual test/build, production grants, deployment or merge. Automatic CI may run independently.

Ledger: 22 new candidate mappings, of which 10 are risk routines and 12 governance routines (one native SQL trigger); 88/359 explicit routine links, 271 unreconciled. This is a mapping count, not a global migration completion percentage.
