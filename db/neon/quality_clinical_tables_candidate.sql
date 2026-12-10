-- Quality clinical: catalog-derived table candidate. No source rows, no runtime access.
-- Apply after canonical storage and relations candidates, before cross-group FK reconciliation.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE aureka_quality."canonical_clinical_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "encounter_id" uuid NOT NULL,
    "source_record_id" uuid NOT NULL,
    "room_id" bigint NOT NULL,
    "kind" text NOT NULL,
    "started_at" timestamp without time zone NOT NULL,
    "ended_at" timestamp without time zone,
    "staff_id" uuid,
    "reference_hash" bytea NOT NULL,
    "status" text DEFAULT 'pending'::text NOT NULL,
    "proposed_by" uuid NOT NULL,
    "proposed_at" timestamp with time zone DEFAULT now() NOT NULL,
    "reviewed_by" uuid,
    "reviewed_at" timestamp with time zone,
    "withdrawn_by" uuid,
    "withdrawn_at" timestamp with time zone,
    CONSTRAINT "canonical_clinical_events_check" CHECK ((((kind = 'visite'::text) AND (ended_at IS NULL) AND (staff_id IS NOT NULL)) OR ((kind <> 'visite'::text) AND (ended_at IS NOT NULL) AND (ended_at >= started_at) AND (staff_id IS NULL)))),
    CONSTRAINT "canonical_clinical_events_check1" CHECK (((reviewed_by IS NULL) OR (reviewed_by <> proposed_by))),
    CONSTRAINT "canonical_clinical_events_kind_check" CHECK ((kind = ANY (ARRAY['visite'::text, 'discharge'::text, 'laboratory'::text, 'radiology'::text, 'pharmacy'::text]))),
    CONSTRAINT "canonical_clinical_events_status_check" CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text, 'withdrawn'::text]))),
    CONSTRAINT "canonical_clinical_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."canonical_clinical_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."canonical_clinical_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."canonical_clinical_events" FROM PUBLIC;
CREATE TABLE aureka_quality."canonical_encounter_links" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "encounter_id" uuid NOT NULL,
    "record_id" uuid NOT NULL,
    "status" text DEFAULT 'pending'::text NOT NULL,
    "proposed_by" uuid NOT NULL,
    "proposed_at" timestamp with time zone DEFAULT now() NOT NULL,
    "reviewed_by" uuid,
    "reviewed_at" timestamp with time zone,
    "withdrawn_by" uuid,
    "withdrawn_at" timestamp with time zone,
    CONSTRAINT "canonical_encounter_links_check" CHECK (((reviewed_by IS NULL) OR (reviewed_by <> proposed_by))),
    CONSTRAINT "canonical_encounter_links_check1" CHECK ((((status = 'pending'::text) AND (reviewed_by IS NULL) AND (reviewed_at IS NULL)) OR ((status <> 'pending'::text) AND (reviewed_by IS NOT NULL) AND (reviewed_at IS NOT NULL)))),
    CONSTRAINT "canonical_encounter_links_check2" CHECK (((status = 'withdrawn'::text) = ((withdrawn_by IS NOT NULL) AND (withdrawn_at IS NOT NULL)))),
    CONSTRAINT "canonical_encounter_links_status_check" CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text, 'withdrawn'::text]))),
    CONSTRAINT "canonical_encounter_links_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."canonical_encounter_links" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."canonical_encounter_links" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."canonical_encounter_links" FROM PUBLIC;
CREATE TABLE aureka_quality."canonical_encounters" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "reference_hash" bytea NOT NULL,
    "patient_id" uuid NOT NULL,
    "admission_day" date NOT NULL,
    "discharge_day" date NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "canonical_encounters_check" CHECK ((discharge_day >= admission_day)),
    CONSTRAINT "canonical_encounters_reference_hash_check" CHECK ((octet_length(reference_hash) = 32)),
    CONSTRAINT "canonical_encounters_pkey" PRIMARY KEY (id),
    CONSTRAINT "canonical_encounters_reference_hash_key" UNIQUE (reference_hash)
);
ALTER TABLE aureka_quality."canonical_encounters" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."canonical_encounters" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."canonical_encounters" FROM PUBLIC;
CREATE TABLE aureka_quality."canonical_unit_transfers" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "encounter_id" uuid NOT NULL,
    "from_record_id" uuid NOT NULL,
    "to_record_id" uuid NOT NULL,
    "from_room_id" bigint NOT NULL,
    "to_room_id" bigint NOT NULL,
    "departed_at" timestamp without time zone NOT NULL,
    "arrived_at" timestamp without time zone NOT NULL,
    "reference_hash" bytea NOT NULL,
    "status" text DEFAULT 'pending'::text NOT NULL,
    "proposed_by" uuid NOT NULL,
    "proposed_at" timestamp with time zone DEFAULT now() NOT NULL,
    "reviewed_by" uuid,
    "reviewed_at" timestamp with time zone,
    "withdrawn_by" uuid,
    "withdrawn_at" timestamp with time zone,
    CONSTRAINT "canonical_unit_transfers_check" CHECK (((from_room_id <> to_room_id) AND (from_record_id <> to_record_id) AND (arrived_at >= departed_at))),
    CONSTRAINT "canonical_unit_transfers_check1" CHECK (((reviewed_by IS NULL) OR (reviewed_by <> proposed_by))),
    CONSTRAINT "canonical_unit_transfers_status_check" CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text, 'withdrawn'::text]))),
    CONSTRAINT "canonical_unit_transfers_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."canonical_unit_transfers" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."canonical_unit_transfers" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."canonical_unit_transfers" FROM PUBLIC;
CREATE TABLE aureka_quality."clinical_death_audits" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "source_record_id" uuid,
    "source_subject_key" text NOT NULL,
    "audit_type" text NOT NULL,
    "review_period" text NOT NULL,
    "episode_snapshot" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "criteria_snapshot" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "review_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "overall_care_score" smallint,
    "care_issue_identified" text,
    "contribution_to_outcome" text,
    "avoidability_score" smallint,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "validated_by" uuid,
    "validated_at" timestamp with time zone,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "patient_index_id" uuid,
    CONSTRAINT "clinical_death_audits_audit_type_check" CHECK ((audit_type = ANY (ARRAY['clinical'::text, 'death'::text]))),
    CONSTRAINT "clinical_death_audits_avoidability_score_check" CHECK (((avoidability_score >= 1) AND (avoidability_score <= 6))),
    CONSTRAINT "clinical_death_audits_care_issue_identified_check" CHECK ((care_issue_identified = ANY (ARRAY['yes'::text, 'no'::text, 'uncertain'::text]))),
    CONSTRAINT "clinical_death_audits_contribution_to_outcome_check" CHECK ((contribution_to_outcome = ANY (ARRAY['yes'::text, 'no'::text, 'uncertain'::text, 'not_applicable'::text]))),
    CONSTRAINT "clinical_death_audits_overall_care_score_check" CHECK (((overall_care_score >= 1) AND (overall_care_score <= 5))),
    CONSTRAINT "clinical_death_audits_review_period_check" CHECK ((review_period ~ '^[0-9]{4}$'::text)),
    CONSTRAINT "clinical_death_audits_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'submitted'::text, 'validated'::text, 'reopened'::text, 'archived'::text]))),
    CONSTRAINT "clinical_death_audits_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."clinical_death_audits" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."clinical_death_audits" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."clinical_death_audits" FROM PUBLIC;
CREATE TABLE aureka_quality."clinical_pathway_audits" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "template_code" text NOT NULL,
    "template_name" text NOT NULL,
    "template_version" integer NOT NULL,
    "template_snapshot" jsonb NOT NULL,
    "patient_name" text NOT NULL,
    "medical_record_no" text DEFAULT ''::text NOT NULL,
    "sex" text DEFAULT ''::text NOT NULL,
    "date_of_birth" date,
    "admission_date" date,
    "discharge_date" date,
    "unit_name" text DEFAULT ''::text NOT NULL,
    "dpjp" text DEFAULT ''::text NOT NULL,
    "clinical_data" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "inclusion_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "answers_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "variations_json" jsonb DEFAULT '{"items": [], "reviewed": false}'::jsonb NOT NULL,
    "calculation_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "validated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "validated_at" timestamp with time zone,
    "selected_items_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "ppa_names" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "additional_phases_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "patient_index_id" uuid,
    "source_quality_record_id" uuid,
    CONSTRAINT "clinical_pathway_audits_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'submitted'::text, 'validated'::text, 'archived'::text]))),
    CONSTRAINT "clinical_pathway_audits_template_version_check" CHECK ((template_version > 0)),
    CONSTRAINT "clinical_pathway_audits_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."clinical_pathway_audits" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."clinical_pathway_audits" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."clinical_pathway_audits" FROM PUBLIC;
CREATE TABLE aureka_quality."clinical_pathway_templates" (
    "code" text NOT NULL,
    "name" text NOT NULL,
    "icd10" text DEFAULT ''::text NOT NULL,
    "status" text DEFAULT 'published'::text NOT NULL,
    "version" integer DEFAULT 1 NOT NULL,
    "template_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "source_filename" text DEFAULT ''::text NOT NULL,
    "created_by" uuid,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "clinical_pathway_templates_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'published'::text, 'retired'::text]))),
    CONSTRAINT "clinical_pathway_templates_version_check" CHECK ((version > 0)),
    CONSTRAINT "clinical_pathway_templates_pkey" PRIMARY KEY (code)
);
ALTER TABLE aureka_quality."clinical_pathway_templates" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."clinical_pathway_templates" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."clinical_pathway_templates" FROM PUBLIC;
CREATE TABLE aureka_quality."diagnosis_split_cache" (
    "document_hash" text NOT NULL,
    "terms" jsonb NOT NULL,
    "cached_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "diagnosis_split_cache_document_hash_check" CHECK ((length(document_hash) = 64)),
    CONSTRAINT "diagnosis_split_cache_terms_check" CHECK ((jsonb_typeof(terms) = 'array'::text)),
    CONSTRAINT "diagnosis_split_cache_pkey" PRIMARY KEY (document_hash)
);
ALTER TABLE aureka_quality."diagnosis_split_cache" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."diagnosis_split_cache" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."diagnosis_split_cache" FROM PUBLIC;
CREATE TABLE aureka_quality."historical_dpjp_evidence" (
    "record_id" uuid NOT NULL,
    "staff_id" uuid NOT NULL,
    "source_key_hash" text NOT NULL,
    "verified_at" timestamp with time zone DEFAULT now() NOT NULL,
    "method" text DEFAULT 'explicit_dpjp_exact_unique_master_v1'::text NOT NULL,
    CONSTRAINT "historical_dpjp_evidence_pkey" PRIMARY KEY (record_id)
);
ALTER TABLE aureka_quality."historical_dpjp_evidence" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."historical_dpjp_evidence" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."historical_dpjp_evidence" FROM PUBLIC;
CREATE TABLE aureka_quality."historical_episode_evidence" (
    "episode_id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "record_id" uuid NOT NULL,
    "patient_id" uuid NOT NULL,
    "admission_day" date NOT NULL,
    "discharge_day" date NOT NULL,
    "verified_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "historical_episode_evidence_check" CHECK ((discharge_day >= admission_day)),
    CONSTRAINT "historical_episode_evidence_pkey" PRIMARY KEY (episode_id),
    CONSTRAINT "historical_episode_evidence_record_id_key" UNIQUE (record_id)
);
ALTER TABLE aureka_quality."historical_episode_evidence" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."historical_episode_evidence" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."historical_episode_evidence" FROM PUBLIC;
CREATE TABLE aureka_quality."igd_consultation_audits" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "profile_year" integer DEFAULT 2026 NOT NULL,
    "source_key" text NOT NULL,
    "source_workbook" text NOT NULL,
    "source_file_sha256" text NOT NULL,
    "source_sheet" text NOT NULL,
    "source_excel_row" integer NOT NULL,
    "source_period_month" smallint NOT NULL,
    "source_excel_no" text,
    "patient_name" text DEFAULT ''::text NOT NULL,
    "medical_record_no" text DEFAULT ''::text NOT NULL,
    "age" text,
    "sex" text,
    "patient_type" text,
    "requesting_doctor" text DEFAULT ''::text NOT NULL,
    "specialist" text DEFAULT ''::text NOT NULL,
    "nurse" text DEFAULT ''::text NOT NULL,
    "registration_at" timestamp without time zone,
    "raw_registration_at" text DEFAULT ''::text NOT NULL,
    "consultation_at" timestamp without time zone,
    "raw_consultation_at" text DEFAULT ''::text NOT NULL,
    "reported_elapsed_minutes" numeric(12,2),
    "raw_reported_elapsed" text DEFAULT ''::text NOT NULL,
    "calculated_elapsed_minutes" numeric(12,2),
    "door_to_decision_source" text DEFAULT ''::text NOT NULL,
    "source_performance_label" text DEFAULT ''::text NOT NULL,
    "source_reason_code" text DEFAULT ''::text NOT NULL,
    "source_reason_other" text DEFAULT ''::text NOT NULL,
    "linked_quality_record_id" uuid,
    "linked_quality_record_source_key" text,
    "match_status" text NOT NULL,
    "match_note" text DEFAULT ''::text NOT NULL,
    "source_warnings" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "source_snapshot" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "entered_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "igd_consultation_audits_match_status_check" CHECK ((match_status = ANY (ARRAY['matched_unique_linked'::text, 'matched_unique_unlinked'::text, 'ambiguous_rm_date'::text, 'date_mismatch'::text, 'rm_not_found'::text, 'missing_mrn'::text, 'missing_date'::text]))),
    CONSTRAINT "igd_consultation_audits_profile_year_check" CHECK ((profile_year = 2026)),
    CONSTRAINT "igd_consultation_audits_source_excel_row_check" CHECK ((source_excel_row > 0)),
    CONSTRAINT "igd_consultation_audits_source_file_sha256_check" CHECK ((source_file_sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT "igd_consultation_audits_source_period_month_check" CHECK (((source_period_month >= 1) AND (source_period_month <= 12))),
    CONSTRAINT "igd_consultation_audits_source_snapshot_check" CHECK ((jsonb_typeof(source_snapshot) = 'object'::text)),
    CONSTRAINT "igd_consultation_audits_source_warnings_check" CHECK ((jsonb_typeof(source_warnings) = 'array'::text)),
    CONSTRAINT "igd_consultation_audits_pkey" PRIMARY KEY (id),
    CONSTRAINT "igd_consultation_audits_source_key_key" UNIQUE (source_key)
);
ALTER TABLE aureka_quality."igd_consultation_audits" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."igd_consultation_audits" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."igd_consultation_audits" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- canonical_clinical_events: canonical_clinical_events_encounter_id_fkey FOREIGN KEY (encounter_id) REFERENCES aureka_quality.canonical_encounters(id) ON DELETE RESTRICT
-- canonical_clinical_events: canonical_clinical_events_proposed_by_fkey FOREIGN KEY (proposed_by) REFERENCES auth.users(id)
-- canonical_clinical_events: canonical_clinical_events_reviewed_by_fkey FOREIGN KEY (reviewed_by) REFERENCES auth.users(id)
-- canonical_clinical_events: canonical_clinical_events_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- canonical_clinical_events: canonical_clinical_events_source_record_id_fkey FOREIGN KEY (source_record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE RESTRICT
-- canonical_clinical_events: canonical_clinical_events_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- canonical_clinical_events: canonical_clinical_events_withdrawn_by_fkey FOREIGN KEY (withdrawn_by) REFERENCES auth.users(id)
-- canonical_encounter_links: canonical_encounter_links_encounter_id_fkey FOREIGN KEY (encounter_id) REFERENCES aureka_quality.canonical_encounters(id) ON DELETE RESTRICT
-- canonical_encounter_links: canonical_encounter_links_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE RESTRICT
-- canonical_unit_transfers: canonical_unit_transfers_encounter_id_fkey FOREIGN KEY (encounter_id) REFERENCES aureka_quality.canonical_encounters(id)
-- canonical_unit_transfers: canonical_unit_transfers_from_record_id_fkey FOREIGN KEY (from_record_id) REFERENCES aureka_quality.quality_records(id)
-- canonical_unit_transfers: canonical_unit_transfers_from_room_id_fkey FOREIGN KEY (from_room_id) REFERENCES master_rooms(id)
-- canonical_unit_transfers: canonical_unit_transfers_proposed_by_fkey FOREIGN KEY (proposed_by) REFERENCES auth.users(id)
-- canonical_unit_transfers: canonical_unit_transfers_reviewed_by_fkey FOREIGN KEY (reviewed_by) REFERENCES auth.users(id)
-- canonical_unit_transfers: canonical_unit_transfers_to_record_id_fkey FOREIGN KEY (to_record_id) REFERENCES aureka_quality.quality_records(id)
-- canonical_unit_transfers: canonical_unit_transfers_to_room_id_fkey FOREIGN KEY (to_room_id) REFERENCES master_rooms(id)
-- canonical_unit_transfers: canonical_unit_transfers_withdrawn_by_fkey FOREIGN KEY (withdrawn_by) REFERENCES auth.users(id)
-- clinical_death_audits.created_by: default auth.uid()
-- clinical_death_audits.updated_by: default auth.uid()
-- clinical_death_audits: clinical_death_audits_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- clinical_death_audits: clinical_death_audits_patient_index_id_fkey FOREIGN KEY (patient_index_id) REFERENCES aureka_quality.patient_index(patient_id) ON UPDATE CASCADE ON DELETE SET NULL
-- clinical_death_audits: clinical_death_audits_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- clinical_death_audits: clinical_death_audits_source_record_id_fkey FOREIGN KEY (source_record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE SET NULL
-- clinical_death_audits: clinical_death_audits_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- clinical_death_audits: clinical_death_audits_validated_by_fkey FOREIGN KEY (validated_by) REFERENCES auth.users(id)
-- clinical_pathway_audits.created_by: default auth.uid()
-- clinical_pathway_audits.updated_by: default auth.uid()
-- clinical_pathway_audits: clinical_pathway_audits_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- clinical_pathway_audits: clinical_pathway_audits_patient_index_id_fkey FOREIGN KEY (patient_index_id) REFERENCES aureka_quality.patient_index(patient_id) ON UPDATE CASCADE ON DELETE SET NULL
-- clinical_pathway_audits: clinical_pathway_audits_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- clinical_pathway_audits: clinical_pathway_audits_source_quality_record_id_fkey FOREIGN KEY (source_quality_record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE SET NULL
-- clinical_pathway_audits: clinical_pathway_audits_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- clinical_pathway_audits: clinical_pathway_audits_validated_by_fkey FOREIGN KEY (validated_by) REFERENCES auth.users(id)
-- clinical_pathway_templates: clinical_pathway_templates_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- clinical_pathway_templates: clinical_pathway_templates_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- historical_dpjp_evidence: historical_dpjp_evidence_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE RESTRICT
-- historical_dpjp_evidence: historical_dpjp_evidence_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- historical_episode_evidence: historical_episode_evidence_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE RESTRICT
-- igd_consultation_audits: igd_consultation_audits_entered_by_fkey FOREIGN KEY (entered_by) REFERENCES auth.users(id)
-- igd_consultation_audits: igd_consultation_audits_linked_quality_record_id_fkey FOREIGN KEY (linked_quality_record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE SET NULL
