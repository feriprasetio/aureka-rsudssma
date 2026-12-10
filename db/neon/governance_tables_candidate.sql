-- aureka_governance governance: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE SCHEMA IF NOT EXISTS "aureka_governance";
REVOKE ALL ON SCHEMA "aureka_governance" FROM PUBLIC;
CREATE TABLE "aureka_governance"."action_evaluations" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "action_id" uuid NOT NULL,
    "result" text NOT NULL,
    "decision" text NOT NULL,
    "note" text NOT NULL,
    "evidence_url" text,
    "evaluator_user_id" uuid,
    "evaluator_name" text,
    "evaluated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "action_evaluations_decision_check" CHECK ((decision = ANY (ARRAY['ditutup'::text, 'dilanjutkan'::text]))),
    CONSTRAINT "action_evaluations_note_check" CHECK ((length(TRIM(BOTH FROM note)) >= 10)),
    CONSTRAINT "action_evaluations_result_check" CHECK ((result = ANY (ARRAY['efektif'::text, 'sebagian'::text, 'tidak_efektif'::text]))),
    CONSTRAINT "action_evaluations_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."action_evaluations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."action_evaluations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."action_evaluations" FROM PUBLIC;
CREATE TABLE "aureka_governance"."action_source_links" (
    "action_id" uuid NOT NULL,
    "source_kind" text NOT NULL,
    "source_id" uuid NOT NULL,
    "linked_at" timestamp with time zone DEFAULT now() NOT NULL,
    "linked_by" uuid NOT NULL,
    "unlinked_at" timestamp with time zone,
    "unlinked_by" uuid,
    CONSTRAINT "action_source_links_source_kind_check" CHECK ((source_kind = ANY (ARRAY['indicator'::text, 'incident'::text, 'investigation'::text, 'risk'::text, 'fmea'::text, 'mitigation'::text, 'pathway'::text, 'clinical_audit'::text, 'priority'::text, 'annual_activity'::text, 'meeting'::text, 'education'::text, 'sop'::text]))),
    CONSTRAINT "action_source_links_pkey" PRIMARY KEY (action_id, source_kind, source_id)
);
ALTER TABLE "aureka_governance"."action_source_links" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."action_source_links" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."action_source_links" FROM PUBLIC;
CREATE TABLE "aureka_governance"."actions" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "recommendation_id" uuid,
    "parent_action_id" uuid,
    "title" text NOT NULL,
    "description" text DEFAULT ''::text NOT NULL,
    "responsible_level" text NOT NULL,
    "assigned_to_name" text,
    "assigned_room_id" bigint,
    "due_date" date,
    "expected_output" text DEFAULT ''::text NOT NULL,
    "status" text DEFAULT 'terbuka'::text NOT NULL,
    "progress_note" text DEFAULT ''::text NOT NULL,
    "evidence_url" text,
    "created_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "improvement_method" text DEFAULT 'PDSA'::text NOT NULL,
    "cycle_plan" text DEFAULT ''::text NOT NULL,
    "cycle_do" text DEFAULT ''::text NOT NULL,
    "cycle_study_check" text DEFAULT ''::text NOT NULL,
    "cycle_act" text DEFAULT ''::text NOT NULL,
    CONSTRAINT "actions_improvement_method_check" CHECK ((improvement_method = ANY (ARRAY['PDSA'::text, 'PDCA'::text]))),
    CONSTRAINT "actions_responsible_level_check" CHECK ((responsible_level = ANY (ARRAY['DEWAN_PENGAWAS'::text, 'DIREKTUR'::text, 'KABID'::text, 'UNIT'::text]))),
    CONSTRAINT "actions_status_check" CHECK ((status = ANY (ARRAY['terbuka'::text, 'berjalan'::text, 'selesai'::text, 'terverifikasi'::text, 'dibatalkan'::text]))),
    CONSTRAINT "actions_title_check" CHECK ((length(TRIM(BOTH FROM title)) >= 5)),
    CONSTRAINT "actions_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."actions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."actions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."actions" FROM PUBLIC;
CREATE TABLE "aureka_governance"."annual_priority_areas" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "program_year" integer NOT NULL,
    "code" text,
    "title" text NOT NULL,
    "problem_statement" text NOT NULL,
    "rationale" text DEFAULT ''::text NOT NULL,
    "target_outcome" text DEFAULT ''::text NOT NULL,
    "priority" text DEFAULT 'tinggi'::text NOT NULL,
    "owner_room_id" bigint,
    "responsible_person" text DEFAULT ''::text NOT NULL,
    "due_date" date,
    "status" text DEFAULT 'aktif'::text NOT NULL,
    "created_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "annual_priority_areas_priority_check" CHECK ((priority = ANY (ARRAY['tinggi'::text, 'sedang'::text, 'rendah'::text]))),
    CONSTRAINT "annual_priority_areas_problem_statement_check" CHECK ((length(TRIM(BOTH FROM problem_statement)) >= 10)),
    CONSTRAINT "annual_priority_areas_program_year_check" CHECK (((program_year >= 2024) AND (program_year <= 2200))),
    CONSTRAINT "annual_priority_areas_status_check" CHECK ((status = ANY (ARRAY['aktif'::text, 'berjalan'::text, 'tercapai'::text, 'ditunda'::text, 'dibatalkan'::text]))),
    CONSTRAINT "annual_priority_areas_title_check" CHECK ((length(TRIM(BOTH FROM title)) >= 5)),
    CONSTRAINT "annual_priority_areas_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."annual_priority_areas" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."annual_priority_areas" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."annual_priority_areas" FROM PUBLIC;
CREATE TABLE "aureka_governance"."annual_program_activities" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "program_year" integer NOT NULL,
    "title" text NOT NULL,
    "description" text DEFAULT ''::text NOT NULL,
    "expected_output" text DEFAULT ''::text NOT NULL,
    "owner_room_id" bigint,
    "responsible_person" text DEFAULT ''::text NOT NULL,
    "start_date" date NOT NULL,
    "end_date" date NOT NULL,
    "status" text DEFAULT 'planned'::text NOT NULL,
    "progress_percent" integer DEFAULT 0 NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "annual_program_activities_date_order" CHECK ((end_date >= start_date)),
    CONSTRAINT "annual_program_activities_progress_percent_check" CHECK (((progress_percent >= 0) AND (progress_percent <= 100))),
    CONSTRAINT "annual_program_activities_status_check" CHECK ((status = ANY (ARRAY['planned'::text, 'in_progress'::text, 'completed'::text, 'on_hold'::text, 'cancelled'::text]))),
    CONSTRAINT "annual_program_activities_year_check" CHECK (((program_year >= 2020) AND (program_year <= 2200))),
    CONSTRAINT "annual_program_activities_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."annual_program_activities" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."annual_program_activities" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."annual_program_activities" FROM PUBLIC;
CREATE TABLE "aureka_governance"."audit_log" (
    "id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
    "actor_user_id" uuid,
    "actor_name" text,
    "actor_role" text,
    "action" text NOT NULL,
    "object_type" text NOT NULL,
    "object_id" text,
    "detail" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "audit_log_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."audit_log" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."audit_log" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."audit_log" FROM PUBLIC;
CREATE TABLE "aureka_governance"."indicator_proposal_events" (
    "id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
    "proposal_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "actor_user_id" uuid,
    "actor_name" text,
    "actor_role" text,
    "note" text DEFAULT ''::text NOT NULL,
    "detail" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "indicator_proposal_events_event_type_check" CHECK ((event_type = ANY (ARRAY['diajukan'::text, 'diperbarui'::text, 'disetujui'::text, 'perlu_revisi'::text, 'ditolak'::text, 'diaktifkan'::text]))),
    CONSTRAINT "indicator_proposal_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."indicator_proposal_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."indicator_proposal_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."indicator_proposal_events" FROM PUBLIC;
CREATE TABLE "aureka_governance"."indicator_proposals" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "proposed_code" text,
    "title" text NOT NULL,
    "indicator_type" text NOT NULL,
    "category" text DEFAULT ''::text NOT NULL,
    "rationale" text NOT NULL,
    "unit_of_measure" text NOT NULL,
    "target_text" text DEFAULT ''::text NOT NULL,
    "target_operator" text DEFAULT '>='::text NOT NULL,
    "target_value" numeric,
    "numerator_definition" text NOT NULL,
    "denominator_definition" text NOT NULL,
    "measurement_grain" text NOT NULL,
    "indicator_direction" text NOT NULL,
    "measurement_type" text NOT NULL,
    "status" text DEFAULT 'diajukan'::text NOT NULL,
    "submitted_by" uuid NOT NULL,
    "submitter_name" text NOT NULL,
    "submitted_at" timestamp with time zone DEFAULT now() NOT NULL,
    "reviewed_by" uuid,
    "reviewer_name" text,
    "review_note" text DEFAULT ''::text NOT NULL,
    "reviewed_at" timestamp with time zone,
    "activated_by" uuid,
    "activated_at" timestamp with time zone,
    "activated_profile_id" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "indicator_proposals_indicator_direction_check" CHECK ((indicator_direction = ANY (ARRAY['positive'::text, 'negative'::text]))),
    CONSTRAINT "indicator_proposals_measurement_grain_check" CHECK ((measurement_grain = ANY (ARRAY['patient_episode'::text, 'provider_day'::text, 'daily_metric'::text, 'event'::text, 'activity'::text, 'aggregate'::text]))),
    CONSTRAINT "indicator_proposals_measurement_type_check" CHECK ((measurement_type = ANY (ARRAY['ratio'::text, 'compliance'::text, 'visit'::text, 'door'::text, 'minutes'::text, 'numeric'::text, 'occurrence'::text]))),
    CONSTRAINT "indicator_proposals_profile_year_check" CHECK (((profile_year >= 2024) AND (profile_year <= 2200))),
    CONSTRAINT "indicator_proposals_proposed_code_check" CHECK (((proposed_code IS NULL) OR (length(TRIM(BOTH FROM proposed_code)) <= 40))),
    CONSTRAINT "indicator_proposals_rationale_check" CHECK ((length(TRIM(BOTH FROM rationale)) >= 20)),
    CONSTRAINT "indicator_proposals_status_check" CHECK ((status = ANY (ARRAY['diajukan'::text, 'perlu_revisi'::text, 'disetujui'::text, 'ditolak'::text, 'aktif'::text]))),
    CONSTRAINT "indicator_proposals_target_operator_check" CHECK ((target_operator = ANY (ARRAY['>='::text, '<='::text, '='::text, '>'::text, '<'::text]))),
    CONSTRAINT "indicator_proposals_title_check" CHECK ((length(TRIM(BOTH FROM title)) >= 5)),
    CONSTRAINT "indicator_proposals_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_governance"."indicator_proposals" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."indicator_proposals" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."indicator_proposals" FROM PUBLIC;
CREATE TABLE "aureka_governance"."permissions" (
    "code" text NOT NULL,
    "label" text NOT NULL,
    "sensitive" boolean DEFAULT false NOT NULL,
    CONSTRAINT "permissions_pkey" PRIMARY KEY (code)
);
ALTER TABLE "aureka_governance"."permissions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."permissions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."permissions" FROM PUBLIC;
CREATE TABLE "aureka_governance"."recommendations" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "code" text,
    "source" text DEFAULT 'ketua_pmkp'::text NOT NULL,
    "title" text NOT NULL,
    "description" text DEFAULT ''::text NOT NULL,
    "priority" text DEFAULT 'sedang'::text NOT NULL,
    "program_year" integer DEFAULT (EXTRACT(year FROM now()))::integer NOT NULL,
    "given_by_name" text,
    "given_at" date DEFAULT CURRENT_DATE NOT NULL,
    "status" text DEFAULT 'aktif'::text NOT NULL,
    "created_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "issued_by_level" text DEFAULT 'KETUA_PMKP'::text NOT NULL,
    CONSTRAINT "recommendations_issued_by_level_check" CHECK ((issued_by_level = ANY (ARRAY['DEWAN_PENGAWAS'::text, 'DIREKTUR'::text, 'KETUA_PMKP'::text, 'KABID'::text]))),
    CONSTRAINT "recommendations_priority_check" CHECK ((priority = ANY (ARRAY['tinggi'::text, 'sedang'::text, 'rendah'::text]))),
    CONSTRAINT "recommendations_source_check" CHECK ((source = ANY (ARRAY['ketua_pmkp'::text, 'audit'::text, 'risiko'::text, 'insiden'::text, 'program'::text, 'lainnya'::text]))),
    CONSTRAINT "recommendations_status_check" CHECK ((status = ANY (ARRAY['aktif'::text, 'selesai'::text, 'dibatalkan'::text]))),
    CONSTRAINT "recommendations_title_check" CHECK ((length(TRIM(BOTH FROM title)) >= 5)),
    CONSTRAINT "recommendations_pkey" PRIMARY KEY (id),
    CONSTRAINT "recommendations_code_key" UNIQUE (code)
);
ALTER TABLE "aureka_governance"."recommendations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."recommendations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."recommendations" FROM PUBLIC;
CREATE TABLE "aureka_governance"."role_permissions" (
    "role_code" text NOT NULL,
    "permission" text NOT NULL,
    "granted" boolean DEFAULT false NOT NULL,
    "updated_by" uuid,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "role_permissions_pkey" PRIMARY KEY (role_code, permission)
);
ALTER TABLE "aureka_governance"."role_permissions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."role_permissions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."role_permissions" FROM PUBLIC;
CREATE TABLE "aureka_governance"."source_action_requests" (
    "actor_id" uuid NOT NULL,
    "request_id" uuid NOT NULL,
    "source_kind" text NOT NULL,
    "source_id" uuid NOT NULL,
    "request_digest" text NOT NULL,
    "action_id" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "source_action_requests_request_digest_check" CHECK ((request_digest ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT "source_action_requests_pkey" PRIMARY KEY (actor_id, request_id)
);
ALTER TABLE "aureka_governance"."source_action_requests" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."source_action_requests" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."source_action_requests" FROM PUBLIC;
CREATE TABLE "aureka_governance"."system_settings" (
    "key" text NOT NULL,
    "value" jsonb NOT NULL,
    "label" text NOT NULL,
    "description" text DEFAULT ''::text NOT NULL,
    "updated_by" uuid,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "system_settings_pkey" PRIMARY KEY (key)
);
ALTER TABLE "aureka_governance"."system_settings" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_governance"."system_settings" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_governance"."system_settings" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- action_evaluations.evaluator_user_id: default auth.uid()
-- action_evaluations: action_evaluations_action_id_fkey FOREIGN KEY (action_id) REFERENCES aureka_governance.actions(id) ON DELETE RESTRICT
-- action_source_links: action_source_links_action_id_fkey FOREIGN KEY (action_id) REFERENCES aureka_governance.actions(id) ON DELETE RESTRICT
-- actions.created_by: default auth.uid()
-- actions: actions_assigned_room_id_fkey FOREIGN KEY (assigned_room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- actions: actions_parent_action_id_fkey FOREIGN KEY (parent_action_id) REFERENCES aureka_governance.actions(id) ON DELETE RESTRICT
-- actions: actions_recommendation_id_fkey FOREIGN KEY (recommendation_id) REFERENCES aureka_governance.recommendations(id) ON DELETE RESTRICT
-- annual_priority_areas.created_by: default auth.uid()
-- annual_priority_areas: annual_priority_areas_owner_room_id_fkey FOREIGN KEY (owner_room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- annual_program_activities.created_by: default auth.uid()
-- annual_program_activities: annual_program_activities_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- annual_program_activities: annual_program_activities_owner_room_id_fkey FOREIGN KEY (owner_room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- annual_program_activities: annual_program_activities_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- indicator_proposal_events: indicator_proposal_events_actor_user_id_fkey FOREIGN KEY (actor_user_id) REFERENCES auth.users(id) ON DELETE SET NULL
-- indicator_proposal_events: indicator_proposal_events_proposal_id_fkey FOREIGN KEY (proposal_id) REFERENCES aureka_governance.indicator_proposals(id) ON DELETE RESTRICT
-- indicator_proposals.submitted_by: default auth.uid()
-- indicator_proposals: indicator_proposals_activated_by_fkey FOREIGN KEY (activated_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- indicator_proposals: indicator_proposals_activated_profile_id_fkey FOREIGN KEY (activated_profile_id) REFERENCES aureka_quality.indicator_profiles(id) ON DELETE RESTRICT
-- indicator_proposals: indicator_proposals_reviewed_by_fkey FOREIGN KEY (reviewed_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- indicator_proposals: indicator_proposals_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- indicator_proposals: indicator_proposals_submitted_by_fkey FOREIGN KEY (submitted_by) REFERENCES auth.users(id) ON DELETE RESTRICT
-- recommendations.created_by: default auth.uid()
-- role_permissions: role_permissions_permission_fkey FOREIGN KEY (permission) REFERENCES aureka_governance.permissions(code) ON DELETE CASCADE
-- source_action_requests: source_action_requests_action_id_fkey FOREIGN KEY (action_id) REFERENCES aureka_governance.actions(id) ON DELETE RESTRICT
