-- R2 original lifecycle metadata; no object data, credentials, or runtime grants.
BEGIN;
CREATE TABLE public.nara_original_lifecycle (
    user_id uuid NOT NULL,
    session_id text NOT NULL,
    turn_id uuid NOT NULL,
    storage_path text NOT NULL UNIQUE,
    state text NOT NULL DEFAULT 'reserved' CHECK(state IN ('reserved','uploading','stored','deleting','deleted')),
    operation_id uuid,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,session_id,turn_id),
    FOREIGN KEY(user_id,session_id,turn_id) REFERENCES public.nara_attachments(user_id,session_id,turn_id) ON DELETE CASCADE,
    CHECK ((state IN ('uploading','deleting')) = (operation_id IS NOT NULL))
);
ALTER TABLE public.nara_original_lifecycle ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.nara_original_lifecycle FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.nara_original_lifecycle FROM PUBLIC;
CREATE FUNCTION public.nara_native_guard_session_delete() RETURNS trigger
LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM public.nara_attachments a
        LEFT JOIN public.nara_original_lifecycle l USING(user_id,session_id,turn_id)
        WHERE a.user_id=OLD.user_id AND a.session_id=OLD.id AND a.storage_path IS NOT NULL
        AND (l.state IS DISTINCT FROM 'deleted' OR l.storage_path IS DISTINCT FROM a.storage_path)) THEN
        RAISE EXCEPTION 'Original cleanup is not confirmed' USING ERRCODE='23514';
    END IF;
    RETURN OLD;
END;
$$;
REVOKE ALL ON FUNCTION public.nara_native_guard_session_delete() FROM PUBLIC;
CREATE TRIGGER nara_native_guard_session_delete BEFORE DELETE ON public.nara_sessions
FOR EACH ROW EXECUTE FUNCTION public.nara_native_guard_session_delete();
COMMIT;
-- Backfill lifecycle from independently verified R2 inventory before enabling
-- deletion. Unknown objects and incomplete operations fail closed. This SQL
-- guard cannot prove physical R2 deletion; only a trusted storage service may
-- acknowledge object operations, and its access must be scoped and audited.
