-- Candidate only. External identity binding is administrator-provisioned,
-- never created from email matching or an unverified provider claim.
-- Apply only after the identity foundation and approved production reconciliation.
BEGIN;
CREATE TABLE aureka_auth.external_identity_links (
    issuer text NOT NULL CHECK (
        octet_length(issuer) BETWEEN 9 AND 512 AND
        issuer ~ '^https://[a-z0-9][a-z0-9.-]+(/[A-Za-z0-9._~/-]+)?$'
    ),
    subject text NOT NULL CHECK (
        octet_length(subject) BETWEEN 1 AND 256 AND
        subject ~ '^[A-Za-z0-9._~:@-]+$'
    ),
    user_id uuid NOT NULL REFERENCES aureka_auth.auth_users(id) ON DELETE RESTRICT,
    linked_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    disabled_at timestamptz,
    PRIMARY KEY (issuer, subject),
    UNIQUE (issuer, user_id),
    CHECK (disabled_at IS NULL OR disabled_at >= linked_at)
);
CREATE INDEX external_identity_links_user_idx
    ON aureka_auth.external_identity_links(user_id);
ALTER TABLE aureka_auth.external_identity_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.external_identity_links FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.external_identity_links FROM PUBLIC;
-- No runtime grants, policies, automatic links, or real users in this candidate.
COMMIT;
