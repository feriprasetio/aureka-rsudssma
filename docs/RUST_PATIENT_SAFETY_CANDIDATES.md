# Native patient safety and reactive FMEA conversion candidates

2026-12-10. Source catalog routines, table definitions and policy metadata inspected; no application data or secrets retrieved or transferred.

Implemented candidates in apps/api/src/quality_repository/patient_safety.rs:
- Workflow and survey export role predicates, active actor/room enforcement, anonymous culture response submission with identifier rejection.
- Reactive FMEA save and status update, using the Rust RPN kernel, source incident row lock, duplicate detection, scoped risk reference and explicit domain permissions.
- Public incident report allowlist and length/date validation, active reporting link/room, serialized per-link/global rate limits, and opaque short reference.
- Scoped actionable incident summary and explicit incident-to-improvement trace with 90-day observation window, latest evaluation and linked counts.
- Direct-table incident and investigation write candidates with creator/draft or manager checks, same-transaction timestamp/audit helper; no arbitrary patient-index attachment.

db/neon/patient_safety_anonymity_candidate.sql adds database-native anonymous-only insert and append-only update/delete/truncate guards after historical import. It is not an authorization substitute. Existing legacy named responses must remain restricted. Anonymous submission rejects free-text answers; demographic field vocabularies, logging/telemetry minimization, privacy and small-cell suppression need review. Public reporting preserves the legacy token lookup; migrate to digest-only tokens and a dedicated least-privilege pool, edge throttling and redacted query/request logs before enabling it. No token values or payloads read from source. Candidate authorization intentionally stricter than baseline (active unit, domain permission, no FMEA from draft incident); incident patient-index binding and legacy direct-table read/list workflows are not complete. Direct incident/investigation saves are candidate replacements, not source RPCs. Other writers must share the audit/authorization invariants. RLS, compiled compatibility, runtime/session binding, exact SQL/JSON/date behavior and differential parity remain unverified.

Ledger: nine additional candidate source routine mappings, 109/359 linked, 250 unreconciled. This is mapping coverage, not overall migration completion. No manual tests, build, deployment, merge, runtime grants or production write; automatic CI may run separately.
