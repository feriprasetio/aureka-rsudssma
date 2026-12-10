-- Catalog-derived FK candidate for public; apply after every table candidate and prerequisite unique index.
-- Source auth.users(id) mapped to aureka_auth.auth_users(id). No identity/data migration implied.
-- Not applied or tested; confirm target key types and constraints before runtime activation.
BEGIN;
ALTER TABLE "public"."nara_attachments" ADD CONSTRAINT "nara_attachments_user_id_session_id_fkey" FOREIGN KEY (user_id, session_id) REFERENCES "public"."nara_sessions"(user_id, id) ON DELETE CASCADE;
ALTER TABLE "public"."nara_messages" ADD CONSTRAINT "nara_messages_user_id_session_id_fkey" FOREIGN KEY (user_id, session_id) REFERENCES "public"."nara_sessions"(user_id, id) ON DELETE CASCADE;
ALTER TABLE "public"."nara_response_cache" ADD CONSTRAINT "nara_response_cache_user_id_fkey" FOREIGN KEY (user_id) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE CASCADE;
ALTER TABLE "public"."nara_sessions" ADD CONSTRAINT "nara_sessions_user_id_fkey" FOREIGN KEY (user_id) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE CASCADE;
COMMIT;

-- Deferred dependencies:

