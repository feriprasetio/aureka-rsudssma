-- Quality governance: catalog-derived table candidate. No source rows, no runtime access.
-- Apply after canonical storage and relations candidates, before cross-group FK reconciliation.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE aureka_quality."audit_log" (
    "id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
    "actor_id" uuid,
    "action" text NOT NULL,
    "table_name" text NOT NULL,
    "record_id" uuid,
    "before_json" jsonb,
    "after_json" jsonb,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "audit_log_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."audit_log" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."audit_log" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."audit_log" FROM PUBLIC;
CREATE TABLE aureka_quality."indicator_review_links" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "indicator_id" uuid NOT NULL,
    "profile_version" integer NOT NULL,
    "profile_snapshot" jsonb NOT NULL,
    "kind" text NOT NULL,
    "risk_id" uuid,
    "rationale" text NOT NULL,
    "status" text DEFAULT 'pending'::text NOT NULL,
    "proposed_by" uuid NOT NULL,
    "proposed_at" timestamp with time zone DEFAULT now() NOT NULL,
    "reviewed_by" uuid,
    "reviewed_at" timestamp with time zone,
    "withdrawn_by" uuid,
    "withdrawn_at" timestamp with time zone,
    CONSTRAINT "indicator_review_links_check" CHECK ((((kind = 'risk'::text) AND (risk_id IS NOT NULL)) OR ((kind = 'training'::text) AND (risk_id IS NULL)))),
    CONSTRAINT "indicator_review_links_check1" CHECK (((reviewed_by IS NULL) OR (reviewed_by <> proposed_by))),
    CONSTRAINT "indicator_review_links_kind_check" CHECK ((kind = ANY (ARRAY['risk'::text, 'training'::text]))),
    CONSTRAINT "indicator_review_links_rationale_check" CHECK (((length(btrim(rationale)) >= 10) AND (length(btrim(rationale)) <= 2000))),
    CONSTRAINT "indicator_review_links_status_check" CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text, 'withdrawn'::text]))),
    CONSTRAINT "indicator_review_links_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."indicator_review_links" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."indicator_review_links" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."indicator_review_links" FROM PUBLIC;
CREATE TABLE aureka_quality."monthly_report_validations" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "report_year" integer NOT NULL,
    "report_month" smallint NOT NULL,
    "quality_record_count" integer DEFAULT 0 NOT NULL,
    "clinical_pathway_count" integer DEFAULT 0 NOT NULL,
    "clinical_death_count" integer DEFAULT 0 NOT NULL,
    "total_record_count" integer DEFAULT 0 NOT NULL,
    "deadline_date" date NOT NULL,
    "validated_by" uuid NOT NULL,
    "validated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "validated_on_time" boolean NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "monthly_report_validations_clinical_death_count_check" CHECK ((clinical_death_count >= 0)),
    CONSTRAINT "monthly_report_validations_clinical_pathway_count_check" CHECK ((clinical_pathway_count >= 0)),
    CONSTRAINT "monthly_report_validations_quality_record_count_check" CHECK ((quality_record_count >= 0)),
    CONSTRAINT "monthly_report_validations_report_month_check" CHECK (((report_month >= 1) AND (report_month <= 12))),
    CONSTRAINT "monthly_report_validations_report_year_check" CHECK (((report_year >= 2020) AND (report_year <= 2100))),
    CONSTRAINT "monthly_report_validations_total_record_count_check" CHECK ((total_record_count >= 0)),
    CONSTRAINT "monthly_report_validations_pkey" PRIMARY KEY (id),
    CONSTRAINT "monthly_report_validations_room_id_report_year_report_month_key" UNIQUE (room_id, report_year, report_month)
);
ALTER TABLE aureka_quality."monthly_report_validations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."monthly_report_validations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."monthly_report_validations" FROM PUBLIC;
CREATE TABLE aureka_quality."nara_clinical_access_audit" (
    "id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
    "user_id" uuid NOT NULL,
    "role_code" text NOT NULL,
    "data_year" integer NOT NULL,
    "room_scope" bigint,
    "source_basis" text NOT NULL,
    "patient_count" bigint DEFAULT 0 NOT NULL,
    "episode_count" bigint DEFAULT 0 NOT NULL,
    "diagnosis_group_count" integer DEFAULT 0 NOT NULL,
    "suppressed_group_count" integer DEFAULT 0 NOT NULL,
    "accessed_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "nara_clinical_access_audit_source_basis_check" CHECK ((source_basis = ANY (ARRAY['episode_records'::text, 'patient_index_latest_diagnosis'::text, 'no_clinical_data'::text]))),
    CONSTRAINT "nara_clinical_access_audit_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."nara_clinical_access_audit" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."nara_clinical_access_audit" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."nara_clinical_access_audit" FROM PUBLIC;
CREATE TABLE aureka_quality."nara_icd10_dictionary" (
    "diagnosis_key" text NOT NULL,
    "diagnosis_label" text NOT NULL,
    "icd10_code" text,
    "icd10_title" text,
    "code_set" text DEFAULT 'WHO ICD-10 2019'::text NOT NULL,
    "mapping_status" text DEFAULT 'proposed'::text NOT NULL,
    "validation_reference" text,
    "review_note" text,
    "created_by" uuid,
    "updated_by" uuid,
    "validated_by" uuid,
    "validated_at" timestamp with time zone,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "nara_icd10_dictionary_check" CHECK (((mapping_status <> 'validated'::text) OR ((icd10_code IS NOT NULL) AND (NULLIF(TRIM(BOTH FROM icd10_title), ''::text) IS NOT NULL) AND (NULLIF(TRIM(BOTH FROM validation_reference), ''::text) IS NOT NULL) AND (validated_by IS NOT NULL) AND (validated_at IS NOT NULL)))),
    CONSTRAINT "nara_icd10_dictionary_icd10_code_check" CHECK (((icd10_code IS NULL) OR (icd10_code ~ '^[A-Z][0-9]{2}(\.[0-9A-Z]{1,4})?$'::text))),
    CONSTRAINT "nara_icd10_dictionary_mapping_status_check" CHECK ((mapping_status = ANY (ARRAY['proposed'::text, 'validated'::text, 'rejected'::text]))),
    CONSTRAINT "nara_icd10_dictionary_pkey" PRIMARY KEY (diagnosis_key)
);
ALTER TABLE aureka_quality."nara_icd10_dictionary" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."nara_icd10_dictionary" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."nara_icd10_dictionary" FROM PUBLIC;
CREATE TABLE aureka_quality."patient_record_access_audit" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "patient_index_id" uuid NOT NULL,
    "user_id" uuid NOT NULL,
    "purpose" text NOT NULL,
    "accessed_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "patient_record_access_audit_purpose_check" CHECK (((length(TRIM(BOTH FROM purpose)) >= 8) AND (length(TRIM(BOTH FROM purpose)) <= 500))),
    CONSTRAINT "patient_record_access_audit_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."patient_record_access_audit" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."patient_record_access_audit" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."patient_record_access_audit" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_monthly_reviews" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "review_year" integer NOT NULL,
    "review_month" integer NOT NULL,
    "reviewed_by" uuid NOT NULL,
    "reviewed_at" timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    "quality_record_count" integer DEFAULT 0 NOT NULL,
    "clinical_pathway_count" integer DEFAULT 0 NOT NULL,
    "clinical_death_count" integer DEFAULT 0 NOT NULL,
    "latest_source_updated_at" timestamp with time zone,
    CONSTRAINT "quality_monthly_reviews_clinical_death_count_check" CHECK ((clinical_death_count >= 0)),
    CONSTRAINT "quality_monthly_reviews_clinical_pathway_count_check" CHECK ((clinical_pathway_count >= 0)),
    CONSTRAINT "quality_monthly_reviews_quality_record_count_check" CHECK ((quality_record_count >= 0)),
    CONSTRAINT "quality_monthly_reviews_review_month_check" CHECK (((review_month >= 1) AND (review_month <= 12))),
    CONSTRAINT "quality_monthly_reviews_review_year_check" CHECK (((review_year >= 2020) AND (review_year <= 2100))),
    CONSTRAINT "quality_monthly_reviews_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_monthly_reviews_room_id_review_year_review_month_key" UNIQUE (room_id, review_year, review_month)
);
ALTER TABLE aureka_quality."quality_monthly_reviews" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_monthly_reviews" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_monthly_reviews" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_reconciliation_audit" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "indicator_id" uuid,
    "record_id" uuid,
    "response_id" uuid,
    "action_type" text NOT NULL,
    "issue_key" text,
    "source_label" text,
    "source_code" text,
    "target_label" text,
    "target_code" smallint,
    "decision_note" text NOT NULL,
    "before_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "after_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "actor_id" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "system_actor" text,
    CONSTRAINT "quality_reconciliation_audit_action_type_check" CHECK ((action_type = ANY (ARRAY['response_auto_mapped'::text, 'response_manually_mapped'::text, 'warning_accepted_derived_value'::text, 'warning_marked_source_correction'::text, 'warning_accepted_existing_data'::text, 'response_deleted'::text]))),
    CONSTRAINT "quality_reconciliation_audit_target_code_check" CHECK (((target_code IS NULL) OR ((target_code >= 1) AND (target_code <= 3)))),
    CONSTRAINT "reconciliation_audit_actor_required" CHECK ((((actor_id IS NOT NULL) AND (system_actor IS NULL)) OR ((actor_id IS NULL) AND (NULLIF(btrim(system_actor), ''::text) IS NOT NULL)))),
    CONSTRAINT "quality_reconciliation_audit_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_reconciliation_audit" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_reconciliation_audit" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_reconciliation_audit" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_reconciliation_warning_reviews" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "record_id" uuid NOT NULL,
    "warning_hash" text NOT NULL,
    "warning_text" text NOT NULL,
    "review_state" text NOT NULL,
    "action_type" text NOT NULL,
    "decision_note" text NOT NULL,
    "reviewed_by" uuid,
    "reviewed_at" timestamp with time zone DEFAULT now() NOT NULL,
    "system_actor" text,
    CONSTRAINT "quality_reconciliation_warning_reviews_action_type_check" CHECK ((action_type = ANY (ARRAY['accept_derived_value'::text, 'needs_source_correction'::text, 'accept_verified_existing_data'::text]))),
    CONSTRAINT "quality_reconciliation_warning_reviews_review_state_check" CHECK ((review_state = ANY (ARRAY['resolved'::text, 'needs_source_correction'::text]))),
    CONSTRAINT "reconciliation_warning_actor_required" CHECK ((((reviewed_by IS NOT NULL) AND (system_actor IS NULL)) OR ((reviewed_by IS NULL) AND (NULLIF(btrim(system_actor), ''::text) IS NOT NULL)))),
    CONSTRAINT "quality_reconciliation_warning_reviews_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_reconciliation_warning_revie_record_id_warning_hash_key" UNIQUE (record_id, warning_hash)
);
ALTER TABLE aureka_quality."quality_reconciliation_warning_reviews" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_reconciliation_warning_reviews" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_reconciliation_warning_reviews" FROM PUBLIC;
CREATE TABLE aureka_quality."spo_reference_history" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "sop_id" uuid NOT NULL,
    "target_kind" text NOT NULL,
    "target_id" uuid NOT NULL,
    "snapshot" jsonb NOT NULL,
    "status_at_link" text NOT NULL,
    "linked_by" uuid NOT NULL,
    "linked_at" timestamp with time zone DEFAULT now() NOT NULL,
    "withdrawn_by" uuid,
    "withdrawn_at" timestamp with time zone,
    CONSTRAINT "spo_reference_history_target_kind_check" CHECK ((target_kind = ANY (ARRAY['indicator'::text, 'pathway'::text, 'fmea'::text, 'education'::text, 'clinical_audit'::text, 'action'::text]))),
    CONSTRAINT "spo_reference_history_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."spo_reference_history" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."spo_reference_history" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."spo_reference_history" FROM PUBLIC;
CREATE TABLE aureka_quality."staff_entity_attributions" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "entity_type" text NOT NULL,
    "entity_id" uuid NOT NULL,
    "staff_id" uuid NOT NULL,
    "field_key" text NOT NULL,
    "attribution_type" text NOT NULL,
    "created_by" uuid,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "staff_entity_attributions_attribution_type_check" CHECK ((attribution_type = ANY (ARRAY['reporter'::text, 'involved_person'::text, 'responsible_provider'::text, 'evaluator'::text, 'other'::text]))),
    CONSTRAINT "staff_entity_attributions_entity_type_check" CHECK ((entity_type = ANY (ARRAY['patient_safety_incident'::text, 'patient_safety_investigation'::text, 'clinical_pathway_audit'::text, 'clinical_death_audit'::text]))),
    CONSTRAINT "staff_entity_attributions_pkey" PRIMARY KEY (id),
    CONSTRAINT "staff_entity_attributions_entity_type_entity_id_field_key_s_key" UNIQUE (entity_type, entity_id, field_key, staff_id)
);
ALTER TABLE aureka_quality."staff_entity_attributions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."staff_entity_attributions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."staff_entity_attributions" FROM PUBLIC;
CREATE TABLE aureka_quality."staff_team_assignment_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "assignment_id" uuid NOT NULL,
    "staff_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "from_room_id" bigint,
    "to_room_id" bigint,
    "from_status" text,
    "to_status" text NOT NULL,
    "actor_id" uuid,
    "note" text DEFAULT ''::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "staff_team_assignment_events_event_type_check" CHECK ((event_type = ANY (ARRAY['assigned'::text, 'released'::text, 'reassigned'::text, 'assignment_updated'::text]))),
    CONSTRAINT "staff_team_assignment_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."staff_team_assignment_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."staff_team_assignment_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."staff_team_assignment_events" FROM PUBLIC;
CREATE TABLE aureka_quality."staff_team_assignments" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "staff_id" uuid NOT NULL,
    "room_id" bigint NOT NULL,
    "assigned_user_id" uuid NOT NULL,
    "assigned_by" uuid NOT NULL,
    "assignment_status" text DEFAULT 'active'::text NOT NULL,
    "is_locked" boolean DEFAULT true NOT NULL,
    "assigned_at" timestamp with time zone DEFAULT now() NOT NULL,
    "released_at" timestamp with time zone,
    "released_by" uuid,
    "release_note" text DEFAULT ''::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "staff_team_assignments_assignment_status_check" CHECK ((assignment_status = ANY (ARRAY['active'::text, 'released'::text]))),
    CONSTRAINT "staff_team_assignments_check" CHECK ((((assignment_status = 'active'::text) AND (is_locked = true) AND (released_at IS NULL)) OR ((assignment_status = 'released'::text) AND (is_locked = false) AND (released_at IS NOT NULL)))),
    CONSTRAINT "staff_team_assignments_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."staff_team_assignments" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."staff_team_assignments" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."staff_team_assignments" FROM PUBLIC;
CREATE TABLE aureka_quality."standard_operating_procedures" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "title" text NOT NULL,
    "document_number" text,
    "revision_number" text DEFAULT '00'::text NOT NULL,
    "page_count" integer,
    "issue_date" date,
    "approval_title" text,
    "approval_name" text,
    "approval_identifier" text,
    "understanding" text DEFAULT ''::text NOT NULL,
    "purpose" text DEFAULT ''::text NOT NULL,
    "policy" text DEFAULT ''::text NOT NULL,
    "procedure_steps" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "related_units" text[] DEFAULT '{}'::text[] NOT NULL,
    "flowchart" jsonb,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "source_file_name" text,
    "source_file_mime_type" text,
    "source_file_size_bytes" bigint,
    "source_storage_path" text,
    "source_sha256" text,
    "analysis_engine" text,
    "analysis_confidence" jsonb,
    "analysis_notes" text[] DEFAULT '{}'::text[] NOT NULL,
    "review_notes" text,
    "created_by" uuid,
    "updated_by" uuid,
    "approved_by" uuid,
    "approved_at" timestamp with time zone,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "standard_operating_procedures_analysis_confidence_check" CHECK (((analysis_confidence IS NULL) OR (jsonb_typeof(analysis_confidence) = 'object'::text))),
    CONSTRAINT "standard_operating_procedures_check" CHECK ((((source_storage_path IS NULL) AND (source_file_name IS NULL) AND (source_file_mime_type IS NULL) AND (source_file_size_bytes IS NULL)) OR ((source_storage_path IS NOT NULL) AND (source_file_name IS NOT NULL) AND (source_file_mime_type IS NOT NULL) AND (source_file_size_bytes IS NOT NULL)))),
    CONSTRAINT "standard_operating_procedures_flowchart_check" CHECK (((flowchart IS NULL) OR (jsonb_typeof(flowchart) = 'object'::text))),
    CONSTRAINT "standard_operating_procedures_page_count_check" CHECK (((page_count IS NULL) OR (page_count > 0))),
    CONSTRAINT "standard_operating_procedures_procedure_steps_check" CHECK ((jsonb_typeof(procedure_steps) = 'array'::text)),
    CONSTRAINT "standard_operating_procedures_source_file_mime_type_check" CHECK (((source_file_mime_type IS NULL) OR (source_file_mime_type = ANY (ARRAY['application/pdf'::text, 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'::text])))),
    CONSTRAINT "standard_operating_procedures_source_file_size_bytes_check" CHECK (((source_file_size_bytes IS NULL) OR ((source_file_size_bytes >= 1) AND (source_file_size_bytes <= 15728640)))),
    CONSTRAINT "standard_operating_procedures_source_sha256_check" CHECK (((source_sha256 IS NULL) OR (source_sha256 ~ '^[0-9a-f]{64}$'::text))),
    CONSTRAINT "standard_operating_procedures_source_storage_path_check" CHECK (((source_storage_path IS NULL) OR (source_storage_path ~~ 'spo/%'::text))),
    CONSTRAINT "standard_operating_procedures_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'pending_review'::text, 'approved'::text, 'archived'::text]))),
    CONSTRAINT "standard_operating_procedures_title_check" CHECK (((char_length(btrim(title)) >= 2) AND (char_length(btrim(title)) <= 300))),
    CONSTRAINT "standard_operating_procedures_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."standard_operating_procedures" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."standard_operating_procedures" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."standard_operating_procedures" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- audit_log: audit_log_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- indicator_review_links: indicator_review_links_indicator_id_fkey FOREIGN KEY (indicator_id) REFERENCES aureka_quality.indicator_profiles(id) ON DELETE RESTRICT
-- indicator_review_links: indicator_review_links_proposed_by_fkey FOREIGN KEY (proposed_by) REFERENCES auth.users(id)
-- indicator_review_links: indicator_review_links_reviewed_by_fkey FOREIGN KEY (reviewed_by) REFERENCES auth.users(id)
-- indicator_review_links: indicator_review_links_risk_id_fkey FOREIGN KEY (risk_id) REFERENCES aureka_risk.risk_register(id) ON DELETE RESTRICT
-- indicator_review_links: indicator_review_links_withdrawn_by_fkey FOREIGN KEY (withdrawn_by) REFERENCES auth.users(id)
-- monthly_report_validations: monthly_report_validations_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- monthly_report_validations: monthly_report_validations_validated_by_fkey FOREIGN KEY (validated_by) REFERENCES auth.users(id) ON DELETE RESTRICT
-- nara_clinical_access_audit: nara_clinical_access_audit_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id)
-- nara_icd10_dictionary: nara_icd10_dictionary_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- nara_icd10_dictionary: nara_icd10_dictionary_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- nara_icd10_dictionary: nara_icd10_dictionary_validated_by_fkey FOREIGN KEY (validated_by) REFERENCES auth.users(id)
-- patient_record_access_audit: patient_record_access_audit_patient_index_id_fkey FOREIGN KEY (patient_index_id) REFERENCES aureka_quality.patient_index(patient_id) ON DELETE RESTRICT
-- patient_record_access_audit: patient_record_access_audit_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- quality_monthly_reviews: quality_monthly_reviews_reviewed_by_fkey FOREIGN KEY (reviewed_by) REFERENCES auth.users(id)
-- quality_monthly_reviews: quality_monthly_reviews_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- quality_reconciliation_audit: quality_reconciliation_audit_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- quality_reconciliation_audit: quality_reconciliation_audit_indicator_id_fkey FOREIGN KEY (indicator_id) REFERENCES aureka_quality.indicator_profiles(id) ON DELETE SET NULL
-- quality_reconciliation_audit: quality_reconciliation_audit_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE SET NULL
-- quality_reconciliation_audit: quality_reconciliation_audit_response_id_fkey FOREIGN KEY (response_id) REFERENCES aureka_quality.quality_record_responses(id) ON DELETE SET NULL
-- quality_reconciliation_audit: quality_reconciliation_audit_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- quality_reconciliation_warning_reviews: quality_reconciliation_warning_reviews_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE CASCADE
-- quality_reconciliation_warning_reviews: quality_reconciliation_warning_reviews_reviewed_by_fkey FOREIGN KEY (reviewed_by) REFERENCES auth.users(id)
-- quality_reconciliation_warning_reviews: quality_reconciliation_warning_reviews_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- spo_reference_history: spo_reference_history_linked_by_fkey FOREIGN KEY (linked_by) REFERENCES auth.users(id)
-- spo_reference_history: spo_reference_history_sop_id_fkey FOREIGN KEY (sop_id) REFERENCES aureka_quality.standard_operating_procedures(id) ON DELETE RESTRICT
-- spo_reference_history: spo_reference_history_withdrawn_by_fkey FOREIGN KEY (withdrawn_by) REFERENCES auth.users(id)
-- staff_entity_attributions: staff_entity_attributions_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- staff_entity_attributions: staff_entity_attributions_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- staff_entity_attributions: staff_entity_attributions_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- staff_team_assignment_events: staff_team_assignment_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id) ON DELETE SET NULL
-- staff_team_assignment_events: staff_team_assignment_events_assignment_id_fkey FOREIGN KEY (assignment_id) REFERENCES aureka_quality.staff_team_assignments(id) ON DELETE RESTRICT
-- staff_team_assignment_events: staff_team_assignment_events_from_room_id_fkey FOREIGN KEY (from_room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- staff_team_assignment_events: staff_team_assignment_events_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- staff_team_assignment_events: staff_team_assignment_events_to_room_id_fkey FOREIGN KEY (to_room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- staff_team_assignments: staff_team_assignments_assigned_by_fkey FOREIGN KEY (assigned_by) REFERENCES auth.users(id) ON DELETE RESTRICT
-- staff_team_assignments: staff_team_assignments_assigned_user_id_fkey FOREIGN KEY (assigned_user_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- staff_team_assignments: staff_team_assignments_released_by_fkey FOREIGN KEY (released_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- staff_team_assignments: staff_team_assignments_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- staff_team_assignments: staff_team_assignments_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- standard_operating_procedures: standard_operating_procedures_approved_by_fkey FOREIGN KEY (approved_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- standard_operating_procedures: standard_operating_procedures_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- standard_operating_procedures: standard_operating_procedures_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id) ON DELETE SET NULL
