-- Candidate runtime access policy for the single canonical identity link table.
-- Requires db/neon/managed_auth_identity_links_candidate.sql and the reviewed
-- native runtime role. Do not apply to production before full release evidence.
BEGIN;
GRANT SELECT ON aureka_auth.external_identity_links TO aureka_native_auth_runtime;
CREATE POLICY external_identity_links_runtime_read
    ON aureka_auth.external_identity_links FOR SELECT TO aureka_native_auth_runtime
    USING (disabled_at IS NULL);
COMMIT;
