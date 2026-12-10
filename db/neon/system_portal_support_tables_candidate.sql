-- aureka_system system_portal_support: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE "aureka_system"."public_auto_policy" (
    "singleton" boolean DEFAULT true NOT NULL,
    "enabled" boolean NOT NULL,
    "approved_by" uuid NOT NULL,
    "updated_at" timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT "public_auto_policy_singleton_check" CHECK (singleton),
    CONSTRAINT "public_auto_policy_pkey" PRIMARY KEY (singleton)
);
ALTER TABLE "aureka_system"."public_auto_policy" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."public_auto_policy" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."public_auto_policy" FROM PUBLIC;
CREATE TABLE "aureka_system"."public_auto_policy_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "enabled" boolean NOT NULL,
    "actor_id" uuid NOT NULL,
    "changed_at" timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT "public_auto_policy_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."public_auto_policy_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."public_auto_policy_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."public_auto_policy_events" FROM PUBLIC;
CREATE TABLE "aureka_system"."public_portal_snapshots" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "domain" text NOT NULL,
    "period_label" text NOT NULL,
    "payload" jsonb NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "approved_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "published_at" timestamp with time zone,
    "withdrawn_at" timestamp with time zone,
    "publication_mode" text DEFAULT 'manual'::text NOT NULL,
    "policy_approved_at" timestamp with time zone,
    CONSTRAINT "aureka_public_portal_payload_limit" CHECK ((octet_length((payload)::text) <= 65536)),
    CONSTRAINT "public_portal_snapshots_domain_check" CHECK ((domain = ANY (ARRAY['inm'::text, 'safety'::text, 'risk'::text]))),
    CONSTRAINT "public_portal_snapshots_payload_check" CHECK ((jsonb_typeof(payload) = 'object'::text)),
    CONSTRAINT "public_portal_snapshots_period_label_check" CHECK (((length(period_label) >= 4) AND (length(period_label) <= 64))),
    CONSTRAINT "public_portal_snapshots_publication_mode_check" CHECK ((publication_mode = ANY (ARRAY['manual'::text, 'automatic'::text]))),
    CONSTRAINT "public_portal_snapshots_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'published'::text, 'superseded'::text, 'withdrawn'::text]))),
    CONSTRAINT "public_portal_snapshots_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."public_portal_snapshots" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."public_portal_snapshots" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."public_portal_snapshots" FROM PUBLIC;
CREATE TABLE "aureka_system"."support_conversations" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "created_by" uuid NOT NULL,
    "subject" text DEFAULT 'Bantuan Super Admin'::text NOT NULL,
    "status" text DEFAULT 'open'::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "support_conversations_status_check" CHECK ((status = ANY (ARRAY['open'::text, 'closed'::text]))),
    CONSTRAINT "support_conversations_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."support_conversations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."support_conversations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."support_conversations" FROM PUBLIC;
CREATE TABLE "aureka_system"."support_messages" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "conversation_id" uuid NOT NULL,
    "sender_id" uuid NOT NULL,
    "body" text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "read_at" timestamp with time zone,
    CONSTRAINT "support_messages_body_check" CHECK (((length(TRIM(BOTH FROM body)) >= 1) AND (length(TRIM(BOTH FROM body)) <= 4000))),
    CONSTRAINT "support_messages_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."support_messages" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."support_messages" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."support_messages" FROM PUBLIC;
CREATE TABLE "aureka_system"."support_reminder_reads" (
    "conversation_id" uuid NOT NULL,
    "user_id" uuid NOT NULL,
    "read_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "support_reminder_reads_pkey" PRIMARY KEY (conversation_id, user_id)
);
ALTER TABLE "aureka_system"."support_reminder_reads" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."support_reminder_reads" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."support_reminder_reads" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- support_conversations.created_by: default auth.uid()
-- support_conversations: support_conversations_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id) ON DELETE RESTRICT
-- support_conversations: support_conversations_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- support_messages.sender_id: default auth.uid()
-- support_messages: support_messages_conversation_id_fkey FOREIGN KEY (conversation_id) REFERENCES aureka_system.support_conversations(id) ON DELETE CASCADE
-- support_messages: support_messages_sender_id_fkey FOREIGN KEY (sender_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- support_reminder_reads: support_reminder_reads_conversation_id_fkey FOREIGN KEY (conversation_id) REFERENCES aureka_system.support_conversations(id) ON DELETE CASCADE
-- support_reminder_reads: support_reminder_reads_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id) ON DELETE CASCADE
