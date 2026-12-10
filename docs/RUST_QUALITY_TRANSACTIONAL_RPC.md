# Native Quality transactional RPC candidates

Source: read-only live Supabase catalog on 2026-12-10; no source clinical rows were accessed. Source repository baseline unchanged.

The Rust API module `apps/api/src/quality_repository.rs` implements six native PostgreSQL transaction candidates using SQLx and parameterized statements:
- save_quality_logbook: validates role, room, owner, grain, status, outpatient waiting time, active indicator and locked staff roster; replaces responses and staff attribution with parent record and metadata audit in one transaction.
- archive_quality_logbook: scoped soft archive and metadata audit.
- validator_review_quality_record (source public RPC): scoped validation or reopening, validator self-review denial, audit event.
- publish_indicator_profile_version: ADMIN only, locks previous version, retires and publishes next version, metadata audit.
- create_quality_import_batch: source metadata, mode, row-count and ADMIN-only profile synchronization checks; creates staging batch and event atomically.
- cancel_quality_import_batch: locks owner's staging/validated batch, sets cancelled and records event.

## Integration boundaries
Actor UUID is a trusted server argument, not an HTTP request field. The module re-reads and locks active identity, role and applicable room assignment; it is NOT a session authentication mechanism. No route registration or production grants were added. Candidate forced RLS remains deny-by-default; appropriate least-privilege policies, database roles and verified-session binding are required. Do not use an owner/BYPASSRLS runtime pool.

Intentional stricter behavior: require explicit reopening of validated logbook records, prevent profile identity room/year/code changes while publishing a new version, require decimal target_value as text for precision, bound response/attribution lists and require JSON object payload sections. Source trigger behavior (including patient-index linking, source audit history and reconciliation), full role aliases, import payload append/validation/commit, and historical policy parity remain incomplete. The metadata audit is not a replacement for complete source audit semantics. SQLx build, transaction/locking behavior, schema compatibility and RLS integration have not been tested or manually executed in this batch. No migration of actual records, production deployment, or release gate promotion.
