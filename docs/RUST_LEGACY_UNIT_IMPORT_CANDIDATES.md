# Native legacy unit workbook adapters

2026-12-11. Source catalog definitions inspected; no patient or staff records accessed.

Five dedicated Rust candidate importers use the existing atomic logbook transaction: Ambulance (room 3, response-time recalculation with explicit day carry), IT (room 2, source option review and unique report number), Rehab Medik (room 12, six published profiles and selected response/option consistency), IBS (room 4, five exact source code/label responses and cross-year exclusion), Rekam Medis (room 13, paired Klaim/KLPCM source response/review checks).

All use active ADMIN/PMKP actor scope, shared profile-year locks, published master checks, complete batch validation before writes, existing subject-key detection, and transactional rollback. Concurrent unique conflicts fail closed rather than suppress unrelated constraints. Candidate also applies stricter JSON types, profile grain, and unique option matching than some source paths. Source-specific response envelopes, archived-row semantics, exact whitespace, cross-year dates, review flags, existing canonical logbook reconciliation rules, and return DTO differences need differential review. No new public routes, permissions, manual tests/build, production execution, merge, or deploy; automatic CI may run independently.

Ledger: +5; 187/359 candidate routine links, 172 unreconciled. Sixteen legacy unit import functions still require individual validators. Mapping coverage is not production readiness.
