-- Run in a reviewed migration after native auth RLS and role setup.
-- Link only provider accounts verified by an operator. No email-based linking.
BEGIN;
CREATE TABLE aureka_auth.managed_identity_links (
    issuer text NOT NULL CHECK (issuer ~ '^https://[a-z0-9.-]+[.]neon[.]tech$'),
    subject text NOT NULL CHECK (subject ~ '^[A-Za-z0-9_-]{1,128}$'),
    user_id uuid NOT NULL REFERENCES aureka_auth.auth_users(id),
    linked_at timestamptz NOT NULL DEFAULT now(),
    revoked_at timestamptz CHECK (revoked_at >= linked_at),
    PRIMARY KEY (issuer, subject)
);
CREATE UNIQUE INDEX managed_identity_links_active_user
    ON aureka_auth.managed_identity_links (issuer, user_id)
    WHERE revoked_at IS NULL;
ALTER TABLE aureka_auth.managed_identity_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.managed_identity_links FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.managed_identity_links FROM PUBLIC;
GRANT SELECT ON aureka_auth.managed_identity_links TO aureka_native_auth_runtime;
CREATE POLICY managed_identity_links_runtime_read
    ON aureka_auth.managed_identity_links FOR SELECT TO aureka_native_auth_runtime
    USING (revoked_at IS NULL);
COMMIT;
