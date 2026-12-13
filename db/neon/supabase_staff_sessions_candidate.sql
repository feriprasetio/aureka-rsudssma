-- Reviewed migration only: extend the existing opaque session store to the
-- single approved Supabase project. No account, profile, role or link is created.
BEGIN;
ALTER TABLE aureka_auth.firebase_workspace_sessions
    DROP CONSTRAINT firebase_workspace_sessions_issuer_check,
    ADD CONSTRAINT firebase_workspace_sessions_issuer_check CHECK (
        issuer IN (
            'https://securetoken.google.com/aureka-rsudssma',
            'https://cgiznqvgrwpgmxqrmlga.supabase.co/auth/v1'
        )
    );
COMMIT;
