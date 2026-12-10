-- aureka_system system_meetings: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE "aureka_system"."meeting_attendance_staff_links" (
    "attendance_id" uuid NOT NULL,
    "staff_id" uuid NOT NULL,
    "source_digest" text NOT NULL,
    "linked_by" uuid NOT NULL,
    "linked_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "meeting_attendance_staff_links_pkey" PRIMARY KEY (attendance_id)
);
ALTER TABLE "aureka_system"."meeting_attendance_staff_links" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."meeting_attendance_staff_links" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."meeting_attendance_staff_links" FROM PUBLIC;
CREATE TABLE "aureka_system"."module_registry" (
    "code" text NOT NULL,
    "name" text NOT NULL,
    "description" text,
    "schema_name" text,
    "route" text,
    "is_active" boolean DEFAULT true NOT NULL,
    "sort_order" integer NOT NULL,
    CONSTRAINT "module_registry_pkey" PRIMARY KEY (code),
    CONSTRAINT "module_registry_sort_order_key" UNIQUE (sort_order)
);
ALTER TABLE "aureka_system"."module_registry" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."module_registry" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."module_registry" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_meeting_attendance" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_id" uuid NOT NULL,
    "invitee_id" uuid,
    "attendee_user_id" uuid,
    "attendee_name" text NOT NULL,
    "attendee_room_id" bigint,
    "attendance_status" text DEFAULT 'hadir'::text NOT NULL,
    "attendance_at" timestamp with time zone DEFAULT now() NOT NULL,
    "verification_code" text DEFAULT ('ATT-'::text || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 16))) NOT NULL,
    "note" text DEFAULT ''::text NOT NULL,
    "created_by" uuid NOT NULL,
    CONSTRAINT "pmkp_meeting_attendance_attendance_status_check" CHECK ((attendance_status = ANY (ARRAY['hadir'::text, 'izin'::text, 'sakit'::text, 'tanpa_keterangan'::text]))),
    CONSTRAINT "pmkp_meeting_attendance_pkey" PRIMARY KEY (id),
    CONSTRAINT "pmkp_meeting_attendance_verification_code_key" UNIQUE (verification_code)
);
ALTER TABLE "aureka_system"."pmkp_meeting_attendance" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_meeting_attendance" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_meeting_attendance" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_meeting_documents" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_id" uuid NOT NULL,
    "document_type" text NOT NULL,
    "title" text NOT NULL,
    "bucket_id" text DEFAULT 'aureka-documents'::text,
    "object_path" text,
    "mime_type" text,
    "file_size_bytes" bigint,
    "sha256" text,
    "uploaded_by" uuid NOT NULL,
    "uploaded_at" timestamp with time zone DEFAULT now() NOT NULL,
    "original_filename" text,
    "extracted_text" text DEFAULT ''::text NOT NULL,
    "parsed_metadata" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "extraction_engine" text,
    "extraction_status" text DEFAULT 'pending'::text NOT NULL,
    "document_date" date,
    "document_number" text,
    "document_title" text,
    "extraction_error" text,
    "source_mode" text DEFAULT 'legacy_storage'::text NOT NULL,
    CONSTRAINT "pmkp_meeting_documents_bucket_id_check" CHECK ((bucket_id = ANY (ARRAY['aureka-documents'::text, 'aureka-exports'::text]))),
    CONSTRAINT "pmkp_meeting_documents_data_only_path_check" CHECK (((source_mode <> 'data_only'::text) OR ((object_path IS NULL) AND (bucket_id IS NULL)))),
    CONSTRAINT "pmkp_meeting_documents_document_type_check" CHECK ((document_type = ANY (ARRAY['undangan'::text, 'materi'::text, 'absensi'::text, 'notulensi'::text, 'gambar'::text, 'lampiran'::text, 'lainnya'::text]))),
    CONSTRAINT "pmkp_meeting_documents_extraction_status_check" CHECK ((extraction_status = ANY (ARRAY['pending'::text, 'completed'::text, 'metadata_only'::text, 'manual_review'::text, 'failed'::text]))),
    CONSTRAINT "pmkp_meeting_documents_file_size_bytes_check" CHECK (((file_size_bytes IS NULL) OR (file_size_bytes >= 0))),
    CONSTRAINT "pmkp_meeting_documents_source_mode_check" CHECK ((source_mode = ANY (ARRAY['legacy_storage'::text, 'data_only'::text]))),
    CONSTRAINT "pmkp_meeting_documents_pkey" PRIMARY KEY (id),
    CONSTRAINT "pmkp_meeting_documents_bucket_id_object_path_key" UNIQUE (bucket_id, object_path)
);
ALTER TABLE "aureka_system"."pmkp_meeting_documents" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_meeting_documents" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_meeting_documents" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_meeting_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "event_payload" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "actor_id" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "pmkp_meeting_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."pmkp_meeting_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_meeting_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_meeting_events" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_meeting_invitees" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_id" uuid NOT NULL,
    "invited_user_id" uuid,
    "invited_room_id" bigint,
    "invitee_name" text DEFAULT ''::text NOT NULL,
    "invitee_email" text,
    "invitee_role" text,
    "delivery_status" text DEFAULT 'queued'::text NOT NULL,
    "invitation_note" text DEFAULT ''::text NOT NULL,
    "sent_at" timestamp with time zone,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "response_status" text DEFAULT 'pending'::text NOT NULL,
    "response_note" text DEFAULT ''::text NOT NULL,
    "responded_at" timestamp with time zone,
    CONSTRAINT "pmkp_meeting_invitees_delivery_status_check" CHECK ((delivery_status = ANY (ARRAY['queued'::text, 'sent'::text, 'delivered'::text, 'failed'::text, 'cancelled'::text]))),
    CONSTRAINT "pmkp_meeting_invitees_response_status_check" CHECK ((response_status = ANY (ARRAY['pending'::text, 'accepted'::text, 'declined'::text]))),
    CONSTRAINT "pmkp_meeting_invitees_pkey" PRIMARY KEY (id),
    CONSTRAINT "pmkp_meeting_invitees_meeting_id_invited_user_id_invited_ro_key" UNIQUE (meeting_id, invited_user_id, invited_room_id, invitee_email)
);
ALTER TABLE "aureka_system"."pmkp_meeting_invitees" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_meeting_invitees" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_meeting_invitees" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_meeting_minutes" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_id" uuid NOT NULL,
    "summary" text DEFAULT ''::text NOT NULL,
    "discussion_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "decisions_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "action_items_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "finalized_at" timestamp with time zone,
    "finalized_by" uuid,
    "created_by" uuid NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "pmkp_meeting_minutes_pkey" PRIMARY KEY (id),
    CONSTRAINT "pmkp_meeting_minutes_meeting_id_key" UNIQUE (meeting_id)
);
ALTER TABLE "aureka_system"."pmkp_meeting_minutes" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_meeting_minutes" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_meeting_minutes" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_meetings" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_code" text DEFAULT ((('PMKP-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 10))) NOT NULL,
    "title" text NOT NULL,
    "meeting_type" text DEFAULT 'Rapat Komite'::text NOT NULL,
    "meeting_date" date NOT NULL,
    "start_time" time without time zone,
    "end_time" time without time zone,
    "room_id" bigint,
    "location" text DEFAULT ''::text NOT NULL,
    "organizer" text DEFAULT ''::text NOT NULL,
    "agenda" text DEFAULT ''::text NOT NULL,
    "status" text DEFAULT 'planned'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "register_no" bigint GENERATED BY DEFAULT AS IDENTITY NOT NULL,
    "document_date" date DEFAULT CURRENT_DATE NOT NULL,
    "document_number" text,
    CONSTRAINT "pmkp_meetings_status_check" CHECK ((status = ANY (ARRAY['planned'::text, 'invited'::text, 'in_progress'::text, 'completed'::text, 'cancelled'::text]))),
    CONSTRAINT "pmkp_meetings_pkey" PRIMARY KEY (id),
    CONSTRAINT "pmkp_meetings_meeting_code_key" UNIQUE (meeting_code)
);
ALTER TABLE "aureka_system"."pmkp_meetings" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_meetings" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_meetings" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_minutes_decision_links" (
    "revision_id" uuid NOT NULL,
    "decision_no" integer NOT NULL,
    "action_id" uuid NOT NULL,
    "linked_by" uuid NOT NULL,
    "linked_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "pmkp_minutes_decision_links_decision_no_check" CHECK ((decision_no > 0)),
    CONSTRAINT "pmkp_minutes_decision_links_pkey" PRIMARY KEY (revision_id, decision_no)
);
ALTER TABLE "aureka_system"."pmkp_minutes_decision_links" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_minutes_decision_links" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_minutes_decision_links" FROM PUBLIC;
CREATE TABLE "aureka_system"."pmkp_minutes_revisions" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "meeting_id" uuid NOT NULL,
    "minutes_id" uuid NOT NULL,
    "revision_no" integer NOT NULL,
    "summary" text NOT NULL,
    "discussion_json" jsonb NOT NULL,
    "decisions_json" jsonb NOT NULL,
    "action_items_json" jsonb NOT NULL,
    "finalized_by" uuid NOT NULL,
    "finalized_at" timestamp with time zone NOT NULL,
    CONSTRAINT "pmkp_minutes_revisions_revision_no_check" CHECK ((revision_no > 0)),
    CONSTRAINT "pmkp_minutes_revisions_pkey" PRIMARY KEY (id),
    CONSTRAINT "pmkp_minutes_revisions_meeting_id_revision_no_key" UNIQUE (meeting_id, revision_no)
);
ALTER TABLE "aureka_system"."pmkp_minutes_revisions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."pmkp_minutes_revisions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."pmkp_minutes_revisions" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- meeting_attendance_staff_links: meeting_attendance_staff_links_attendance_id_fkey FOREIGN KEY (attendance_id) REFERENCES aureka_system.pmkp_meeting_attendance(id) ON DELETE CASCADE
-- meeting_attendance_staff_links: meeting_attendance_staff_links_linked_by_fkey FOREIGN KEY (linked_by) REFERENCES auth.users(id)
-- meeting_attendance_staff_links: meeting_attendance_staff_links_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- pmkp_meeting_attendance.created_by: default auth.uid()
-- pmkp_meeting_attendance: pmkp_meeting_attendance_attendee_room_id_fkey FOREIGN KEY (attendee_room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- pmkp_meeting_attendance: pmkp_meeting_attendance_attendee_user_id_fkey FOREIGN KEY (attendee_user_id) REFERENCES auth.users(id) ON DELETE SET NULL
-- pmkp_meeting_attendance: pmkp_meeting_attendance_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- pmkp_meeting_attendance: pmkp_meeting_attendance_invitee_id_fkey FOREIGN KEY (invitee_id) REFERENCES aureka_system.pmkp_meeting_invitees(id) ON DELETE SET NULL
-- pmkp_meeting_attendance: pmkp_meeting_attendance_meeting_id_fkey FOREIGN KEY (meeting_id) REFERENCES aureka_system.pmkp_meetings(id) ON DELETE CASCADE
-- pmkp_meeting_documents.uploaded_by: default auth.uid()
-- pmkp_meeting_documents: pmkp_meeting_documents_meeting_id_fkey FOREIGN KEY (meeting_id) REFERENCES aureka_system.pmkp_meetings(id) ON DELETE CASCADE
-- pmkp_meeting_documents: pmkp_meeting_documents_uploaded_by_fkey FOREIGN KEY (uploaded_by) REFERENCES auth.users(id)
-- pmkp_meeting_events: pmkp_meeting_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- pmkp_meeting_events: pmkp_meeting_events_meeting_id_fkey FOREIGN KEY (meeting_id) REFERENCES aureka_system.pmkp_meetings(id) ON DELETE CASCADE
-- pmkp_meeting_invitees.created_by: default auth.uid()
-- pmkp_meeting_invitees: pmkp_meeting_invitees_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- pmkp_meeting_invitees: pmkp_meeting_invitees_invited_room_id_fkey FOREIGN KEY (invited_room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- pmkp_meeting_invitees: pmkp_meeting_invitees_invited_user_id_fkey FOREIGN KEY (invited_user_id) REFERENCES auth.users(id) ON DELETE SET NULL
-- pmkp_meeting_invitees: pmkp_meeting_invitees_meeting_id_fkey FOREIGN KEY (meeting_id) REFERENCES aureka_system.pmkp_meetings(id) ON DELETE CASCADE
-- pmkp_meeting_minutes.created_by: default auth.uid()
-- pmkp_meeting_minutes: pmkp_meeting_minutes_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- pmkp_meeting_minutes: pmkp_meeting_minutes_finalized_by_fkey FOREIGN KEY (finalized_by) REFERENCES auth.users(id)
-- pmkp_meeting_minutes: pmkp_meeting_minutes_meeting_id_fkey FOREIGN KEY (meeting_id) REFERENCES aureka_system.pmkp_meetings(id) ON DELETE CASCADE
-- pmkp_meetings.created_by: default auth.uid()
-- pmkp_meetings: pmkp_meetings_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- pmkp_meetings: pmkp_meetings_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- pmkp_minutes_decision_links: pmkp_minutes_decision_links_action_id_fkey FOREIGN KEY (action_id) REFERENCES aureka_governance.actions(id) ON DELETE RESTRICT
-- pmkp_minutes_decision_links: pmkp_minutes_decision_links_linked_by_fkey FOREIGN KEY (linked_by) REFERENCES auth.users(id)
-- pmkp_minutes_decision_links: pmkp_minutes_decision_links_revision_id_fkey FOREIGN KEY (revision_id) REFERENCES aureka_system.pmkp_minutes_revisions(id) ON DELETE RESTRICT
-- pmkp_minutes_revisions: pmkp_minutes_revisions_finalized_by_fkey FOREIGN KEY (finalized_by) REFERENCES auth.users(id)
-- pmkp_minutes_revisions: pmkp_minutes_revisions_meeting_id_fkey FOREIGN KEY (meeting_id) REFERENCES aureka_system.pmkp_meetings(id) ON DELETE RESTRICT
-- pmkp_minutes_revisions: pmkp_minutes_revisions_minutes_id_fkey FOREIGN KEY (minutes_id) REFERENCES aureka_system.pmkp_meeting_minutes(id) ON DELETE RESTRICT
