# Workbook import transactional conversion

Source: read-only Supabase catalog, 2026-12-10. No clinical data or credentials retrieved. This batch extends the native repository described in RUST_QUALITY_TRANSACTIONAL_RPC.md.

Implemented candidates:
- stage_quality_import_batch_rows: owner and current room authorization, 1–250 rows per call, source-key/row-shape checks, PostgreSQL JSONB MD5 checksum, exact replay equality, expected total cap and event.
- validate_quality_import_batch: verifies expected count, grain/scope, unique indicator codes, response codes, incoming or existing master profiles, append duplicate/upsert status checks, master fingerprint and validation event.
- commit_quality_import_batch: owner/scope, stale master rejection, replay receipt, source-key lookup, ID resolution, optional existing attribution preservation, transactional canonical record write and source-key registration, batch outcome/event.
- replace_indicator_profile_set scoped helper: ADMIN-only via batch path, incoming profile validation, previous source ID/code resolution, retirement, new version insert, historical response relinking, collision-protected JSON key remapping.
- Shared caller-owned logbook transaction; no per-row commits. Year-level advisory lock shared with single-profile publish and workbook validation/commit, plus room/year batch lock.

All three workbook modes are implemented as candidates: data_only, profiles_only, profiles_and_data. Append and upsert share the atomic commit path. Profile replacement is scoped to the batch's single room; the source standalone all-room replacement RPC is not exposed.

Intentional stricter choices: require numeric target_value as decimal text, reject ambiguous historical mappings, reject malformed JSON and excessive response lists, require active actor and matching unit, keep existing prohibition on editing validated/archived records through save. Missing source trigger behavior (patient index, full audits and reconciliation) and exact error-code/JSON/locale parity remain unresolved. The source replacement can rekey archived audit JSON; candidate preserves that behavior but requires review before activation. Profile master and source row locking should be verified against all future writers. No native build or test execution performed. No routes, grants, production access, data copy, deployment, or release promotion. Automatic PR CI may run.
