-- Catalog-derived candidate; no source rows or runtime grants.
BEGIN;
CREATE SCHEMA IF NOT EXISTS extensions;
CREATE EXTENSION IF NOT EXISTS vector WITH SCHEMA extensions;
CREATE TABLE aureka_system.knowledge_chunks (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    document_id uuid NOT NULL,
    document_version_id uuid NOT NULL,
    chunk_no integer NOT NULL CHECK (chunk_no >= 0),
    title text NOT NULL DEFAULT '',
    content text NOT NULL,
    search_vector tsvector GENERATED ALWAYS AS
      (to_tsvector('simple'::regconfig, coalesce(title, '') || ' ' || coalesce(content, ''))) STORED,
    embedding extensions.vector(768),
    embedding_model text NOT NULL DEFAULT 'gemini-embedding-2',
    metadata jsonb NOT NULL DEFAULT '{}',
    room_id bigint,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (document_version_id, chunk_no)
);
CREATE TABLE aureka_system.knowledge_ingestion_jobs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    document_version_id uuid NOT NULL UNIQUE,
    status text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','processing','completed','failed','cancelled')),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts integer NOT NULL DEFAULT 5 CHECK (max_attempts BETWEEN 1 AND 20),
    available_at timestamptz NOT NULL DEFAULT now(),
    locked_at timestamptz,
    locked_by text,
    last_error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
ALTER TABLE aureka_system.knowledge_chunks ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.knowledge_chunks FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.knowledge_ingestion_jobs ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.knowledge_ingestion_jobs FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_system.knowledge_chunks, aureka_system.knowledge_ingestion_jobs FROM PUBLIC;
COMMIT;
-- Foreign keys and source indexes are added in the subsequent catalog reconciliation.
