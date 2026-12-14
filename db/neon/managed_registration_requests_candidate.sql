-- Candidate: only active room names and verified pending signup requests.
-- Rehearse before deployment. No identity link, role, profile or session is created.
BEGIN;
CREATE TABLE aureka_auth.managed_registration_requests (
    issuer text NOT NULL CHECK (octet_length(issuer) BETWEEN 9 AND 512),
    subject text NOT NULL CHECK (subject ~ '^[A-Za-z0-9_-]{1,128}$'),
    requested_username text NOT NULL CHECK (requested_username ~ '^[a-z0-9][a-z0-9._-]{2,29}$'),
    requested_room_id bigint NOT NULL REFERENCES public.master_rooms(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    PRIMARY KEY (issuer,subject)
);
ALTER TABLE aureka_auth.managed_registration_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.managed_registration_requests FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.managed_registration_requests FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO aureka_managed_auth_runtime;
GRANT SELECT (id,name,sort_order,is_active) ON public.master_rooms TO aureka_managed_auth_runtime;
CREATE POLICY managed_signup_active_rooms ON public.master_rooms FOR SELECT TO aureka_managed_auth_runtime USING (is_active IS TRUE);
GRANT INSERT (issuer,subject,requested_username,requested_room_id) ON aureka_auth.managed_registration_requests TO aureka_managed_auth_runtime;
CREATE POLICY managed_signup_insert ON aureka_auth.managed_registration_requests FOR INSERT TO aureka_managed_auth_runtime
WITH CHECK (
    issuer=current_setting('app.managed_issuer',true)
    AND subject=current_setting('app.managed_subject',true)
    AND EXISTS(SELECT 1 FROM public.master_rooms r WHERE r.id=requested_room_id AND r.is_active IS TRUE)
);
COMMIT;
