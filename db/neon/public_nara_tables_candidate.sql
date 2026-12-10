-- public public_nara: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE "public"."User" (
    "id" text NOT NULL,
    "name" text NOT NULL,
    "username" text NOT NULL,
    "passwordHash" text NOT NULL,
    "role" text DEFAULT 'user'::text NOT NULL,
    "mustChangePassword" boolean DEFAULT true NOT NULL,
    "active" boolean DEFAULT true NOT NULL,
    "createdAt" timestamp(3) without time zone DEFAULT CURRENT_TIMESTAMP NOT NULL,
    "updatedAt" timestamp(3) without time zone NOT NULL,
    CONSTRAINT "User_pkey" PRIMARY KEY (id),
    CONSTRAINT "User_username_key" UNIQUE (username)
);
ALTER TABLE "public"."User" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "public"."User" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "public"."User" FROM PUBLIC;
CREATE TABLE "public"."nara_attachments" (
    "user_id" uuid NOT NULL,
    "session_id" text NOT NULL,
    "turn_id" uuid NOT NULL,
    "distilled_context" jsonb NOT NULL,
    "distilled_tokens" integer NOT NULL,
    "file_name" text,
    "file_hash" text,
    "mime_type" text,
    "original_bytes" integer,
    "storage_path" text,
    CONSTRAINT "nara_attachment_original_check" CHECK ((((file_name IS NULL) AND (file_hash IS NULL) AND (mime_type IS NULL) AND (original_bytes IS NULL) AND (storage_path IS NULL)) OR ((file_name IS NOT NULL) AND ((char_length(file_name) >= 1) AND (char_length(file_name) <= 160)) AND (file_hash IS NOT NULL) AND (file_hash ~ '^[0-9a-f]{64}$'::text) AND (mime_type IS NOT NULL) AND (mime_type = ANY (ARRAY['text/csv'::text, 'text/tab-separated-values'::text, 'text/plain'::text, 'application/json'::text, 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'::text, 'application/pdf'::text])) AND (original_bytes IS NOT NULL) AND ((original_bytes >= 1) AND (original_bytes <= 5242880)) AND (storage_path IS NOT NULL) AND (storage_path = (((((((user_id)::text || '/'::text) || session_id) || '/'::text) || (turn_id)::text) || '/'::text) || file_hash))))),
    CONSTRAINT "nara_attachments_distilled_tokens_check" CHECK ((distilled_tokens >= 0)),
    CONSTRAINT "nara_attachments_pkey" PRIMARY KEY (user_id, session_id, turn_id)
);
ALTER TABLE "public"."nara_attachments" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "public"."nara_attachments" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "public"."nara_attachments" FROM PUBLIC;
CREATE TABLE "public"."nara_messages" (
    "id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
    "user_id" uuid NOT NULL,
    "session_id" text NOT NULL,
    "turn_id" uuid NOT NULL,
    "role" text NOT NULL,
    "content" text NOT NULL,
    "artifact_json" jsonb,
    "api_engine_used" text,
    "prompt_tokens" integer DEFAULT 0 NOT NULL,
    "completion_tokens" integer DEFAULT 0 NOT NULL,
    CONSTRAINT "nara_messages_completion_tokens_check" CHECK ((completion_tokens >= 0)),
    CONSTRAINT "nara_messages_content_check" CHECK (((char_length(content) >= 1) AND (char_length(content) <= 50000))),
    CONSTRAINT "nara_messages_prompt_tokens_check" CHECK ((prompt_tokens >= 0)),
    CONSTRAINT "nara_messages_role_check" CHECK ((role = ANY (ARRAY['user'::text, 'assistant'::text]))),
    CONSTRAINT "nara_messages_pkey" PRIMARY KEY (id),
    CONSTRAINT "nara_messages_user_id_session_id_turn_id_role_key" UNIQUE (user_id, session_id, turn_id, role)
);
ALTER TABLE "public"."nara_messages" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "public"."nara_messages" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "public"."nara_messages" FROM PUBLIC;
CREATE TABLE "public"."nara_response_cache" (
    "user_id" uuid NOT NULL,
    "cache_key" text NOT NULL,
    "response_text" text NOT NULL,
    "artifact_json" jsonb NOT NULL,
    "saved_tokens" integer DEFAULT 0 NOT NULL,
    "hit_count" bigint DEFAULT 0 NOT NULL,
    "expires_at" timestamp with time zone NOT NULL,
    CONSTRAINT "nara_response_cache_cache_key_check" CHECK ((cache_key ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT "nara_response_cache_hit_count_check" CHECK ((hit_count >= 0)),
    CONSTRAINT "nara_response_cache_response_text_check" CHECK (((char_length(response_text) >= 1) AND (char_length(response_text) <= 50000))),
    CONSTRAINT "nara_response_cache_saved_tokens_check" CHECK ((saved_tokens >= 0)),
    CONSTRAINT "nara_response_cache_pkey" PRIMARY KEY (user_id, cache_key)
);
ALTER TABLE "public"."nara_response_cache" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "public"."nara_response_cache" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "public"."nara_response_cache" FROM PUBLIC;
CREATE TABLE "public"."nara_sessions" (
    "user_id" uuid NOT NULL,
    "id" text NOT NULL,
    "title" text NOT NULL,
    "module_slug" text,
    "unit_scope" text NOT NULL,
    "period_scope" text NOT NULL,
    "total_tokens_used" bigint DEFAULT 0 NOT NULL,
    "total_tokens_saved" bigint DEFAULT 0 NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "deleting_at" timestamp with time zone,
    CONSTRAINT "nara_sessions_id_check" CHECK ((id ~ '^[a-z0-9]{8,40}$'::text)),
    CONSTRAINT "nara_sessions_title_check" CHECK (((char_length(title) >= 1) AND (char_length(title) <= 80))),
    CONSTRAINT "nara_sessions_pkey" PRIMARY KEY (user_id, id)
);
ALTER TABLE "public"."nara_sessions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "public"."nara_sessions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "public"."nara_sessions" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- nara_attachments: nara_attachments_user_id_session_id_fkey FOREIGN KEY (user_id, session_id) REFERENCES nara_sessions(user_id, id) ON DELETE CASCADE
-- nara_messages: nara_messages_user_id_session_id_fkey FOREIGN KEY (user_id, session_id) REFERENCES nara_sessions(user_id, id) ON DELETE CASCADE
-- nara_response_cache: nara_response_cache_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id) ON DELETE CASCADE
-- nara_sessions: nara_sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id) ON DELETE CASCADE
