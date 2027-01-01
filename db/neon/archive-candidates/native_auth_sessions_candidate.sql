-- Native auth candidate for isolated development only. No grants or deployment.
-- Requires PostgreSQL pgcrypto in the extensions schema; reconcile an existing
-- installation in another schema before applying this candidate.
BEGIN;
CREATE SCHEMA IF NOT EXISTS extensions;
CREATE EXTENSION IF NOT EXISTS pgcrypto WITH SCHEMA extensions;
CREATE TABLE aureka_auth.access_sessions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES aureka_auth.auth_users(id) ON DELETE CASCADE,
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest)=32),
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    CHECK (expires_at>created_at)
);
CREATE INDEX access_sessions_user_idx ON aureka_auth.access_sessions(user_id);
CREATE INDEX access_sessions_expiry_idx ON aureka_auth.access_sessions(expires_at);
CREATE TABLE aureka_auth.login_rate_windows (
    key_digest bytea PRIMARY KEY CHECK (octet_length(key_digest)=32),
    window_started_at timestamptz NOT NULL DEFAULT now(),
    attempts integer NOT NULL CHECK (attempts BETWEEN 1 AND 1000000)
);
ALTER TABLE aureka_auth.access_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.access_sessions FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.login_rate_windows ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_auth.login_rate_windows FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_auth.access_sessions,aureka_auth.login_rate_windows FROM PUBLIC;
COMMIT;
