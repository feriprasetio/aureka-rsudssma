-- Apply only through the reviewed release migration path, after the managed
-- profile resolver. This adds no users, roles, identity links, or grants on
-- credentials or clinical records.
BEGIN;
CREATE TABLE aureka_auth.firebase_workspace_sessions (
    digest text PRIMARY KEY CHECK (digest ~ '^[0-9a-f]{64}$'),
    issuer text NOT NULL CHECK (issuer = 'https://securetoken.google.com/aureka-rsudssma'),
    subject text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    FOREIGN KEY (issuer, subject)
        REFERENCES aureka_auth.external_identity_links(issuer, subject) ON DELETE RESTRICT,
    CHECK (expires_at > created_at AND expires_at <= created_at + interval '10 minutes'),
    CHECK (revoked_at IS NULL OR revoked_at >= created_at)
);
CREATE INDEX firebase_workspace_sessions_expiry_idx
    ON aureka_auth.firebase_workspace_sessions(expires_at);
ALTER TABLE aureka_auth.firebase_workspace_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.firebase_workspace_sessions FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.firebase_workspace_sessions FROM PUBLIC;
GRANT SELECT (digest, issuer, subject, expires_at, revoked_at),
    INSERT (digest, issuer, subject, expires_at), UPDATE (revoked_at)
    ON aureka_auth.firebase_workspace_sessions TO aureka_managed_auth_runtime;
CREATE POLICY firebase_self_read ON aureka_auth.firebase_workspace_sessions
    FOR SELECT TO aureka_managed_auth_runtime
    USING (digest = current_setting('app.firebase_session_digest', true));
CREATE POLICY firebase_verified_insert ON aureka_auth.firebase_workspace_sessions
    FOR INSERT TO aureka_managed_auth_runtime
    WITH CHECK (
        digest = current_setting('app.firebase_session_digest', true)
        AND issuer = current_setting('app.managed_issuer', true)
        AND subject = current_setting('app.managed_subject', true)
        AND revoked_at IS NULL
        AND EXISTS (
            SELECT 1 FROM aureka_auth.external_identity_links l
            WHERE l.issuer = firebase_workspace_sessions.issuer
              AND l.subject = firebase_workspace_sessions.subject
              AND l.disabled_at IS NULL
        )
    );
CREATE POLICY firebase_self_revoke ON aureka_auth.firebase_workspace_sessions
    FOR UPDATE TO aureka_managed_auth_runtime
    USING (digest = current_setting('app.firebase_session_digest', true) AND revoked_at IS NULL)
    WITH CHECK (digest = current_setting('app.firebase_session_digest', true) AND revoked_at IS NOT NULL);
COMMIT;
