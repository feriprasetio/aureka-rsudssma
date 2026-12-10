-- Catalog-derived FK candidate for nara_legacy_reconciliation; apply after every table candidate and prerequisite unique index.
-- Source auth.users(id) mapped to aureka_auth.auth_users(id). No identity/data migration implied.
-- Not applied or tested; confirm target key types and constraints before runtime activation.
BEGIN;
ALTER TABLE "nara_legacy_reconciliation"."nara_attachments" ADD CONSTRAINT "nara_attachments_session_id_fkey" FOREIGN KEY (session_id) REFERENCES "nara_legacy_reconciliation"."nara_sessions"(id) ON DELETE CASCADE;
ALTER TABLE "nara_legacy_reconciliation"."nara_messages" ADD CONSTRAINT "nara_messages_session_id_fkey" FOREIGN KEY (session_id) REFERENCES "nara_legacy_reconciliation"."nara_sessions"(id) ON DELETE CASCADE;
ALTER TABLE "nara_legacy_reconciliation"."nara_sessions" ADD CONSTRAINT "nara_sessions_user_id_fkey" FOREIGN KEY (user_id) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE CASCADE;
COMMIT;

-- Deferred dependencies:

