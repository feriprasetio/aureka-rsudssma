-- aureka_patient_safety patient_safety: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE SCHEMA IF NOT EXISTS "aureka_patient_safety";
REVOKE ALL ON SCHEMA "aureka_patient_safety" FROM PUBLIC;
CREATE TABLE "aureka_patient_safety"."audit_log" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "entity_type" text NOT NULL,
    "entity_id" uuid NOT NULL,
    "action" text NOT NULL,
    "actor_user_id" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "audit_log_action_check" CHECK ((action = ANY (ARRAY['INSERT'::text, 'UPDATE'::text]))),
    CONSTRAINT "audit_log_entity_type_check" CHECK ((entity_type = ANY (ARRAY['incident'::text, 'investigation'::text]))),
    CONSTRAINT "audit_log_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_patient_safety"."audit_log" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_patient_safety"."audit_log" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_patient_safety"."audit_log" FROM PUBLIC;
CREATE TABLE "aureka_patient_safety"."culture_responses" (
    "response_id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "response_code" text DEFAULT ((('SC-'::text || to_char(now(), 'YYYYMMDD'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 8))) NOT NULL,
    "survey_period" text NOT NULL,
    "unit_name" text NOT NULL,
    "profession_group" text NOT NULL,
    "hospital_tenure" text DEFAULT ''::text NOT NULL,
    "unit_tenure" text DEFAULT ''::text NOT NULL,
    "shift_pattern" text DEFAULT ''::text NOT NULL,
    "primary_role" text DEFAULT ''::text NOT NULL,
    "direct_patient_contact" text DEFAULT ''::text NOT NULL,
    "answers" jsonb NOT NULL,
    "answered_item_count" integer DEFAULT 0 NOT NULL,
    "submitted_at" timestamp with time zone DEFAULT now() NOT NULL,
    "respondent_person_id" uuid,
    "respondent_room_id" bigint,
    "submitted_by_user_id" uuid,
    "identity_mode" text DEFAULT 'legacy_anonymous'::text NOT NULL,
    "respondent_identity_confirmed" boolean DEFAULT false NOT NULL,
    "respondent_identity_confirmed_at" timestamp with time zone,
    CONSTRAINT "culture_responses_answered_item_count_check" CHECK (((answered_item_count >= 0) AND (answered_item_count <= 100))),
    CONSTRAINT "culture_responses_answers_check" CHECK ((jsonb_typeof(answers) = 'object'::text)),
    CONSTRAINT "culture_responses_identity_mode_check" CHECK ((identity_mode = ANY (ARRAY['legacy_anonymous'::text, 'anonymous'::text, 'named'::text]))),
    CONSTRAINT "culture_responses_pkey" PRIMARY KEY (response_id),
    CONSTRAINT "culture_responses_response_code_key" UNIQUE (response_code)
);
ALTER TABLE "aureka_patient_safety"."culture_responses" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_patient_safety"."culture_responses" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_patient_safety"."culture_responses" FROM PUBLIC;
CREATE TABLE "aureka_patient_safety"."incidents" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "incident_code" text DEFAULT ((('IKP-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 8))) NOT NULL,
    "incident_date" date,
    "incident_time" time without time zone,
    "unit_name" text DEFAULT ''::text NOT NULL,
    "incident_type" text DEFAULT ''::text NOT NULL,
    "summary" text DEFAULT ''::text NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "form_data" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_by" uuid NOT NULL,
    "submitted_at" timestamp with time zone,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "patient_index_id" uuid,
    "room_id" bigint,
    CONSTRAINT "incidents_form_data_check" CHECK ((jsonb_typeof(form_data) = 'object'::text)),
    CONSTRAINT "incidents_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'submitted'::text, 'under_review'::text, 'investigation'::text, 'closed'::text]))),
    CONSTRAINT "incidents_pkey" PRIMARY KEY (id),
    CONSTRAINT "incidents_incident_code_key" UNIQUE (incident_code)
);
ALTER TABLE "aureka_patient_safety"."incidents" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_patient_safety"."incidents" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_patient_safety"."incidents" FROM PUBLIC;
CREATE TABLE "aureka_patient_safety"."investigations" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "investigation_code" text DEFAULT ((('RCA-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 8))) NOT NULL,
    "incident_id" uuid NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "form_data" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_by" uuid NOT NULL,
    "completed_at" timestamp with time zone,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "investigations_form_data_check" CHECK ((jsonb_typeof(form_data) = 'object'::text)),
    CONSTRAINT "investigations_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'active'::text, 'action_planned'::text, 'closed'::text]))),
    CONSTRAINT "investigations_pkey" PRIMARY KEY (id),
    CONSTRAINT "investigations_incident_id_key" UNIQUE (incident_id),
    CONSTRAINT "investigations_investigation_code_key" UNIQUE (investigation_code)
);
ALTER TABLE "aureka_patient_safety"."investigations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_patient_safety"."investigations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_patient_safety"."investigations" FROM PUBLIC;
CREATE TABLE "aureka_patient_safety"."public_incident_reports" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "link_id" bigint NOT NULL,
    "room_id" bigint NOT NULL,
    "payload" jsonb NOT NULL,
    "status" text DEFAULT 'baru'::text NOT NULL,
    "incident_id" text,
    "processed_by" uuid,
    "processed_at" timestamp with time zone,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "public_incident_reports_status_check" CHECK ((status = ANY (ARRAY['baru'::text, 'diproses'::text, 'diabaikan'::text]))),
    CONSTRAINT "public_incident_reports_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_patient_safety"."public_incident_reports" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_patient_safety"."public_incident_reports" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_patient_safety"."public_incident_reports" FROM PUBLIC;
CREATE TABLE "aureka_patient_safety"."public_report_links" (
    "id" bigint NOT NULL,
    "room_id" bigint NOT NULL,
    "token" text NOT NULL,
    "is_active" boolean DEFAULT true NOT NULL,
    "created_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "public_report_links_token_check" CHECK (((char_length(token) >= 16) AND (char_length(token) <= 64))),
    CONSTRAINT "public_report_links_pkey" PRIMARY KEY (id),
    CONSTRAINT "public_report_links_token_key" UNIQUE (token)
);
ALTER TABLE "aureka_patient_safety"."public_report_links" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_patient_safety"."public_report_links" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_patient_safety"."public_report_links" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- audit_log: audit_log_actor_user_id_fkey FOREIGN KEY (actor_user_id) REFERENCES auth.users(id)
-- culture_responses: culture_responses_respondent_person_id_fkey FOREIGN KEY (respondent_person_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- culture_responses: culture_responses_respondent_room_id_fkey FOREIGN KEY (respondent_room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- culture_responses: culture_responses_submitted_by_user_id_fkey FOREIGN KEY (submitted_by_user_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- incidents.created_by: default auth.uid()
-- incidents: incidents_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- incidents: incidents_patient_index_id_fkey FOREIGN KEY (patient_index_id) REFERENCES aureka_quality.patient_index(patient_id) ON UPDATE CASCADE ON DELETE SET NULL
-- incidents: incidents_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON UPDATE CASCADE ON DELETE RESTRICT
-- investigations.created_by: default auth.uid()
-- investigations: investigations_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- investigations: investigations_incident_id_fkey FOREIGN KEY (incident_id) REFERENCES aureka_patient_safety.incidents(id) ON DELETE RESTRICT
-- public_incident_reports: public_incident_reports_link_id_fkey FOREIGN KEY (link_id) REFERENCES aureka_patient_safety.public_report_links(id)
-- public_incident_reports: public_incident_reports_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- public_report_links.id: default nextval('aureka_patient_safety.public_report_links_id_seq'::regclass)
-- public_report_links.created_by: default auth.uid()
-- public_report_links: public_report_links_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
