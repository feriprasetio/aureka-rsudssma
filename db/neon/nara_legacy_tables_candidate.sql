-- nara_legacy_reconciliation nara_legacy: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE SCHEMA IF NOT EXISTS "nara_legacy_reconciliation";
REVOKE ALL ON SCHEMA "nara_legacy_reconciliation" FROM PUBLIC;
CREATE TABLE "nara_legacy_reconciliation"."nara_attachments" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "session_id" uuid NOT NULL,
    "file_name" text NOT NULL,
    "file_hash" text NOT NULL,
    "mime_type" text NOT NULL,
    "original_bytes" integer NOT NULL,
    "distilled_context" text NOT NULL,
    "distilled_tokens" integer DEFAULT 0 NOT NULL,
    "storage_path" text,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "nara_attachments_pkey" PRIMARY KEY (id)
);
ALTER TABLE "nara_legacy_reconciliation"."nara_attachments" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "nara_legacy_reconciliation"."nara_attachments" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "nara_legacy_reconciliation"."nara_attachments" FROM PUBLIC;
CREATE TABLE "nara_legacy_reconciliation"."nara_messages" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "session_id" uuid NOT NULL,
    "role" text NOT NULL,
    "content" text NOT NULL,
    "artifact_json" jsonb,
    "api_engine_used" text,
    "prompt_tokens" integer DEFAULT 0 NOT NULL,
    "completion_tokens" integer DEFAULT 0 NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "nara_messages_role_check" CHECK ((role = ANY (ARRAY['user'::text, 'assistant'::text, 'system'::text]))),
    CONSTRAINT "nara_messages_pkey" PRIMARY KEY (id)
);
ALTER TABLE "nara_legacy_reconciliation"."nara_messages" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "nara_legacy_reconciliation"."nara_messages" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "nara_legacy_reconciliation"."nara_messages" FROM PUBLIC;
CREATE TABLE "nara_legacy_reconciliation"."nara_response_cache" (
    "cache_key" text NOT NULL,
    "module_slug" text NOT NULL,
    "response_text" text NOT NULL,
    "artifact_json" jsonb,
    "saved_tokens" integer DEFAULT 0 NOT NULL,
    "hit_count" integer DEFAULT 1 NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "nara_response_cache_pkey" PRIMARY KEY (cache_key)
);
ALTER TABLE "nara_legacy_reconciliation"."nara_response_cache" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "nara_legacy_reconciliation"."nara_response_cache" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "nara_legacy_reconciliation"."nara_response_cache" FROM PUBLIC;
CREATE TABLE "nara_legacy_reconciliation"."nara_sessions" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "user_id" uuid,
    "title" text NOT NULL,
    "module_slug" text DEFAULT 'mutu_indikator'::text NOT NULL,
    "unit_scope" text DEFAULT 'Semua ruangan'::text NOT NULL,
    "period_scope" text DEFAULT '2026-12'::text NOT NULL,
    "total_tokens_used" integer DEFAULT 0 NOT NULL,
    "total_tokens_saved" integer DEFAULT 0 NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "nara_sessions_pkey" PRIMARY KEY (id)
);
ALTER TABLE "nara_legacy_reconciliation"."nara_sessions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "nara_legacy_reconciliation"."nara_sessions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "nara_legacy_reconciliation"."nara_sessions" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- nara_attachments: nara_attachments_session_id_fkey FOREIGN KEY (session_id) REFERENCES nara_legacy_reconciliation.nara_sessions(id) ON DELETE CASCADE
-- nara_messages: nara_messages_session_id_fkey FOREIGN KEY (session_id) REFERENCES nara_legacy_reconciliation.nara_sessions(id) ON DELETE CASCADE
-- nara_sessions: nara_sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id) ON DELETE CASCADE
