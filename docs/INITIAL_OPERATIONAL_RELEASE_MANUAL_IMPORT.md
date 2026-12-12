# Initial operational release with manual Excel import

Owner direction: historical patient and indicator records will be imported manually later. No copying or deleting those records is part of the initial operational release. Preserve the source system and its backups; do not treat intentionally unimported records as migrated or use zeros as measured outcomes.

Before production approval:
- Validate reference catalog, unit and role mappings, and independently provision approved administrator/staff identities through a protected workflow; no default credentials.
- Exercise actual native login, session, logout and password change through the exact production Pages service binding and separately verify server-side authorization.
- Validate Excel import for approved schemas using synthetic files, including required columns, duplicates, unit/period scope, malformed files, dry-run and atomic persistence; no patient data in CI.
- Record an approved baseline of expected initial data, exact deferred tables/records, and evidence of actual target equality to that baseline. Historical data migration is not a pass; the reconciliation gate needs actual evidence for the explicitly approved initial scope.
- Retain every other release gate, exact artifact checks, independent security review and rollback. No production flags enabled by this change.

The native session client now uses relative same-origin API paths on the exact production host and existing trusted loopback only. No remote API origin override or hosted-preview credential transport. The actual service binding and operational auth must still be provisioned and tested. This is not a full working login or data import implementation.
