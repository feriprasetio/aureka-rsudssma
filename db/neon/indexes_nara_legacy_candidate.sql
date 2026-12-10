-- Catalog-derived secondary indexes for nara_legacy_reconciliation, nara_legacy.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX idx_nara_messages_session ON nara_legacy_reconciliation.nara_messages USING btree (session_id, created_at);
CREATE INDEX idx_nara_sessions_user ON nara_legacy_reconciliation.nara_sessions USING btree (user_id, updated_at DESC);
COMMIT;

-- Deferred indexes:

