-- aureka_system system_education: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE "aureka_system"."education_assessments" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "event_id" uuid NOT NULL,
    "participant_id" uuid NOT NULL,
    "assessment_type" text NOT NULL,
    "score" numeric(6,2),
    "passed" boolean,
    "result_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "assessed_by" uuid,
    "assessed_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "education_assessments_assessment_type_check" CHECK ((assessment_type = ANY (ARRAY['pre_test'::text, 'post_test'::text, 'kompetensi'::text, 'evaluasi'::text]))),
    CONSTRAINT "education_assessments_score_check" CHECK (((score IS NULL) OR ((score >= (0)::numeric) AND (score <= (100)::numeric)))),
    CONSTRAINT "education_assessments_pkey" PRIMARY KEY (id),
    CONSTRAINT "education_assessments_participant_id_assessment_type_key" UNIQUE (participant_id, assessment_type)
);
ALTER TABLE "aureka_system"."education_assessments" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_assessments" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_assessments" FROM PUBLIC;
CREATE TABLE "aureka_system"."education_attendance" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "event_id" uuid NOT NULL,
    "participant_id" uuid NOT NULL,
    "session_label" text DEFAULT 'Utama'::text NOT NULL,
    "attendance_status" text DEFAULT 'hadir'::text NOT NULL,
    "attended_minutes" integer DEFAULT 0 NOT NULL,
    "checked_at" timestamp with time zone DEFAULT now() NOT NULL,
    "checked_by" uuid NOT NULL,
    CONSTRAINT "education_attendance_attendance_status_check" CHECK ((attendance_status = ANY (ARRAY['hadir'::text, 'izin'::text, 'sakit'::text, 'tanpa_keterangan'::text]))),
    CONSTRAINT "education_attendance_attended_minutes_check" CHECK ((attended_minutes >= 0)),
    CONSTRAINT "education_attendance_pkey" PRIMARY KEY (id),
    CONSTRAINT "education_attendance_participant_id_session_label_key" UNIQUE (participant_id, session_label)
);
ALTER TABLE "aureka_system"."education_attendance" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_attendance" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_attendance" FROM PUBLIC;
CREATE TABLE "aureka_system"."education_certificate_counters" (
    "certificate_year" integer NOT NULL,
    "last_number" integer NOT NULL,
    CONSTRAINT "education_certificate_counters_certificate_year_check" CHECK (((certificate_year >= 2000) AND (certificate_year <= 2200))),
    CONSTRAINT "education_certificate_counters_last_number_check" CHECK ((last_number > 0)),
    CONSTRAINT "education_certificate_counters_pkey" PRIMARY KEY (certificate_year)
);
ALTER TABLE "aureka_system"."education_certificate_counters" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_certificate_counters" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_certificate_counters" FROM PUBLIC;
CREATE TABLE "aureka_system"."education_certificate_templates" (
    "template_key" text NOT NULL,
    "display_label" text NOT NULL,
    "layout" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "updated_by" uuid NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "education_certificate_templates_layout_check" CHECK ((jsonb_typeof(layout) = 'object'::text)),
    CONSTRAINT "education_certificate_templates_template_key_check" CHECK ((template_key = ANY (ARRAY['in_house_training'::text, 'student_orientation'::text]))),
    CONSTRAINT "education_certificate_templates_pkey" PRIMARY KEY (template_key)
);
ALTER TABLE "aureka_system"."education_certificate_templates" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_certificate_templates" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_certificate_templates" FROM PUBLIC;
CREATE TABLE "aureka_system"."education_certificates" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "event_id" uuid NOT NULL,
    "participant_id" uuid NOT NULL,
    "certificate_number" text NOT NULL,
    "issue_date" date DEFAULT CURRENT_DATE NOT NULL,
    "credit_points" numeric(8,2),
    "competency_result" text DEFAULT ''::text NOT NULL,
    "bucket_id" text DEFAULT 'aureka-exports'::text NOT NULL,
    "object_path" text,
    "file_sha256" text,
    "verification_code" text DEFAULT ('CERT-'::text || upper(encode(extensions.gen_random_bytes(16), 'hex'::text))) NOT NULL,
    "issued_by" uuid NOT NULL,
    "issued_at" timestamp with time zone DEFAULT now() NOT NULL,
    "revoked_at" timestamp with time zone,
    "revoke_reason" text,
    "render_snapshot" jsonb,
    "render_snapshot_sha256" text,
    CONSTRAINT "education_certificates_bucket_id_check" CHECK ((bucket_id = 'aureka-exports'::text)),
    CONSTRAINT "education_certificates_render_snapshot_hash_check" CHECK (((render_snapshot IS NULL) OR ((jsonb_typeof(render_snapshot) = 'object'::text) AND (render_snapshot_sha256 ~ '^[a-f0-9]{64}$'::text)))),
    CONSTRAINT "education_certificates_pkey" PRIMARY KEY (id),
    CONSTRAINT "education_certificates_certificate_number_key" UNIQUE (certificate_number),
    CONSTRAINT "education_certificates_event_id_participant_id_key" UNIQUE (event_id, participant_id),
    CONSTRAINT "education_certificates_verification_code_key" UNIQUE (verification_code)
);
ALTER TABLE "aureka_system"."education_certificates" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_certificates" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_certificates" FROM PUBLIC;
CREATE TABLE "aureka_system"."education_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "event_code" text DEFAULT ((('EDU-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 10))) NOT NULL,
    "event_type" text NOT NULL,
    "title" text NOT NULL,
    "topic" text DEFAULT ''::text NOT NULL,
    "organizer" text DEFAULT ''::text NOT NULL,
    "room_id" bigint,
    "start_at" timestamp with time zone NOT NULL,
    "end_at" timestamp with time zone,
    "venue" text DEFAULT ''::text NOT NULL,
    "instructor_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "learning_objectives" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "assessment_config" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "certificate_template" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "education_events_check" CHECK (((end_at IS NULL) OR (end_at >= start_at))),
    CONSTRAINT "education_events_event_type_check" CHECK ((event_type = ANY (ARRAY['in_house_training'::text, 'orientasi_mahasiswa'::text, 'pelatihan_lainnya'::text]))),
    CONSTRAINT "education_events_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'published'::text, 'ongoing'::text, 'completed'::text, 'cancelled'::text]))),
    CONSTRAINT "education_events_pkey" PRIMARY KEY (id),
    CONSTRAINT "education_events_event_code_key" UNIQUE (event_code)
);
ALTER TABLE "aureka_system"."education_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_events" FROM PUBLIC;
CREATE TABLE "aureka_system"."education_participants" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "event_id" uuid NOT NULL,
    "participant_type" text NOT NULL,
    "staff_id" uuid,
    "source_quality_record_id" uuid,
    "full_name" text NOT NULL,
    "participant_code" text DEFAULT ''::text NOT NULL,
    "institution" text DEFAULT ''::text NOT NULL,
    "profession_or_program" text DEFAULT ''::text NOT NULL,
    "room_id" bigint,
    "email" text,
    "status" text DEFAULT 'registered'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "participant_role" text DEFAULT 'Peserta'::text NOT NULL,
    "activity_name" text DEFAULT 'Orientasi Mahasiswa'::text NOT NULL,
    "period_label" text DEFAULT ''::text NOT NULL,
    "signed_date" date,
    "materials" text[] DEFAULT ARRAY[]::text[] NOT NULL,
    "orientation_notes" text DEFAULT ''::text NOT NULL,
    CONSTRAINT "education_participants_participant_type_check" CHECK ((participant_type = ANY (ARRAY['staff'::text, 'student'::text, 'external'::text]))),
    CONSTRAINT "education_participants_status_check" CHECK ((status = ANY (ARRAY['registered'::text, 'confirmed'::text, 'completed'::text, 'cancelled'::text]))),
    CONSTRAINT "education_participants_pkey" PRIMARY KEY (id),
    CONSTRAINT "education_participants_event_id_participant_type_participan_key" UNIQUE (event_id, participant_type, participant_code),
    CONSTRAINT "education_participants_event_source_quality_record_key" UNIQUE (event_id, source_quality_record_id)
);
ALTER TABLE "aureka_system"."education_participants" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."education_participants" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."education_participants" FROM PUBLIC;
CREATE TABLE "aureka_system"."generated_artifacts" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "artifact_code" text DEFAULT ((('AUR-DOC-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 12))) NOT NULL,
    "artifact_type" text NOT NULL,
    "entity_type" text NOT NULL,
    "entity_id" uuid,
    "room_id" bigint,
    "title" text NOT NULL,
    "bucket_id" text DEFAULT 'aureka-exports'::text NOT NULL,
    "object_path" text NOT NULL,
    "mime_type" text DEFAULT 'application/pdf'::text NOT NULL,
    "file_size_bytes" bigint,
    "sha256" text NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "metadata" jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT "generated_artifacts_bucket_id_check" CHECK ((bucket_id = 'aureka-exports'::text)),
    CONSTRAINT "generated_artifacts_file_size_bytes_check" CHECK (((file_size_bytes IS NULL) OR (file_size_bytes >= 0))),
    CONSTRAINT "generated_artifacts_sha256_check" CHECK ((sha256 ~ '^[0-9A-Fa-f]{64}$'::text)),
    CONSTRAINT "generated_artifacts_pkey" PRIMARY KEY (id),
    CONSTRAINT "generated_artifacts_artifact_code_key" UNIQUE (artifact_code),
    CONSTRAINT "generated_artifacts_object_path_key" UNIQUE (object_path)
);
ALTER TABLE "aureka_system"."generated_artifacts" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."generated_artifacts" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."generated_artifacts" FROM PUBLIC;
CREATE TABLE "aureka_system"."inm_server_attestations" (
    "actor_id" uuid NOT NULL,
    "period_label" text NOT NULL,
    "payload" jsonb NOT NULL,
    "source_fingerprint" text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "inm_server_attestations_period_label_check" CHECK ((period_label ~ '^20[0-9]{2}-(0[1-9]|1[0-2])$'::text)),
    CONSTRAINT "inm_server_attestations_pkey" PRIMARY KEY (actor_id, period_label)
);
ALTER TABLE "aureka_system"."inm_server_attestations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."inm_server_attestations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."inm_server_attestations" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- education_assessments: education_assessments_assessed_by_fkey FOREIGN KEY (assessed_by) REFERENCES auth.users(id)
-- education_assessments: education_assessments_event_id_fkey FOREIGN KEY (event_id) REFERENCES aureka_system.education_events(id) ON DELETE CASCADE
-- education_assessments: education_assessments_participant_id_fkey FOREIGN KEY (participant_id) REFERENCES aureka_system.education_participants(id) ON DELETE CASCADE
-- education_attendance.checked_by: default auth.uid()
-- education_attendance: education_attendance_checked_by_fkey FOREIGN KEY (checked_by) REFERENCES auth.users(id)
-- education_attendance: education_attendance_event_id_fkey FOREIGN KEY (event_id) REFERENCES aureka_system.education_events(id) ON DELETE CASCADE
-- education_attendance: education_attendance_participant_id_fkey FOREIGN KEY (participant_id) REFERENCES aureka_system.education_participants(id) ON DELETE CASCADE
-- education_certificate_templates: education_certificate_templates_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id) ON DELETE RESTRICT
-- education_certificates.issued_by: default auth.uid()
-- education_certificates: education_certificates_event_id_fkey FOREIGN KEY (event_id) REFERENCES aureka_system.education_events(id) ON DELETE RESTRICT
-- education_certificates: education_certificates_issued_by_fkey FOREIGN KEY (issued_by) REFERENCES auth.users(id)
-- education_certificates: education_certificates_participant_id_fkey FOREIGN KEY (participant_id) REFERENCES aureka_system.education_participants(id) ON DELETE RESTRICT
-- education_events.created_by: default auth.uid()
-- education_events: education_events_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- education_events: education_events_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- education_participants.created_by: default auth.uid()
-- education_participants: education_participants_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- education_participants: education_participants_event_id_fkey FOREIGN KEY (event_id) REFERENCES aureka_system.education_events(id) ON DELETE CASCADE
-- education_participants: education_participants_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- education_participants: education_participants_source_quality_record_id_fkey FOREIGN KEY (source_quality_record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE SET NULL
-- education_participants: education_participants_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE SET NULL
-- generated_artifacts.created_by: default auth.uid()
-- generated_artifacts: generated_artifacts_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- generated_artifacts: generated_artifacts_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
