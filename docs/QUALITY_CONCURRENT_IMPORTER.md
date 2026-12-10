# Concurrent offline snapshot importer verification

The candidate importer serializes cooperating writers with a canonical room lock. This synthetic test exercises actual concurrent PostgreSQL connections under a restricted importer session. It observes the blocking relationship using pg_blocking_pids before releasing the first transaction, tests replay, conflicting generations, rollback followed by a waiting writer, and progress in another unit. It verifies the final aggregate and journal state. The PostgreSQL 18 service is ephemeral; no production role or connection is used.

The test is scoped to default READ COMMITTED transactions and cooperating writers. It is not a guarantee of correctness at other isolation levels, under privileged direct writes, or with connection pool/Hyperdrive behavior. Trusted capture provenance, source reconciliation, runtime acceptance, and restore rehearsal remain open. No release gate is promoted.
