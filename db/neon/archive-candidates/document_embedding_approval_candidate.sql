-- Explicit governance gate for provider-bound document text. No grants.
BEGIN;
CREATE TABLE aureka_system.document_embedding_approvals(
 version_id uuid PRIMARY KEY REFERENCES aureka_system.controlled_document_versions(id) ON DELETE RESTRICT,
 content_sha256 text NOT NULL CHECK(content_sha256~'^[a-f0-9]{64}$'),
 model text NOT NULL CHECK(model='gemini-embedding-2'),
 approved_by uuid NOT NULL,
 approved_at timestamptz NOT NULL DEFAULT now(),
 revoked_at timestamptz,
 CHECK(revoked_at IS NULL OR revoked_at>=approved_at)
);
ALTER TABLE aureka_system.document_embedding_approvals ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.document_embedding_approvals FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_system.document_embedding_approvals FROM PUBLIC;
COMMIT;
-- A separately authorized reviewer must confirm document content is permitted
-- to leave the institution, including title/code and embedded personal data.
-- Approval digest binds exact extracted_text/title/code/owner room; no default
-- approval, no provider requests, no actual data transfer on installation.
