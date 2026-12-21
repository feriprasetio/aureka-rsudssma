# Production data transfer: current verified state (2026-12-11)

Neon production has 145 application tables with forced RLS, 305 foreign keys, six dedicated NOLOGIN runtime roles. The reference seed contains 38 rooms, eight application roles, 21 permission definitions, 147 of 152 permission rows, and 187 of 193 indicator profiles. The 187 profiles were copied without actor attribution and source/target SHA-256 verified: 7d0b0a99343b1ead539cc5cd6402dd3f9968cac1d1dfa6e0ac5121a627632601. Six attributed profiles and five permission rows are deferred until account identity migration. No password hashes or clinical rows were read by the assistant or committed. Source metadata showed five auth users, five profiles, 31,044 quality records, no anonymous/deleted/banned/unconfirmed accounts and five compatible bcrypt hashes. Counts are a point-in-time observation, not a data freeze.

PR #90 merged after 33 successful head CI checks. Four native business routes now set a transaction-local SHA256 session digest, and 14 database policies were installed by db/neon/native_session_rls_foundation.sql. Negative test with the NARA role and absent/invalid session digest returned no sessions, profiles, rooms or messages. The temporary SET ROLE membership grant was removed; original membership restored. NARA has no password hash, clinical SELECT, or message DELETE grants. No positive login, cross-user, or clinical policy test has been completed. All six runtime roles remain NOLOGIN. Authentication writer policies, domain RLS, Hyperdrive credentials and API integration are still release blockers.

## Direct private transfer
The Rust binary apps/api/src/bin/neon_data_transfer.rs is an offline candidate, not an HTTP route. Run only after current CI passes, independent review, approved encrypted backup and source write freeze, on an institution-authorized machine with direct TLS PostgreSQL connectivity. Do not enter connection strings in chat, commit them, write them to logs, put them in the frontend or use an untrusted shared runner.

Set the following through your local approved secret mechanism:
- AUREKA_SOURCE_DATABASE_URL: authorized read-only direct Supabase PostgreSQL connection, including access to required legacy auth and app tables.
- AUREKA_TARGET_DATABASE_URL: restricted-to-maintenance Neon owner connection, never the Worker connection.
- AUREKA_SOURCE_HOST and AUREKA_TARGET_HOST: approved database hostnames, exact matches to connection options.
- AUREKA_SOURCE_WRITE_FREEZE_CONFIRMED=1 only after source writes have actually been frozen and backup verified.

Preflight (no persistent writes):

    cargo run --release -p aureka-api --bin neon_data_transfer -- --verify-only

After reviewing preflight and independently confirming backup, source freeze, target identity, runtime NOLOGIN, and all release prerequisites:

    cargo run --release -p aureka-api --bin neon_data_transfer -- --execute-production

The candidate uses a read-only repeatable-read source snapshot, TLS verify-full, catalog comparison, foreign-key dependency order, 50-row bounded pages, a single serializable target transaction and two-way row equality including generated columns. Existing identical reference rows are retained; mismatches abort. Auth hashes pass directly between databases; no old session tokens are copied. Authentication states not supported by the native implementation fail closed. No clinical payload is printed. Sequence restart and source/target equality need integration testing. The procedure has not been executed; do not describe it as completed data migration. If the target commit connection fails, inspect the transaction outcome before retrying.

No source database mutation, production release, actual account migration, clinical data migration, or application activation was performed in this batch. Current gate remains release_allowed=false until verified data, runtime role policies, credentials/bindings, actual login and API parity are ready.

## Clinical records without an API token

Use the clinical modes for a patient transfer. The historical full-copy modes above include authentication data. Do not run those modes for a clinical-only request. The clinical modes use the same two approved direct PostgreSQL connections and host checks with TLS certificate and host verification. They do not require an API token. The databases still authenticate both connections.

Run the disposable rehearsal with `bash audit/quality-parity/clinical-transfer.sh`. It creates two local databases with short-lived test certificates and synthetic rows. Never point CI at a production database.

### Scope and approval

1. On the authorized machine, verify a recoverable encrypted backup and stop source writes for the approved maintenance window. Check that the target maintenance guard passes. A running login, worksheet or draft service can prevent the transfer. Avoid revoking live access outside the window.
2. Review all application tables, including historical records, imported source rows, diagnoses, audit trails and any free text or attachments that may hold patient data. Reconcile staff identities and attribution in advance. Ensure target foreign keys reference the approved identities. The tool does not infer identity equivalence from a name or email address.
3. Set `AUREKA_CLINICAL_PLAN` to a private JSON file outside the repository. Each of the 140 application tables must occur once with its reviewed source count under the freeze. Use an array of objects with fields `schema`, `table`, `action` and `rows`. Each count is a nonnegative integer. Keep the reviewed file unchanged between checks.
4. Use `copy` for approved clinical records and their required dependencies. Use `reference` to verify that a reference table already matches without inserting into it. Use `empty` for tables empty on both sides. Use `nonclinical` only for individually reviewed exclusions with no patient content. This last action checks the source count and leaves the destination untouched. The tool rejects omissions, duplicates and clinical exclusions in the core quality and patient safety tables. It cannot infer patient content from an arbitrary table name. Never mark unresolved content as nonclinical to get a passing run.
5. The clinical modes exclude auth.users, legacy login rows and permission changes. If a protected table contains patient information, stop for an approved field-level mapping. Review storage separately. A PostgreSQL copy cannot move Supabase Storage object bytes. Verify private destination access and content digests for each required object.
6. Run the checks with the direct connection settings listed above. The planning check verifies the maintenance guard, catalog, table coverage, visibility, row counts and dependency graph. Content equality runs in the write transaction. Set the freeze confirmation only after verifying the real freeze and backup.

```sh
cargo run --locked --release -p aureka-api --bin neon_data_transfer -- --verify-clinical
# Only in the reviewed maintenance window after all prerequisites pass
cargo run --locked --release -p aureka-api --bin neon_data_transfer -- --execute-clinical
```

The copy uses one target transaction. Each page is checked against the original JSON before accepting database casts. Each included table must match in both directions with duplicate multiplicity. Count drift, identity conflicts, permission failures and constraint violations abort the transaction. Table progress is provisional until commit. If commit acknowledgement is lost, reconcile before retrying. A database receipt does not certify object storage, clinical UAT or Cloudflare release approval.
