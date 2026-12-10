-- Catalog-derived secondary indexes for public, public.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX "User_role_active_idx" ON public."User" USING btree (role, active);
CREATE INDEX nara_messages_recent_idx ON public.nara_messages USING btree (user_id, session_id, id DESC);
CREATE INDEX nara_sessions_recent_idx ON public.nara_sessions USING btree (user_id, updated_at DESC);
COMMIT;

-- Deferred indexes:

