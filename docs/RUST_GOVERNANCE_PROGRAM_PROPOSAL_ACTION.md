# Governance program, action and indicator proposal conversion candidates

2026-12-10. Source routine definitions, schema candidates and sequence metadata inspected; no application records or credentials retrieved.

## Implemented candidates
- Indicator proposal listing, submission/revision, independent review, publication into the indicator catalog, and transactional history/audit event writing.
- Annual program activity list/save; program workspace including recommendations, actions, latest evaluations and priority areas; priority and recommendation save.
- Action creation and authorized update with PDSA/PDCA requirements, explicit reopening of verified actions, and parent hierarchy guard.
- Native PostgreSQL proposal-event append-only trigger (including TRUNCATE) and recommendation code sequence.

These provide twelve additional source routine mappings (eleven Rust routines and one native PostgreSQL trigger), not twelve verified endpoints. Ledger: 100/359 explicit source routine mappings, 259 unreconciled; other existing code may cover some of those entries.

## Differences and remaining work
Actor and created_by/submitted_by are supplied explicitly instead of auth.uid defaults. User-provided indicator activation code is restricted to the source grammar and protected by a shared year lock; the candidate additionally requires an active room. PIC submission is restricted to the assigned primary room. Scoped priority-area reads are intentionally stricter than the source's unrestricted priority list. Verified action reopening requires ADMIN/PMKP and a separate request; assignments cannot alter protected fields. Scope checks may deny legacy cases where source only checked responsible level. Program save inputs and dates are stricter. Recommendation sequence starts at 1 in an empty candidate database; the actual source high-water mark must be restored during authorized data migration before new codes are allocated. No source sequence state or patient records were read.

Pending: review action hierarchy lock ordering and concurrent deletion semantics of upsert paths, exact null/JSON/decimal handling, audit payload allowlisting, catalog activation with empty options per source contract, auth/session binding, RLS, API/Worker integration, differential behavior and compilation. Full source-catalog enumeration, governance aggregate reads, and additional domains remain. These changes are not registered production routes. No manual build/test, production grants, data transfer, merge or deployment. Automatic CI may run independently.
