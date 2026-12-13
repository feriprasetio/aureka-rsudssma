-- Candidate only, not applied to production. No implicit email-based identity links.
-- Store only independently reviewed username/provider-email/issuer/subject mappings.
BEGIN;
CREATE TABLE aureka_auth.supabase_login_aliases (
    username text PRIMARY KEY CHECK (username ~ '^[a-z0-9][a-z0-9._-]{2,29}$'),
    email text NOT NULL CHECK (octet_length(email) BETWEEN 3 AND 254 AND position('@' in email) > 1),
    issuer text NOT NULL CHECK (issuer = 'https://cgiznqvgrwpgmxqrmlga.supabase.co/auth/v1'),
    subject text NOT NULL,
    linked_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    disabled_at timestamptz,
    UNIQUE (issuer, subject),
    FOREIGN KEY (issuer, subject) REFERENCES aureka_auth.external_identity_links(issuer, subject) ON DELETE RESTRICT,
    CHECK (disabled_at IS NULL OR disabled_at >= linked_at)
);
ALTER TABLE aureka_auth.supabase_login_aliases ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.supabase_login_aliases FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.supabase_login_aliases FROM PUBLIC;
GRANT SELECT (username,email,issuer,subject,disabled_at) ON aureka_auth.supabase_login_aliases TO aureka_managed_auth_runtime;
CREATE POLICY supabase_alias_lookup ON aureka_auth.supabase_login_aliases FOR SELECT TO aureka_managed_auth_runtime
    USING (disabled_at IS NULL AND username = current_setting('app.supabase_login_username',true));
COMMIT;
